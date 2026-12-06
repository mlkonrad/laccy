//! The file pinned items are exported to and imported from: a GVariant in
//! its text form, so it needs no extra library and can be read and edited by
//! hand. Its type is `(u, a(s, s, s, s, ay, a{say}))`: the format's version,
//! then per item its kind (`text`, `files` or `image`), name (empty for
//! none), text (or file URIs, one per line), image type, image data and
//! formatted versions by type.

use gio::glib::{self, prelude::*};

use crate::history::{Content, Format, PinnedItem};

/// The usual ending of the file's name.
pub const FILE_SUFFIX: &str = ".laccy-pins";

const VERSION: u32 = 1;
const FILE_TYPE: &str = "(ua(ssssaya{say}))";
const ITEM_TYPE: &str = "(ssssaya{say})";
const FORMAT_TYPE: &str = "{say}";

/// `pins` in the file's text form.
pub fn to_text(pins: &[PinnedItem]) -> String {
    let items = pins.iter().map(|pin| {
        let (kind, text, mime_type, data): (&str, String, &str, &[u8]) = match &pin.content {
            Content::Text(text) => ("text", text.clone(), "", &[]),
            Content::Files(uris) => ("files", uris.join("\n"), "", &[]),
            Content::Image { mime_type, data } => ("image", String::new(), mime_type, data),
        };
        let formats = pin.formats.iter().map(|format| {
            glib::Variant::from_dict_entry(
                &format.mime_type.to_variant(),
                &glib::Variant::array_from_fixed_array(&format.data),
            )
        });
        glib::Variant::tuple_from_iter([
            kind.to_variant(),
            pin.name.as_deref().unwrap_or_default().to_variant(),
            text.to_variant(),
            mime_type.to_variant(),
            glib::Variant::array_from_fixed_array(data),
            glib::Variant::array_from_iter_with_type(glib::VariantTy::new(FORMAT_TYPE).expect("valid type"), formats),
        ])
    });
    let items = glib::Variant::array_from_iter_with_type(glib::VariantTy::new(ITEM_TYPE).expect("valid type"), items);
    let mut text = glib::Variant::tuple_from_iter([VERSION.to_variant(), items]).print(false).to_string();
    text.push('\n');
    text
}

/// The pinned items in a file's `text`, or why it isn't one Laccy can read.
pub fn from_text(text: &str) -> Result<Vec<PinnedItem>, String> {
    let file_type = glib::VariantTy::new(FILE_TYPE).expect("valid type");
    let file = glib::Variant::parse(Some(file_type), text.trim())
        .map_err(|err| format!("This isn't a file of pinned items: {}", err.message()))?;
    let version = file.child_value(0).get::<u32>().unwrap_or_default();
    if version != VERSION {
        return Err(format!("The file is in version {version} of the format, which this Laccy can't read."));
    }
    file.child_value(1).iter().map(|item| item_from_variant(&item)).collect()
}

fn item_from_variant(item: &glib::Variant) -> Result<PinnedItem, String> {
    let string = |index| item.child_value(index).str().unwrap_or_default().to_owned();
    let bytes = |variant: glib::Variant| variant.fixed_array::<u8>().map(<[u8]>::to_vec).unwrap_or_default();
    let (kind, name, text, mime_type) = (string(0), string(1), string(2), string(3));
    let content = match kind.as_str() {
        "text" => Content::Text(text),
        "files" => Content::Files(text.lines().map(str::to_owned).collect()),
        "image" => Content::Image { mime_type, data: bytes(item.child_value(4)) },
        kind => return Err(format!("The file holds an item of an unknown kind, \"{kind}\".")),
    };
    let formats = item
        .child_value(5)
        .iter()
        .map(|entry| Format {
            mime_type: entry.child_value(0).str().unwrap_or_default().to_owned(),
            data: bytes(entry.child_value(1)),
        })
        .collect();
    Ok(PinnedItem { content, name: Some(name).filter(|name| !name.is_empty()), formats })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pins() -> Vec<PinnedItem> {
        vec![
            PinnedItem {
                content: Content::Text("Dear \"team\",\n\tthanks! \u{1F600}".into()),
                name: Some("Signature".into()),
                formats: vec![Format { mime_type: "text/html".into(), data: b"<b>Dear</b>\0".to_vec() }],
            },
            PinnedItem {
                content: Content::Files(vec!["file:///a%20b.pdf".into(), "file:///c".into()]),
                name: None,
                formats: Vec::new(),
            },
            PinnedItem {
                content: Content::Image { mime_type: "image/png".into(), data: b"\x89PNG\r\n\x1a\n\0\xff".to_vec() },
                name: None,
                formats: Vec::new(),
            },
        ]
    }

    #[test]
    fn round_trips() {
        let text = to_text(&pins());
        assert!(text.contains("'Signature'"), "{text}");
        assert_eq!(from_text(&text).unwrap(), pins());
        assert_eq!(from_text(&to_text(&[])).unwrap(), []);
    }

    #[test]
    fn hand_written_files_read() {
        let text = "(1, [('text', 'Address', '1 Main St\\nSpringfield', '', [], {})])";
        let pins = from_text(text).unwrap();
        assert_eq!(pins[0].content, Content::Text("1 Main St\nSpringfield".into()));
        assert_eq!(pins[0].name.as_deref(), Some("Address"));
        assert!(pins[0].formats.is_empty());
    }

    #[test]
    fn rejects_other_files() {
        assert!(from_text("").is_err());
        assert!(from_text("not a variant").is_err());
        assert!(from_text("(2, @a(ssssaya{say}) [])").unwrap_err().contains("version 2"));
        assert!(from_text("(1, [('song', '', '', '', [], {})])").unwrap_err().contains("song"));
    }
}
