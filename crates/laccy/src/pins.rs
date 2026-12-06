//! Export Pinned Items and Import Pinned Items in Preferences, which save
//! pinned items to a file and add them from one (see `laccy_core::pins`).
//! The file dialogs go through the desktop portal, so they work outside
//! GNOME too.

use std::ffi::OsStr;

use adw::prelude::*;
use gtk::{gio, glib};
use laccy_core::config::Config;
use laccy_core::history::{Content, History, PinnedItem};
use laccy_core::pins;

/// How long `laccy --thumbnail` may take for an imported image, as in laccyd.
const THUMBNAIL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// The Pinned Items group of the History tab.
pub fn group(settings: &gio::Settings) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title("Pinned Items").build();
    let export_row = action_row("Export Pinned Items…", "document-save-symbolic");
    export_row.connect_activated(|row| {
        let row = row.clone();
        glib::spawn_future_local(async move {
            row.set_sensitive(false);
            match export(&row).await {
                Ok(Some(count)) => row.set_subtitle(&format!("Exported {}", items(count))),
                Ok(None) => {}
                Err(err) => show_error(&row, "Cannot Export Pinned Items", &err),
            }
            row.set_sensitive(true);
        });
    });
    group.add(&export_row);

    let import_row = action_row("Import Pinned Items…", "document-open-symbolic");
    import_row.connect_activated(glib::clone!(
        #[weak]
        settings,
        move |row| {
            let row = row.clone();
            glib::spawn_future_local(async move {
                row.set_sensitive(false);
                match import(&row, &Config::from_settings(&settings)).await {
                    Ok(Some((count, 0))) => row.set_subtitle(&format!("Imported {}", items(count))),
                    Ok(Some((count, skipped))) => row
                        .set_subtitle(&format!("Imported {}; skipped {skipped} that Laccy can't store", items(count))),
                    Ok(None) => {}
                    Err(err) => show_error(&row, "Cannot Import Pinned Items", &err),
                }
                row.set_sensitive(true);
            });
        }
    ));
    group.add(&import_row);
    group
}

fn action_row(title: &str, icon_name: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(title).activatable(true).build();
    row.add_suffix(&gtk::Image::from_icon_name(icon_name));
    row
}

fn items(count: usize) -> String {
    match count {
        1 => "1 pinned item".to_owned(),
        count => format!("{count} pinned items"),
    }
}

fn file_dialog(title: &str) -> gtk::FileDialog {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Laccy Pinned Items"));
    filter.add_suffix(pins::FILE_SUFFIX.trim_start_matches('.'));
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    gtk::FileDialog::builder().title(title).modal(true).filters(&filters).default_filter(&filter).build()
}

/// Saves every pinned item to a file the user picks. Returns how many, or
/// `None` if the user cancelled.
async fn export(row: &adw::ActionRow) -> Result<Option<usize>, String> {
    let pinned = open_history()?.pinned_for_export().map_err(|err| format!("Cannot read the history: {err}"))?;
    if pinned.is_empty() {
        return Err("There are no pinned items to export.".to_owned());
    }
    let dialog = file_dialog("Export Pinned Items");
    dialog.set_initial_name(Some(&format!("Pinned Items{}", pins::FILE_SUFFIX)));
    let Some(file) = picked(dialog.save_future(window(row).as_ref()).await)? else {
        return Ok(None);
    };
    let count = pinned.len();
    save(&file, pinned).await?;
    Ok(Some(count))
}

/// Pins the items in a file the user picks. Returns how many were pinned and
/// how many skipped, or `None` if the user cancelled.
async fn import(row: &adw::ActionRow, config: &Config) -> Result<Option<(usize, usize)>, String> {
    let dialog = file_dialog("Import Pinned Items");
    let Some(file) = picked(dialog.open_future(window(row).as_ref()).await)? else {
        return Ok(None);
    };
    let (pinned, mut skipped) = checked(config, load(&file).await?);
    let mut accepted = Vec::new();
    for pin in pinned {
        // Images get a new thumbnail, made where laccyd makes its own; one
        // that can't be decoded is never stored.
        let thumbnail = match &pin.content {
            Content::Image { mime_type, data } => match thumbnail(mime_type, data).await {
                Some(png) => Some(png),
                None => {
                    skipped += 1;
                    continue;
                }
            },
            _ => None,
        };
        accepted.push((pin, thumbnail));
    }
    let count = open_history()?.import_pins(&accepted).map_err(|err| format!("Cannot add to the history: {err}"))?;
    Ok(Some((count, skipped)))
}

/// Writes `pinned` to `file`, readable only by the user, like the history
/// itself: pinned items can hold secrets.
async fn save(file: &gio::File, pinned: Vec<PinnedItem>) -> Result<(), String> {
    let text = gio::spawn_blocking(move || pins::to_text(&pinned)).await.map_err(|_| "Export failed".to_owned())?;
    file.replace_contents_future(
        text.into_bytes(),
        None,
        false,
        gio::FileCreateFlags::PRIVATE | gio::FileCreateFlags::REPLACE_DESTINATION,
    )
    .await
    .map(|_| ())
    .map_err(|(_, err)| err.message().to_owned())
}

