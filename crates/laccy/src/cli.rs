//! `laccy --list`, `--copy <id>` and `--paste <id>`, for scripts and launcher
//! menus. They run before GTK starts and without registering the app, so
//! they're quick and work while the popup is open. laccyd only answers GNOME
//! Shell and laccy-wayland, so they read the history file directly, as the
//! popup does.

use std::io::Write;

use gtk::gio::{self, prelude::*};
use gtk::glib;
use laccy_core::config::Config;
use laccy_core::files;
use laccy_core::history::{Content, History, Item, Kind};

/// Characters of each listed item, enough for a menu line.
const LINE_CHARS: usize = 200;

/// The command line's options, checked before anything else.
pub const LIST: &str = "--list";
pub const COPY: &str = "--copy";
pub const PASTE: &str = "--paste";

/// The command `arg` names, if it's one of these, and its value when given
/// as `--copy=ID`, the form `laccy --help` shows.
pub fn parse_option(arg: &str) -> Option<(&'static str, Option<String>)> {
    let (name, value) = match arg.split_once('=') {
        Some((name, value)) => (name, Some(value.to_owned())),
        None => (arg, None),
    };
    [LIST, COPY, PASTE].into_iter().find(|option| *option == name).map(|option| (option, value))
}

/// Runs the command `option`, with `arg` its item ID for `--copy` and `--paste`.
pub fn run(option: &str, arg: Option<&str>) -> glib::ExitCode {
    let result = open().and_then(|history| match option {
        LIST => list(&history),
        _ => {
            let id = arg
                .and_then(|arg| arg.trim().parse::<i64>().ok())
                .ok_or_else(|| format!("{option} needs the ID of an item, as laccy --list shows it"))?;
            copy(&history, id, option == PASTE)
        }
    });
    match result {
        Ok(()) => glib::ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("laccy: {err}");
            glib::ExitCode::FAILURE
        }
    }
}

fn open() -> Result<History, String> {
    let history = History::open_default().map_err(|err| format!("cannot open the history: {err}"))?;
    // As the popup does, so a script never sees items a logout should have cleared.
    laccy_core::clear_if_new_login(&history, Config::load().clear_on_logout);
    Ok(history)
}

/// Prints `id<TAB>line` for each item, in the popup's order.
fn list(history: &History) -> Result<(), String> {
    let config = Config::load();
    let items =
        history.items(config.sort_by, config.pin_to).map_err(|err| format!("cannot read the history: {err}"))?;
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for item in &items {
        let mime_type = match item.kind {
            Kind::Image => history.mime_type(item.id).ok().flatten(),
            _ => None,
        };
        let written = writeln!(out, "{}\t{}", item.id, line(item, mime_type.as_deref()));
        // A closed pipe, like `laccy --list | head`, just ends the list.
        if written.is_err() {
            return Ok(());
        }
    }
    let _ = out.flush();
    Ok(())
}

/// One line for `item`: a pinned item's name, or its text with line breaks
/// and tabs shown as symbols, its files' names, or its image type.
fn line(item: &Item, mime_type: Option<&str>) -> String {
    if let Some(name) = &item.name {
        return laccy_core::display_text(name, LINE_CHARS, true);
    }
    match item.kind {
        Kind::Text => laccy_core::display_text(&item.excerpt, LINE_CHARS, true),
        Kind::Files => {
            let names: Vec<String> = item.excerpt.lines().map(files::display_name).collect();
            laccy_core::display_text(&names.join(", "), LINE_CHARS, true)
        }
        Kind::Image => format!("[{}]", mime_type.filter(|mime_type| !mime_type.is_empty()).unwrap_or("image")),
    }
}

/// Puts item `id` on the clipboard through the extension or laccy-wayland,
/// as picking it in the popup does, and pastes it if `paste`. Formatted text
/// is copied as plain text: offering its formats needs a window with focus.
fn copy(history: &History, id: i64, paste: bool) -> Result<(), String> {
    let content = history
        .content(id)
        .map_err(|err| format!("cannot read item {id}: {err}"))?
        .ok_or_else(|| format!("no item has the ID {id}"))?;
    let service = laccy_core::clipboard_service();
    // The extension types Ctrl+V only shortly after its shortcut opened the
    // popup, so a script can't paste into whatever window has focus.
    let paste = if paste && service.gnome_shell {
        eprintln!("laccy: on GNOME, only the popup can paste; the item was copied");
        false
    } else {
        paste
    };
    let (method, parameters) = match content {
        Content::Text(text) => ("SetClipboard", (text, paste).to_variant()),
        Content::Files(uris) => {
            ("SetContent", set_content_parameters(files::MIME_TYPE, files::uri_list(&uris).as_bytes(), paste))
        }
        Content::Image { mime_type, data } => ("SetContent", set_content_parameters(&mime_type, &data, paste)),
    };
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .map_err(|err| format!("not connected to the session bus: {err}"))?;
    bus.call_sync(
        Some(service.bus_name),
        service.object_path,
        service.interface,
        method,
        Some(&parameters),
        None,
        gio::DBusCallFlags::NONE,
        5000,
        gio::Cancellable::NONE,
    )
    .map_err(|err| format!("{}'s {method} call failed: {err}", service.name))?;
    // The extension and laccy-wayland don't record changes laccy makes, so
    // move the item to the top here, as the popup does.
    history.touch(id).map_err(|err| format!("cannot update item {id}: {err}"))
}

/// Arguments of the extension's and laccy-wayland's `SetContent` method.
pub fn set_content_parameters(mime_type: &str, data: &[u8], paste: bool) -> glib::Variant {
    glib::Variant::tuple_from_iter([
        mime_type.to_variant(),
        glib::Variant::array_from_fixed_array(data),
        paste.to_variant(),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: Kind, excerpt: &str, name: Option<&str>) -> Item {
        Item {
            id: 7,
            kind,
            excerpt: excerpt.to_owned(),
            source_app: None,
            pinned: name.is_some(),
            pin_key: None,
            name: name.map(str::to_owned),
            first_copied: 0,
            last_copied: 0,
            copy_count: 1,
        }
    }

    #[test]
    fn options_take_an_id_either_way() {
        assert_eq!(parse_option("--list"), Some((LIST, None)));
        assert_eq!(parse_option("--paste=12"), Some((PASTE, Some("12".to_owned()))));
        assert_eq!(parse_option("--copy"), Some((COPY, None)));
        assert_eq!(parse_option("--preferences"), None);
        assert_eq!(parse_option("--copyright"), None);
    }

    #[test]
    fn lines_stay_on_one_line() {
        assert_eq!(line(&item(Kind::Text, "a\nb\tc\r\nd", None), None), "a⏎b⇥c⏎d");
        assert_eq!(line(&item(Kind::Text, "secret text", Some("Work\nemail")), None), "Work⏎email");
        assert_eq!(
            line(&item(Kind::Files, "file:///a/report.pdf\nfile:///b/c%20d.png", None), None),
            "report.pdf, c d.png"
        );
        assert_eq!(line(&item(Kind::Image, "", None), Some("image/png")), "[image/png]");
        assert_eq!(line(&item(Kind::Image, "", None), None), "[image]");
        let long = "x".repeat(LINE_CHARS + 10);
        assert_eq!(line(&item(Kind::Text, &long, None), None).chars().count(), LINE_CHARS + 1);
    }
}