/// The pinned items in `file`. Parsed in a thread, since images make it large.
async fn load(file: &gio::File) -> Result<Vec<PinnedItem>, String> {
    let (bytes, _) = file.load_contents_future().await.map_err(|err| err.message().to_owned())?;
    let read = gio::spawn_blocking(move || {
        let text = std::str::from_utf8(&bytes).map_err(|_| "This isn't a file of pinned items.".to_owned())?;
        pins::from_text(text)
    });
    read.await.map_err(|_| "Import failed".to_owned())?
}

/// The imported items Laccy may store, with only the formats it keeps, and
/// how many others were skipped.
fn checked(config: &Config, pinned: Vec<PinnedItem>) -> (Vec<PinnedItem>, usize) {
    let total = pinned.len();
    let kept: Vec<PinnedItem> = pinned
        .into_iter()
        .filter(|pin| config.can_import(&pin.content))
        .map(|mut pin| {
            pin.formats = match pin.content {
                Content::Text(_) => config.formats_to_record(std::mem::take(&mut pin.formats)),
                _ => Vec::new(),
            };
            pin
        })
        .collect();
    let skipped = total - kept.len();
    (kept, skipped)
}

fn open_history() -> Result<History, String> {
    History::open_default().map_err(|err| format!("Cannot open the history: {err}"))
}

/// The file picked in a file dialog, or `None` if it was cancelled.
fn picked(result: Result<gio::File, glib::Error>) -> Result<Option<gio::File>, String> {
    match result {
        Ok(file) => Ok(Some(file)),
        Err(err) if err.matches(gtk::DialogError::Dismissed) || err.matches(gtk::DialogError::Cancelled) => Ok(None),
        Err(err) => Err(err.message().to_owned()),
    }
}

fn window(row: &adw::ActionRow) -> Option<gtk::Window> {
    row.root().and_downcast::<gtk::Window>()
}

fn show_error(row: &adw::ActionRow, heading: &str, message: &str) {
    let dialog = adw::AlertDialog::new(Some(heading), Some(message));
    dialog.add_response("close", "_Close");
    dialog.present(Some(row));
}

/// A PNG thumbnail of an imported image, made by `laccy --thumbnail` as
/// laccyd does: the file may come from anyone, so the image is decoded in a
/// process that can be stopped if it takes too long.
async fn thumbnail(mime_type: &str, data: &[u8]) -> Option<Vec<u8>> {
    let laccy = std::env::current_exe().ok()?;
    let process = gio::Subprocess::newv(
        &[laccy.as_os_str(), OsStr::new("--thumbnail"), OsStr::new(mime_type)],
        gio::SubprocessFlags::STDIN_PIPE | gio::SubprocessFlags::STDOUT_PIPE,
    )
    .inspect_err(|err| eprintln!("laccy: cannot make a thumbnail: {err}"))
    .ok()?;
    let communicate = process.communicate_future(Some(&glib::Bytes::from(data)));
    let Ok(result) = glib::future_with_timeout(THUMBNAIL_TIMEOUT, communicate).await else {
        process.force_exit();
        return None;
    };
    match result {
        Ok((Some(png), _)) if process.is_successful() && !png.is_empty() => Some(png.to_vec()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laccy_core::history::Format;

    fn pin(content: Content, formats: Vec<Format>) -> PinnedItem {
        PinnedItem { content, name: Some("Name".to_owned()), formats }
    }

    fn format(mime_type: &str) -> Format {
        Format { mime_type: mime_type.to_owned(), data: b"data".to_vec() }
    }

    #[test]
    fn imports_keep_only_what_laccy_stores() {
        let config = Config::default();
        let pinned = vec![
            pin(Content::Text("hello".to_owned()), vec![format("text/html"), format("application/x-unknown")]),
            pin(Content::Text(" ".to_owned()), Vec::new()),
            pin(Content::Files(vec!["file:///a".to_owned()]), vec![format("text/html")]),
            pin(Content::Image { mime_type: "image/x-xpixmap".to_owned(), data: b"/* XPM */".to_vec() }, Vec::new()),
        ];
        let (kept, skipped) = checked(&config, pinned);
        assert_eq!(skipped, 2);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].formats, [format("text/html")]);
        assert!(kept[1].formats.is_empty(), "only text keeps formats");
    }

    #[test]
    fn exports_are_private_and_read_back() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("laccy-test-pins-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("Pinned Items{}", pins::FILE_SUFFIX));
        let file = gio::File::for_path(&path);
        let pinned = vec![pin(Content::Text("hello".to_owned()), vec![format("text/html")])];
        let context = glib::MainContext::default();
        context.block_on(save(&file, pinned.clone())).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(context.block_on(load(&file)).unwrap(), pinned);

        std::fs::write(&path, b"\xff\xfe").unwrap();
        assert!(context.block_on(load(&file)).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
