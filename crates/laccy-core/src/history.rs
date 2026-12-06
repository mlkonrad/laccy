//! Clipboard history stored in SQLite. The daemon adds items while the popup
//! reads, pins and deletes them; WAL mode lets both processes share the file.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

pub use rusqlite::{Error, Result};

/// Characters of each item loaded for listing and searching. The full text is
/// only read when an item is picked, so huge copies don't slow the popup down.
pub(crate) const EXCERPT_CHARS: usize = 10_000;

/// The keys pinned items get, in the order they're handed out: Ctrl plus the
/// key picks the item in the popup. Letters the search field uses with Ctrl
/// (select all, copy, cut, paste, undo, redo) and Q (quit) are left out.
pub const PIN_KEYS: &str = "bdefghijklmnoprstuw";

/// What was copied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Text(String),
    /// `file://` URIs.
    Files(Vec<String>),
    Image {
        mime_type: String,
        data: Vec<u8>,
    },
}

/// The kind of [`Content`] an item holds. Stored as an integer, so the values must not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text = 0,
    Files = 1,
    Image = 2,
}

impl Kind {
    fn from_i64(value: i64) -> Self {
        match value {
            1 => Self::Files,
            2 => Self::Image,
            _ => Self::Text,
        }
    }
}

/// The order of unpinned items. Pinned items stay together, in the order they
/// were pinned, at the [`PinPosition`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SortOrder {
    /// Most recently copied first.
    #[default]
    LastCopied,
    /// Most recently copied for the first time first.
    FirstCopied,
    /// Most copied first; ties go to the most recently copied.
    CopyCount,
}

impl SortOrder {
    /// Every order, in the order the preferences window lists them.
    pub const ALL: [Self; 3] = [Self::LastCopied, Self::FirstCopied, Self::CopyCount];

    /// The order's value in GSettings.
    pub fn name(self) -> &'static str {
        match self {
            Self::LastCopied => "last-copied",
            Self::FirstCopied => "first-copied",
            Self::CopyCount => "copy-count",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|order| order.name() == name)
    }

    fn order_by(self) -> &'static str {
        match self {
            Self::LastCopied => "last_copied DESC",
            Self::FirstCopied => "first_copied DESC, last_copied DESC",
            Self::CopyCount => "copy_count DESC, last_copied DESC",
        }
    }
}

/// Where pinned items are listed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PinPosition {
    /// Above the other items.
    #[default]
    Top,
    /// Below the other items.
    Bottom,
}

impl PinPosition {
    /// Every position, in the order the preferences window lists them.
    pub const ALL: [Self; 2] = [Self::Top, Self::Bottom];

    /// The position's value in GSettings.
    pub fn name(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|position| position.name() == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: i64,
    pub kind: Kind,
    /// The first `EXCERPT_CHARS` characters of the text. For files, their
    /// URIs, one per line. Empty for images.
    pub excerpt: String,
    pub source_app: Option<String>,
    pub pinned: bool,
    /// The pinned item's key from [`PIN_KEYS`]. `None` when unpinned, or when
    /// every key was taken as it was pinned.
    pub pin_key: Option<char>,
    /// The pinned item's name, shown instead of its content. `None` when
    /// unpinned or unnamed.
    pub name: Option<String>,
    /// When it was first and last copied, in milliseconds since the Unix epoch.
    pub first_copied: i64,
    pub last_copied: i64,
    /// How many times it was copied or picked.
    pub copy_count: i64,
}

/// A formatted version of a text item, like its HTML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Format {
    pub mime_type: String,
    pub data: Vec<u8>,
}

/// A pinned item as exported to a file, see [`crate::pins`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedItem {
    pub content: Content,
    pub name: Option<String>,
    /// Formatted versions of a text item.
    pub formats: Vec<Format>,
}

const SCHEMA_V1: &str = "
CREATE TABLE IF NOT EXISTS items (
    id           INTEGER PRIMARY KEY,
    text         TEXT    NOT NULL,
    hash         INTEGER NOT NULL,
    source_app   TEXT,
    first_copied INTEGER NOT NULL,
    last_copied  INTEGER NOT NULL,
    copy_count   INTEGER NOT NULL DEFAULT 1,
    pinned_at    INTEGER
);
CREATE INDEX IF NOT EXISTS items_hash ON items (hash);
CREATE INDEX IF NOT EXISTS items_last_copied ON items (last_copied);
PRAGMA user_version = 1;
";

/// Images and files. Text items keep an empty `data`; images keep an empty `text`.
const MIGRATION_V2: &str = "
ALTER TABLE items ADD COLUMN kind INTEGER NOT NULL DEFAULT 0;
ALTER TABLE items ADD COLUMN mime_type TEXT;
ALTER TABLE items ADD COLUMN data BLOB;
ALTER TABLE items ADD COLUMN thumbnail BLOB;
PRAGMA user_version = 2;
";

/// Formatted versions of text items. They go when their item does, or a new
/// item reusing its id would get them.
const MIGRATION_V3: &str = "
CREATE TABLE formats (
    item_id   INTEGER NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    mime_type TEXT    NOT NULL,
    data      BLOB    NOT NULL,
    PRIMARY KEY (item_id, mime_type)
);
PRAGMA user_version = 3;
";

/// A key for each pinned item, see [`PIN_KEYS`]. Items pinned before are given
/// keys by [`assign_missing_pin_keys`].
const MIGRATION_V4: &str = "
ALTER TABLE items ADD COLUMN pin_key TEXT;
PRAGMA user_version = 4;
";

/// Names for pinned items, see [`History::edit_pin`].
const MIGRATION_V5: &str = "
ALTER TABLE items ADD COLUMN name TEXT;
PRAGMA user_version = 5;
";

/// The number of unpinned items the history was last kept at, see [`kept_size`].
const KEPT_SIZE_TABLE: &str = "
CREATE TABLE IF NOT EXISTS kept_size (
    id   INTEGER PRIMARY KEY CHECK (id = 1),
    size INTEGER NOT NULL
);
";

pub struct History {
    conn: Connection,
}

/// Bytes the write-ahead log file is cut back to whenever it restarts.
const WAL_SIZE_LIMIT: i64 = 1024 * 1024;
/// Free space in the file that copying lets build up before giving it back,
/// see [`release_free_space`].
const FREE_SPACE_KEPT: i64 = 1024 * 1024;

impl History {
    /// Opens the history at its default location, creating the directory if
    /// needed. Only the user may read it, see `make_private`.
    pub fn open_default() -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let path = crate::history_path();
        make_private(&path)?;
        Ok(Self::open(&path)?)
    }

    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.busy_timeout(Duration::from_secs(2))?;
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
        // Per connection, and not inside a transaction. Deletes formats with their item.
        conn.pragma_update(None, "foreign_keys", true)?;
        // Overwrites deleted items with zeros, so cleared copies can't be read
        // back from free space in the file. Per connection too.
        conn.pragma_update(None, "secure_delete", true)?;
        // A checkpoint rewinds the write-ahead log but never shrinks the file,
        // so one large write (an image, the VACUUM below) would leave it that
        // big for as long as the daemon runs. This truncates it back to 1 MiB
        // when the log restarts. Per connection too.
        conn.pragma_update(None, "journal_size_limit", WAL_SIZE_LIMIT)?;
        // Lets deleted items' space be given back to the file system, see
        // `release_free_space`. Only takes effect in a new file; older ones
        // are converted by the VACUUM below.
        conn.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Read inside the transaction, so the daemon and the popup can't both migrate.
        let version: i32 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version < 1 {
            tx.execute_batch(SCHEMA_V1)?;
        }
        if version < 2 {
            tx.execute_batch(MIGRATION_V2)?;
        }
        if version < 3 {
            tx.execute_batch(MIGRATION_V3)?;
        }
        if version < 4 {
            tx.execute_batch(MIGRATION_V4)?;
            assign_missing_pin_keys(&tx)?;
        }
        if version < 5 {
            tx.execute_batch(MIGRATION_V5)?;
        }
        // Not a numbered migration: the version 7 step below sets user_version
        // after this transaction. Older builds ignore the table.
        tx.execute_batch(KEPT_SIZE_TABLE)?;
        tx.commit()?;
        if version < 7 {
            // Rewriting the file once switches files from before version 7 to
            // the auto_vacuum mode set above, and drops deleted and replaced
            // items kept in the free space of files from before secure_delete
            // (version 6). VACUUM can't run in a transaction, so if another
            // process is busy it's retried on the next open; a second run by a
            // racing process is harmless.
            match conn.execute_batch("VACUUM; PRAGMA user_version = 7;") {
                // VACUUM copies the whole file into the log; empty it right away.
                Ok(()) => conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?,
                Err(err) => eprintln!("laccy: cannot compact the history yet: {err}"),
            }
        }
        Ok(Self { conn })
    }

    /// Records a copy. Copying something that is already in the history moves
    /// it to the top. The oldest unpinned items beyond `history_size` are
    /// removed, except after `history_size` was lowered: see `kept_size`.
    pub fn add(&mut self, content: &Content, source_app: Option<&str>, history_size: usize) -> Result<i64> {
        let (kind, text, mime_type, data) = match content {
            Content::Text(text) => (Kind::Text, text.clone(), None, &[][..]),
            Content::Files(uris) => (Kind::Files, uris.join("\n"), None, &[][..]),
            Content::Image { mime_type, data } => (Kind::Image, String::new(), Some(mime_type.as_str()), &data[..]),
        };
        let hash = content_hash(text.as_bytes()) ^ content_hash(data);
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let now = next_timestamp(&tx)?;
        let unpinned_before = unpinned_count(&tx)?;

        let existing: Option<i64> = tx
            .query_row(
                "SELECT id FROM items
                 WHERE hash = ?1 AND kind = ?2 AND text = ?3 AND COALESCE(data, x'') = ?4",
                params![hash, kind as i64, text, data],
                |row| row.get(0),
            )
            .optional()?;
        let id = match existing {
            Some(id) => {
                tx.execute(
                    "UPDATE items
                     SET last_copied = ?1, copy_count = copy_count + 1, source_app = COALESCE(?2, source_app)
                     WHERE id = ?3",
                    params![now, source_app, id],
                )?;
                id
            }
            None => {
                tx.execute(
                    "INSERT INTO items (kind, text, mime_type, data, hash, source_app, first_copied, last_copied)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                    params![kind as i64, text, mime_type, (!data.is_empty()).then_some(data), hash, source_app, now],
                )?;
                tx.last_insert_rowid()
            }
        };

        let kept = kept_size(&tx, size_param(history_size), unpinned_before)?;
        delete_beyond(&tx, kept)?;
        tx.commit()?;
        // The next copies would reuse a little free space anyway.
        release_free_space(&self.conn, FREE_SPACE_KEPT)?;
        Ok(id)
    }

    /// Unpinned items, the ones `history_size` limits.
    pub fn unpinned_count(&self) -> Result<usize> {
        Ok(usize::try_from(unpinned_count(&self.conn)?).unwrap_or(0))
    }

    /// Removes the oldest unpinned items beyond `history_size`, which [`History::add`]
    /// holds off on after `history_size` was lowered. Returns how many were removed.
    pub fn trim(&self, history_size: usize) -> Result<usize> {
        let size = size_param(history_size);
        let tx = self.conn.unchecked_transaction()?;
        let removed = delete_beyond(&tx, size)?;
        store_kept_size(&tx, size)?;
        tx.commit()?;
        release_free_space(&self.conn, 0)?;
        // As in `clear`: drop the log's copies of the removed items.
        self.conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(removed)
    }

    /// Moves an item to the top, as if it had just been copied again.
    pub fn touch(&self, id: i64) -> Result<()> {
        // One statement, so it's atomic without a transaction. Increasing like `next_timestamp`.
        self.conn.execute(
            "UPDATE items
             SET last_copied = MAX(?1, (SELECT COALESCE(MAX(last_copied), 0) + 1 FROM items)),
                 copy_count = copy_count + 1
             WHERE id = ?2",
            params![now_millis(), id],
        )?;
        Ok(())
    }

    /// All items: pinned ones in the order they were pinned, above or below
    /// the rest as `pins` says, and the rest in `order`.
    pub fn items(&self, order: SortOrder, pins: PinPosition) -> Result<Vec<Item>> {
        let pins_first = match pins {
            PinPosition::Top => "ASC",
            PinPosition::Bottom => "DESC",
        };
        let mut stmt = self.conn.prepare(&format!(
            "SELECT id, kind, substr(text, 1, ?1), source_app, pinned_at IS NOT NULL, first_copied, last_copied, copy_count,
                    pin_key, name
             FROM items
             ORDER BY pinned_at IS NULL {pins_first}, pinned_at, {}",
            order.order_by()
        ))?;
        stmt.query_map(params![EXCERPT_CHARS as i64], |row| {
            Ok(Item {
                id: row.get(0)?,
                kind: Kind::from_i64(row.get(1)?),
                excerpt: row.get(2)?,
                source_app: row.get(3)?,
                pinned: row.get(4)?,
                pin_key: row.get::<_, Option<String>>(8)?.and_then(|key| key.chars().next()),
                name: row.get(9)?,
                first_copied: row.get(5)?,
                last_copied: row.get(6)?,
                copy_count: row.get(7)?,
            })
        })?
        .collect()
    }

    /// The most recently copied unpinned item, if there is one.
    pub fn latest_unpinned(&self) -> Result<Option<Item>> {
        self.conn
            .query_row(
                "SELECT id, kind, substr(text, 1, ?1), source_app, first_copied, last_copied, copy_count
                 FROM items
                 WHERE pinned_at IS NULL
                 ORDER BY last_copied DESC
                 LIMIT 1",
                params![EXCERPT_CHARS as i64],
                |row| {
                    Ok(Item {
                        id: row.get(0)?,
                        kind: Kind::from_i64(row.get(1)?),
                        excerpt: row.get(2)?,
                        source_app: row.get(3)?,
                        pinned: false,
                        pin_key: None,
                        name: None,
                        first_copied: row.get(4)?,
                        last_copied: row.get(5)?,
                        copy_count: row.get(6)?,
                    })
                },
            )
            .optional()
    }

    /// The full content of an item, or `None` if it no longer exists.
    pub fn content(&self, id: i64) -> Result<Option<Content>> {
        self.conn
            .query_row("SELECT kind, text, mime_type, data FROM items WHERE id = ?1", params![id], |row| {
                Ok(match Kind::from_i64(row.get(0)?) {
                    Kind::Text => Content::Text(row.get(1)?),
                    Kind::Files => Content::Files(row.get::<_, String>(1)?.lines().map(str::to_owned).collect()),
                    Kind::Image => Content::Image {
                        mime_type: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                        data: row.get::<_, Option<Vec<u8>>>(3)?.unwrap_or_default(),
                    },
                })
            })
            .optional()
    }

    /// The format an image item was copied as, without reading its data.
    pub fn mime_type(&self, id: i64) -> Result<Option<String>> {
        self.conn
            .query_row("SELECT mime_type FROM items WHERE id = ?1", params![id], |row| row.get(0))
            .optional()
            .map(Option::flatten)
    }

    /// The formatted versions of a text item, if its copy had any.
    pub fn formats(&self, id: i64) -> Result<Vec<Format>> {
        let mut stmt =
            self.conn.prepare("SELECT mime_type, data FROM formats WHERE item_id = ?1 ORDER BY mime_type")?;
        stmt.query_map(params![id], |row| Ok(Format { mime_type: row.get(0)?, data: row.get(1)? }))?.collect()
    }

    /// Replaces the formatted versions of a text item. Don't call it for a copy
    /// without formatting, so copying just the text keeps what the item had.
    pub fn set_formats(&mut self, id: i64, formats: &[Format]) -> Result<()> {
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("DELETE FROM formats WHERE item_id = ?1", params![id])?;
        for format in formats {
            tx.execute(
                "INSERT OR REPLACE INTO formats (item_id, mime_type, data) VALUES (?1, ?2, ?3)",
                params![id, format.mime_type, format.data],
            )?;
        }
        tx.commit()
    }

    /// The PNG thumbnail of an image item, if it has one.
    pub fn thumbnail(&self, id: i64) -> Result<Option<Vec<u8>>> {
        self.conn
            .query_row("SELECT thumbnail FROM items WHERE id = ?1", params![id], |row| row.get(0))
            .optional()
            .map(Option::flatten)
    }

    pub fn set_thumbnail(&self, id: i64, png: &[u8]) -> Result<()> {
        self.conn.execute("UPDATE items SET thumbnail = ?1 WHERE id = ?2", params![png, id])?;
        Ok(())
    }

    /// Frees SQLite's cache, which grows while large images are written.
    pub fn release_memory(&self) -> Result<()> {
        self.conn.execute_batch("PRAGMA shrink_memory")
    }

    /// Pins or unpins an item. A newly pinned item gets the first free key
    /// from [`PIN_KEYS`]; an unpinned one gives its key back and loses its name.
    pub fn set_pinned(&self, id: i64, pinned: bool) -> Result<()> {
        // Immediate, so two popups can't hand out the same key. Unchecked, as
        // the popup shares the history; nothing else uses it meanwhile.
        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
        if pinned {
            // Only a newly pinned item gets a key: a pin set to no key keeps none.
            let key = free_pin_keys(&tx)?.first().map(char::to_string);
            tx.execute(
                "UPDATE items SET pinned_at = ?2, pin_key = ?3 WHERE id = ?1 AND pinned_at IS NULL",
                params![id, now_millis(), key],
            )?;
        } else {
            tx.execute("UPDATE items SET pinned_at = NULL, pin_key = NULL, name = NULL WHERE id = ?1", params![id])?;
        }
        tx.commit()
    }

    /// The keys from [`PIN_KEYS`] no pinned item has, in order.
    pub fn free_pin_keys(&self) -> Result<Vec<char>> {
        free_pin_keys(&self.conn)
    }

    /// Renames a pinned item and changes its key, and its text if `text` is
    /// given. A blank `name` removes the name; `None` for `key` leaves the item
    /// without one. A key not in [`PIN_KEYS`] is ignored, and one another item
    /// has moves to this one. New text replaces a text item's content and drops
    /// its formats, which no longer match; empty text, and text for an image or
    /// files, is ignored. Does nothing to an unpinned item.
    pub fn edit_pin(&self, id: i64, name: &str, key: Option<char>, text: Option<&str>) -> Result<()> {
        let name = Some(name.trim()).filter(|name| !name.is_empty());
        let key = key.filter(|key| PIN_KEYS.contains(*key)).map(|key| key.to_string());
        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
        let item: Option<(Kind, String)> = tx
            .query_row("SELECT kind, text FROM items WHERE id = ?1 AND pinned_at IS NOT NULL", params![id], |row| {
                Ok((Kind::from_i64(row.get(0)?), row.get(1)?))
            })
            .optional()?;
        let Some((kind, old_text)) = item else {
            return Ok(());
        };
        if key.is_some() {
            tx.execute("UPDATE items SET pin_key = NULL WHERE pin_key = ?1 AND id != ?2", params![key, id])?;
        }
        tx.execute("UPDATE items SET name = ?2, pin_key = ?3 WHERE id = ?1", params![id, name, key])?;
        if let Some(text) = text.filter(|text| kind == Kind::Text && !text.is_empty() && *text != old_text) {
            // Hashed like `add` hashes text, so copying the new text finds this item.
            tx.execute(
                "UPDATE items SET text = ?2, hash = ?3 WHERE id = ?1",
                params![id, text, content_hash(text.as_bytes())],
            )?;
            tx.execute("DELETE FROM formats WHERE item_id = ?1", params![id])?;
        }
        tx.commit()
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM items WHERE id = ?1", params![id])?;
        self.after_delete()
    }

    /// Deletes the item unless it was copied again since it was last
    /// copied at `last_copied`, as a delete the popup let the user undo
    /// happens a little later. True if it was deleted.
    pub fn delete_if_unchanged(&self, id: i64, last_copied: i64) -> Result<bool> {
        let removed =
            self.conn.execute("DELETE FROM items WHERE id = ?1 AND last_copied = ?2", params![id, last_copied])?;
        if removed > 0 {
            self.after_delete()?;
        }
        Ok(removed > 0)
    }

    fn after_delete(&self) -> Result<()> {
        release_free_space(&self.conn, 0)?;
        // As in `clear`: drop the log's copy of the item, and let the file shrink.
        self.conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }

    /// Removes unpinned items last copied more than `days` days ago; 0 days
    /// removes nothing. Returns how many were removed.
    pub fn forget_after_days(&self, days: u32) -> Result<usize> {
        if days == 0 {
            return Ok(0);
        }
        self.forget_older_than(now_millis().saturating_sub(i64::from(days) * 24 * 60 * 60 * 1000))
    }

    /// Removes unpinned items last copied before `cutoff`, in milliseconds
    /// since the Unix epoch. Copying an item again keeps it, since that moves
    /// its `last_copied`. Returns how many were removed.
    pub fn forget_older_than(&self, cutoff: i64) -> Result<usize> {
        // Uses the last_copied index, so it's cheap when nothing has expired.
        let removed =
            self.conn.execute("DELETE FROM items WHERE pinned_at IS NULL AND last_copied < ?1", params![cutoff])?;
        if removed > 0 {
            release_free_space(&self.conn, 0)?;
            // As in `clear`: drop the log's copies of the removed items.
            self.conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        }
        Ok(removed)
    }

    /// Removes all unpinned items, or every item when `include_pinned` is set.
    pub fn clear(&self, include_pinned: bool) -> Result<usize> {
        let removed = if include_pinned {
            self.conn.execute("DELETE FROM items", [])?
        } else {
            self.conn.execute("DELETE FROM items WHERE pinned_at IS NULL", [])?
        };
        release_free_space(&self.conn, 0)?;
        // The write-ahead log still holds the pages as they were before. Moving
        // them into the file and emptying the log drops those copies; another
        // process reading at that moment only delays it to a later checkpoint.
        self.conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(removed)
    }

    /// Every pinned item, in the order they were pinned, with its name and
    /// formats. Keys are left out: imports hand out their own.
    pub fn pinned_for_export(&self) -> Result<Vec<PinnedItem>> {
        let pinned: Vec<(i64, Content, Option<String>)> = self
            .conn
            .prepare(
                "SELECT id, kind, text, mime_type, data, name FROM items
                 WHERE pinned_at IS NOT NULL ORDER BY pinned_at, id",
            )?
            .query_map([], |row| {
                let content = match Kind::from_i64(row.get(1)?) {
                    Kind::Text => Content::Text(row.get(2)?),
                    Kind::Files => Content::Files(row.get::<_, String>(2)?.lines().map(str::to_owned).collect()),
                    Kind::Image => Content::Image {
                        mime_type: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
                        data: row.get::<_, Option<Vec<u8>>>(4)?.unwrap_or_default(),
                    },
                };
                Ok((row.get(0)?, content, row.get(5)?))
            })?
            .collect::<Result<_>>()?;
        pinned
            .into_iter()
            .map(|(id, content, name)| {
                let formats = if matches!(content, Content::Text(_)) { self.formats(id)? } else { Vec::new() };
                Ok(PinnedItem { content, name, formats })
            })
            .collect()
    }

    /// Adds `pins`, each with the PNG thumbnail of an image, as pinned items,
    /// in one transaction. An item already in the history is pinned instead,
    /// keeping its name if it has one, as [`History::add`] keeps a copied
    /// duplicate. Newly pinned items get the free keys in order and are
    /// pinned in the order given. Returns how many items are pinned from `pins`.
    pub fn import_pins(&self, pins: &[(PinnedItem, Option<Vec<u8>>)]) -> Result<usize> {
        let tx = Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
        let mut keys = free_pin_keys(&tx)?.into_iter();
        let latest_pin: i64 = tx.query_row("SELECT COALESCE(MAX(pinned_at), 0) FROM items", [], |row| row.get(0))?;
        let mut pinned_at = now_millis().max(latest_pin + 1);
        let mut imported = 0;
        for (pin, thumbnail) in pins {
            let (kind, text, mime_type, data) = match &pin.content {
                Content::Text(text) => (Kind::Text, text.clone(), None, &[][..]),
                Content::Files(uris) => (Kind::Files, uris.join("\n"), None, &[][..]),
                Content::Image { mime_type, data } => (Kind::Image, String::new(), Some(mime_type.as_str()), &data[..]),
            };
            // Hashed and matched as `add` does, so copying the item later finds it.
            let hash = content_hash(text.as_bytes()) ^ content_hash(data);
            let name = pin.name.as_deref().map(str::trim).filter(|name| !name.is_empty());
            let existing: Option<(i64, bool)> = tx
                .query_row(
                    "SELECT id, pinned_at IS NOT NULL FROM items
                     WHERE hash = ?1 AND kind = ?2 AND text = ?3 AND COALESCE(data, x'') = ?4",
                    params![hash, kind as i64, text, data],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            match existing {
                Some((id, true)) => {
                    tx.execute("UPDATE items SET name = COALESCE(name, ?2) WHERE id = ?1", params![id, name])?;
                }
                Some((id, false)) => {
                    tx.execute(
                        "UPDATE items SET pinned_at = ?2, pin_key = ?3, name = ?4 WHERE id = ?1",
                        params![id, pinned_at, keys.next().map(String::from), name],
                    )?;
                    pinned_at += 1;
                }
                None => {
                    let now = next_timestamp(&tx)?;
                    tx.execute(
                        "INSERT INTO items (kind, text, mime_type, data, hash, first_copied, last_copied,
                                            pinned_at, pin_key, name, thumbnail)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8, ?9, ?10)",
                        params![
                            kind as i64,
                            text,
                            mime_type,
                            (!data.is_empty()).then_some(data),
                            hash,
                            now,
                            pinned_at,
                            keys.next().map(String::from),
                            name,
                            thumbnail,
                        ],
                    )?;
                    pinned_at += 1;
                    let id = tx.last_insert_rowid();
                    for format in &pin.formats {
                        tx.execute(
                            "INSERT OR REPLACE INTO formats (item_id, mime_type, data) VALUES (?1, ?2, ?3)",
                            params![id, format.mime_type, format.data],
                        )?;
                    }
                }
            }
            imported += 1;
        }
        tx.commit()?;
        Ok(imported)
    }
}

/// The suffixes of the database file and of the log and index SQLite keeps next to it.
const FILE_SUFFIXES: [&str; 3] = ["", "-wal", "-shm"];

/// Bytes the history at `path` takes on disk, log and index included.
pub fn disk_size(path: &Path) -> u64 {
    FILE_SUFFIXES
        .iter()
        .map(|suffix| {
            let mut file = path.as_os_str().to_owned();
            file.push(suffix);
            std::fs::metadata(file).map_or(0, |metadata| metadata.len())
        })
        .sum()
}

/// Gives the file's free space back to the file system once it's more than
/// `kept` bytes, so the file shrinks after items are deleted. Deleting leaves
/// the space inside the file otherwise, which only new copies would reuse.
/// The file gets smaller once the moved pages are checkpointed from the
/// write-ahead log. Cheap: it only moves the pages past the free ones.
fn release_free_space(conn: &Connection, kept: i64) -> Result<()> {
    let free: i64 = conn.pragma_query_value(None, "freelist_count", |row| row.get(0))?;
    let page_size: i64 = conn.pragma_query_value(None, "page_size", |row| row.get(0))?;
    if free > 0 && free * page_size > kept {
        // It frees a page per step, so it's stepped to the end.
        let mut statement = conn.prepare("PRAGMA incremental_vacuum")?;
        let mut rows = statement.query([])?;
        while rows.next()?.is_some() {}
    }
    Ok(())
}

/// Copies can hold passwords and other secrets, but with the usual umask the
/// directory would be created 0755 and the files 0644, readable by every
/// account on the computer unless the home directory happens to be closed.
/// This makes the directory 0700 and the database 0600, also fixing files
/// from before. SQLite gives the -wal and -shm files it creates the mode of
/// the database, and those already there are fixed here too.
fn make_private(path: &Path) -> std::io::Result<()> {
    use std::fs::{DirBuilder, OpenOptions, Permissions};
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};

    if let Some(dir) = path.parent() {
        DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        std::fs::set_permissions(dir, Permissions::from_mode(0o700))?;
    }
    // Created here, not by SQLite, so it never exists with a wider mode.
    OpenOptions::new().write(true).create(true).truncate(false).mode(0o600).open(path)?;
    for suffix in FILE_SUFFIXES {
        let mut file = path.as_os_str().to_owned();
        file.push(suffix);
        match std::fs::set_permissions(&file, Permissions::from_mode(0o600)) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            result => result?,
        }
    }
    Ok(())
}

/// Gives pinned items without a key the free keys from [`PIN_KEYS`], earliest
/// pinned first, until they run out.
fn assign_missing_pin_keys(tx: &Transaction) -> Result<()> {
    let mut free = free_pin_keys(tx)?.into_iter();
    let missing: Vec<i64> = tx
        .prepare("SELECT id FROM items WHERE pinned_at IS NOT NULL AND pin_key IS NULL ORDER BY pinned_at, id")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_>>()?;
    for (id, key) in missing.into_iter().zip(&mut free) {
        tx.execute("UPDATE items SET pin_key = ?1 WHERE id = ?2", params![key.to_string(), id])?;
    }
    Ok(())
}

/// The keys from [`PIN_KEYS`] no item has, in order.
fn free_pin_keys(conn: &Connection) -> Result<Vec<char>> {
    let used: String = conn
        .prepare("SELECT pin_key FROM items WHERE pin_key IS NOT NULL")?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<_>>()?;
    Ok(PIN_KEYS.chars().filter(|key| !used.contains(*key)).collect())
}

fn size_param(history_size: usize) -> i64 {
    i64::try_from(history_size).unwrap_or(i64::MAX)
}

fn unpinned_count(conn: &Connection) -> Result<i64> {
    conn.query_row("SELECT COUNT(*) FROM items WHERE pinned_at IS NULL", [], |row| row.get(0))
}

/// Removes the oldest unpinned items beyond the newest `size`.
fn delete_beyond(conn: &Connection, size: i64) -> Result<usize> {
    conn.execute(
        "DELETE FROM items WHERE pinned_at IS NULL AND id NOT IN (
             SELECT id FROM items WHERE pinned_at IS NULL ORDER BY last_copied DESC LIMIT ?1
         )",
        params![size],
    )
}

/// How many unpinned items a copy keeps. Normally `history_size`, but when it
/// was lowered below the number of unpinned items, deleting the difference
/// needs [`History::trim`], which Preferences only calls after asking: a
/// History Size set to 1 by mistake once wiped a user's whole history on the
/// next copy. Until then the history keeps the length it has, each copy
/// dropping only the oldest item as in a full history, and `kept_size`
/// remembers that length. A database from before this was stored starts
/// from the items it holds.
fn kept_size(tx: &Transaction, history_size: i64, unpinned_before: i64) -> Result<i64> {
    let stored: Option<i64> = tx.query_row("SELECT size FROM kept_size", [], |row| row.get(0)).optional()?;
    let previous = stored.unwrap_or(history_size.max(unpinned_before));
    let kept = if history_size >= previous || unpinned_before <= history_size {
        history_size
    } else {
        previous.min(unpinned_before)
    };
    store_kept_size(tx, kept)?;
    Ok(kept)
}

fn store_kept_size(conn: &Connection, size: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO kept_size (id, size) VALUES (1, ?1) ON CONFLICT (id) DO UPDATE SET size = excluded.size",
        params![size],
    )?;
    Ok(())
}

/// Strictly increasing, so copies within the same millisecond keep their order.
fn next_timestamp(tx: &Transaction) -> Result<i64> {
    let latest: i64 = tx.query_row("SELECT COALESCE(MAX(last_copied), 0) FROM items", [], |row| row.get(0))?;
    Ok(now_millis().max(latest + 1))
}

/// 64-bit FNV-1a. Only used to find duplicates quickly, so it just needs to be
/// stable across builds (unlike `std`'s hasher). Empty input hashes to 0, so
/// text items keep the hashes they had before images existed.
fn content_hash(bytes: &[u8]) -> i64 {
    if bytes.is_empty() {
        return 0;
    }
    let hash = bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    hash as i64
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Content {
        Content::Text(text.to_owned())
    }

    fn image(data: &[u8]) -> Content {
        Content::Image { mime_type: "image/png".to_owned(), data: data.to_vec() }
    }

    fn html(data: &str) -> Format {
        Format { mime_type: "text/html".to_owned(), data: data.as_bytes().to_vec() }
    }

    fn texts(history: &History) -> Vec<String> {
        history.items(SortOrder::LastCopied, PinPosition::Top).unwrap().into_iter().map(|item| item.excerpt).collect()
    }

    #[test]
    fn a_lowered_history_size_keeps_the_items_until_trimmed() {
        let mut history = History::open_in_memory().unwrap();
        for i in 0..5 {
            history.add(&text(&i.to_string()), None, 10).unwrap();
        }
        // Like a full history: the new copy only pushes out the oldest one.
        history.add(&text("5"), None, 1).unwrap();
        assert_eq!(texts(&history), ["5", "4", "3", "2", "1"]);
        history.add(&text("6"), None, 1).unwrap();
        assert_eq!(texts(&history), ["6", "5", "4", "3", "2"]);

        assert_eq!(history.trim(2).unwrap(), 3);
        assert_eq!(texts(&history), ["6", "5"]);
        // Trimmed, the new size applies.
        history.add(&text("7"), None, 2).unwrap();
        assert_eq!(texts(&history), ["7", "6"]);
        // Raising it lets the history grow again.
        history.add(&text("8"), None, 3).unwrap();
        history.add(&text("9"), None, 3).unwrap();
        assert_eq!(texts(&history), ["9", "8", "7"]);
    }

    #[test]
    fn a_lowered_history_size_applies_once_the_items_fit() {
        let mut history = History::open_in_memory().unwrap();
        let a = history.add(&text("a"), None, 3).unwrap();
        history.add(&text("b"), None, 3).unwrap();
        history.add(&text("c"), None, 3).unwrap();
        history.delete(a).unwrap();
        // Two left fit a size of 2, so the copy trims to it as usual.
        history.add(&text("d"), None, 2).unwrap();
        assert_eq!(texts(&history), ["d", "c"]);
        history.add(&text("e"), None, 2).unwrap();
        assert_eq!(texts(&history), ["e", "d"]);
    }

    #[test]
    fn unpinning_at_the_history_size_still_trims() {
        let mut history = History::open_in_memory().unwrap();
        let pinned = history.add(&text("pinned"), None, 2).unwrap();
        history.set_pinned(pinned, true).unwrap();
        history.add(&text("a"), None, 2).unwrap();
        history.add(&text("b"), None, 2).unwrap();
        history.set_pinned(pinned, false).unwrap();
        history.add(&text("c"), None, 2).unwrap();
        assert_eq!(texts(&history), ["c", "b"]);
    }

    #[test]
    fn a_database_from_before_keeps_what_it_holds() {
        let mut history = History::open_in_memory().unwrap();
        for i in 0..4 {
            history.add(&text(&i.to_string()), None, 10).unwrap();
        }
        // As if written by a build without the table.
        history.conn.execute("DELETE FROM kept_size", []).unwrap();
        history.add(&text("4"), None, 1).unwrap();
        assert_eq!(texts(&history), ["4", "3", "2", "1"]);
        assert_eq!(history.unpinned_count().unwrap(), 4);
    }

    #[test]
    fn only_formatted_copies_replace_formats() {
        let mut history = History::open_in_memory().unwrap();
        let id = history.add(&text("hello"), None, 10).unwrap();
        history.set_formats(id, &[html("<b>hello</b>")]).unwrap();
        // The daemon doesn't set formats for a plain copy of the same text.
        assert_eq!(history.add(&text("hello"), None, 10).unwrap(), id);
        assert_eq!(history.formats(id).unwrap(), [html("<b>hello</b>")]);

        history.set_formats(id, &[html("<i>hello</i>")]).unwrap();
        assert_eq!(history.formats(id).unwrap(), [html("<i>hello</i>")]);
    }

    #[test]
    fn formats_go_with_their_item() {
        let mut history = History::open_in_memory().unwrap();
        let a = history.add(&text("a"), None, 1).unwrap();
        history.set_formats(a, &[html("a")]).unwrap();
        // Trims "a".
        let b = history.add(&text("b"), None, 1).unwrap();
        history.set_formats(b, &[html("b")]).unwrap();
        history.delete(b).unwrap();

        let count: i64 = history.conn.query_row("SELECT COUNT(*) FROM formats", [], |row| row.get(0)).unwrap();
        assert_eq!(count, 0);
        // Ids get reused once the table is empty; the new item must not inherit formats.
        let c = history.add(&text("c"), None, 1).unwrap();
        assert!(history.formats(c).unwrap().is_empty());
    }

    #[test]
    fn newest_first_and_duplicates_move_to_top() {
        let mut history = History::open_in_memory().unwrap();
        history.add(&text("one"), Some("a.desktop"), 10).unwrap();
        history.add(&text("two"), None, 10).unwrap();
        history.add(&text("one"), None, 10).unwrap();
        assert_eq!(texts(&history), ["one", "two"]);
        assert_eq!(
            history.items(SortOrder::LastCopied, PinPosition::Top).unwrap()[0].source_app.as_deref(),
            Some("a.desktop")
        );
    }

    #[test]
    fn sort_orders_keep_pinned_items_together() {
        let mut history = History::open_in_memory().unwrap();
        for item in ["a", "b", "c", "b", "b", "c", "a"] {
            history.add(&text(item), None, 10).unwrap();
        }
        let pinned = history.add(&text("pinned"), None, 10).unwrap();
        history.set_pinned(pinned, true).unwrap();

        let sorted = |order| -> Vec<String> {
            history.items(order, PinPosition::Top).unwrap().into_iter().map(|item| item.excerpt).collect()
        };
        assert_eq!(sorted(SortOrder::LastCopied), ["pinned", "a", "c", "b"]);
        assert_eq!(sorted(SortOrder::FirstCopied), ["pinned", "c", "b", "a"]);
        // b was copied 3 times; a and c twice, and a more recently.
        assert_eq!(sorted(SortOrder::CopyCount), ["pinned", "b", "a", "c"]);

        let at_bottom: Vec<String> = history
            .items(SortOrder::LastCopied, PinPosition::Bottom)
            .unwrap()
            .into_iter()
            .map(|item| item.excerpt)
            .collect();
        assert_eq!(at_bottom, ["a", "c", "b", "pinned"]);

        let b = &history.items(SortOrder::CopyCount, PinPosition::Top).unwrap()[1];
        assert_eq!(b.copy_count, 3);
        assert!(b.first_copied < b.last_copied);
    }

    #[test]
    fn latest_unpinned_skips_pinned_items() {
        let mut history = History::open_in_memory().unwrap();
        assert_eq!(history.latest_unpinned().unwrap(), None);
        history.add(&text("older"), None, 10).unwrap();
        let newer = history.add(&text("newer"), None, 10).unwrap();
        assert_eq!(history.latest_unpinned().unwrap().unwrap().id, newer);
        history.set_pinned(newer, true).unwrap();
        assert_eq!(history.latest_unpinned().unwrap().unwrap().excerpt, "older");
    }

    #[test]
    fn sort_order_names_round_trip() {
        for order in SortOrder::ALL {
            assert_eq!(SortOrder::from_name(order.name()), Some(order));
        }
        assert_eq!(SortOrder::from_name("random"), None);
    }

    #[test]
    fn trims_unpinned_items_only() {
        let mut history = History::open_in_memory().unwrap();
        let pinned = history.add(&text("pinned"), None, 2).unwrap();
        history.set_pinned(pinned, true).unwrap();
        for item in ["a", "b", "c"] {
            history.add(&text(item), None, 2).unwrap();
        }
        assert_eq!(texts(&history), ["pinned", "c", "b"]);
    }

    #[test]
    fn pinned_items_keep_pin_order() {
        let mut history = History::open_in_memory().unwrap();
        let first = history.add(&text("first"), None, 10).unwrap();
        let second = history.add(&text("second"), None, 10).unwrap();
        history.add(&text("third"), None, 10).unwrap();
        history.set_pinned(first, true).unwrap();
        history.set_pinned(second, true).unwrap();
        history.add(&text("first"), None, 10).unwrap();
        assert_eq!(texts(&history), ["first", "second", "third"]);

        history.set_pinned(first, false).unwrap();
        assert_eq!(texts(&history), ["second", "first", "third"]);
    }

    #[test]
    fn excerpt_is_truncated_but_content_is_complete() {
        let mut history = History::open_in_memory().unwrap();
        let long = "é".repeat(EXCERPT_CHARS + 5);
        let id = history.add(&text(&long), None, 10).unwrap();
        assert_eq!(
            history.items(SortOrder::LastCopied, PinPosition::Top).unwrap()[0].excerpt.chars().count(),
            EXCERPT_CHARS
        );
        assert_eq!(history.content(id).unwrap(), Some(text(&long)));
    }

    #[test]
    fn stores_files_and_images() {
        let mut history = History::open_in_memory().unwrap();
        let files = Content::Files(vec!["file:///a%20b".to_owned(), "file:///c".to_owned()]);
        let files_id = history.add(&files, None, 10).unwrap();
        let image_id = history.add(&image(b"\x89PNG pixels"), None, 10).unwrap();

        let items = history.items(SortOrder::LastCopied, PinPosition::Top).unwrap();
        assert_eq!((items[0].kind, items[0].excerpt.as_str()), (Kind::Image, ""));
        assert_eq!((items[1].kind, items[1].excerpt.as_str()), (Kind::Files, "file:///a%20b\nfile:///c"));
        assert_eq!(history.content(files_id).unwrap(), Some(files));
        assert_eq!(history.content(image_id).unwrap(), Some(image(b"\x89PNG pixels")));

        assert_eq!(history.mime_type(image_id).unwrap().as_deref(), Some("image/png"));
        assert_eq!(history.mime_type(files_id).unwrap(), None);
        assert_eq!(history.thumbnail(image_id).unwrap(), None);
        history.set_thumbnail(image_id, b"small").unwrap();
        assert_eq!(history.thumbnail(image_id).unwrap().as_deref(), Some(&b"small"[..]));
    }

    #[test]
    fn duplicates_are_per_kind_and_content() {
        let mut history = History::open_in_memory().unwrap();
        let a = history.add(&image(b"a"), None, 10).unwrap();
        history.add(&image(b"b"), None, 10).unwrap();
        history.add(&text("file:///a"), None, 10).unwrap();
        history.add(&Content::Files(vec!["file:///a".to_owned()]), None, 10).unwrap();
        assert_eq!(history.add(&image(b"a"), None, 10).unwrap(), a);
        assert_eq!(history.items(SortOrder::LastCopied, PinPosition::Top).unwrap().len(), 4);
        assert_eq!(history.items(SortOrder::LastCopied, PinPosition::Top).unwrap()[0].id, a);
    }

    #[test]
    fn touch_moves_an_item_to_the_top() {
        let mut history = History::open_in_memory().unwrap();
        let first = history.add(&text("first"), Some("a.desktop"), 10).unwrap();
        history.add(&text("second"), None, 10).unwrap();
        history.touch(first).unwrap();
        assert_eq!(texts(&history), ["first", "second"]);
        assert_eq!(
            history.items(SortOrder::LastCopied, PinPosition::Top).unwrap()[0].source_app.as_deref(),
            Some("a.desktop")
        );
    }

    #[test]
    fn delete_and_clear() {
        let mut history = History::open_in_memory().unwrap();
        let a = history.add(&text("a"), None, 10).unwrap();
        let b = history.add(&text("b"), None, 10).unwrap();
        history.add(&text("c"), None, 10).unwrap();
        history.set_pinned(b, true).unwrap();

        history.delete(a).unwrap();
        assert_eq!(history.content(a).unwrap(), None);
        assert_eq!(history.clear(false).unwrap(), 1);
        assert_eq!(texts(&history), ["b"]);
        assert_eq!(history.clear(true).unwrap(), 1);
        assert!(texts(&history).is_empty());
    }

    #[test]
    fn delete_if_unchanged_spares_an_item_copied_again() {
        let mut history = History::open_in_memory().unwrap();
        let a = history.add(&text("a"), None, 10).unwrap();
        let b = history.add(&text("b"), None, 10).unwrap();
        let last_copied = |history: &History, id: i64| {
            history
                .items(SortOrder::LastCopied, PinPosition::Top)
                .unwrap()
                .iter()
                .find(|item| item.id == id)
                .unwrap()
                .last_copied
        };
        let a_copied = last_copied(&history, a);
        let b_copied = last_copied(&history, b);

        // Copied again after the delete was asked for.
        history.touch(a).unwrap();
        assert!(!history.delete_if_unchanged(a, a_copied).unwrap());
        assert!(history.delete_if_unchanged(b, b_copied).unwrap());
        assert_eq!(texts(&history), ["a"]);
        // Already gone.
        assert!(!history.delete_if_unchanged(b, b_copied).unwrap());
    }

    /// Pretends `id` was last copied `days` days ago.
    fn age(history: &History, id: i64, days: i64) {
        let then = now_millis() - days * 24 * 60 * 60 * 1000;
        history.conn.execute("UPDATE items SET last_copied = ?1 WHERE id = ?2", params![then, id]).unwrap();
    }

    #[test]
    fn forgets_old_unpinned_items_only() {
        let mut history = History::open_in_memory().unwrap();
        let old = history.add(&text("old"), None, 10).unwrap();
        let pinned = history.add(&text("pinned"), None, 10).unwrap();
        let recent = history.add(&text("recent"), None, 10).unwrap();
        history.add(&text("new"), None, 10).unwrap();
        history.set_pinned(pinned, true).unwrap();
        age(&history, old, 8);
        age(&history, pinned, 100);
        age(&history, recent, 6);

        assert_eq!(history.forget_after_days(0).unwrap(), 0, "0 means never");
        assert_eq!(texts(&history).len(), 4);
        assert_eq!(history.forget_after_days(7).unwrap(), 1);
        assert_eq!(texts(&history), ["pinned", "new", "recent"]);
        assert_eq!(history.forget_after_days(7).unwrap(), 0);
    }

    #[test]
    fn copying_again_keeps_an_old_item() {
        let mut history = History::open_in_memory().unwrap();
        let old = history.add(&text("old"), None, 10).unwrap();
        age(&history, old, 30);
        assert_eq!(history.add(&text("old"), None, 10).unwrap(), old);
        assert_eq!(history.forget_after_days(1).unwrap(), 0);
        assert_eq!(texts(&history), ["old"]);
    }

    #[test]
    fn forgetting_shrinks_the_file() {
        let (dir, path) = temp_db("forget");
        let mut history = History::open(&path).unwrap();
        for i in 0..5 {
            let id = history.add(&image(&vec![i; 512 * 1024]), None, 10).unwrap();
            age(&history, id, 2);
        }
        let before = disk_size(&path);
        assert_eq!(history.forget_after_days(1).unwrap(), 5);
        assert!(disk_size(&path) < before / 4, "{} -> {}", before, disk_size(&path));
        drop(history);
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn temp_db(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("laccy-test-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history.db");
        (dir, path)
    }

    #[test]
    fn reopening_a_database_keeps_items() {
        let (dir, path) = temp_db("reopen");
        History::open(&path).unwrap().add(&text("kept"), None, 10).unwrap();
        assert_eq!(texts(&History::open(&path).unwrap()), ["kept"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn migrates_a_text_only_database() {
        let (dir, path) = temp_db("migrate");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.execute(
                "INSERT INTO items (text, hash, first_copied, last_copied) VALUES ('old', ?1, 1, 1)",
                params![content_hash(b"old")],
            )
            .unwrap();
        }
        let mut history = History::open(&path).unwrap();
        let items = history.items(SortOrder::LastCopied, PinPosition::Top).unwrap();
        assert_eq!((items[0].kind, items[0].excerpt.as_str()), (Kind::Text, "old"));
        // The old row's hash still finds it.
        assert_eq!(history.add(&text("old"), None, 10).unwrap(), items[0].id);
        history.set_formats(items[0].id, &[html("<b>old</b>")]).unwrap();
        assert_eq!(history.formats(items[0].id).unwrap(), [html("<b>old</b>")]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn opening_compacts_items_deleted_before_secure_delete() {
        let (dir, path) = temp_db("vacuum");
        let contains = |needle: &[u8]| {
            std::fs::read_dir(&dir).unwrap().any(|entry| {
                let bytes = std::fs::read(entry.unwrap().path()).unwrap();
                bytes.windows(needle.len()).any(|w| w == needle)
            })
        };
        {
            let conn = Connection::open(&path).unwrap();
            for migration in [SCHEMA_V1, MIGRATION_V2, MIGRATION_V3, MIGRATION_V4, MIGRATION_V5] {
                conn.execute_batch(migration).unwrap();
            }
            conn.execute("INSERT INTO items (text, hash, first_copied, last_copied) VALUES ('kept', 0, 1, 1)", [])
                .unwrap();
            conn.execute(
                "INSERT INTO items (text, hash, first_copied, last_copied) VALUES ('leftover-7e1b', 0, 2, 2)",
                [],
            )
            .unwrap();
            conn.execute("DELETE FROM items WHERE text = 'leftover-7e1b'", []).unwrap();
        }
        assert!(contains(b"leftover-7e1b"), "the old file should still hold the deleted text");
        let history = History::open(&path).unwrap();
        assert_eq!(wal_len(&path), 0, "the VACUUM's copy should leave the log");
        drop(history);
        assert!(!contains(b"leftover-7e1b"));
        let history = History::open(&path).unwrap();
        assert_eq!(texts(&history), ["kept"]);
        let mode: i64 = history.conn.pragma_query_value(None, "auto_vacuum", |row| row.get(0)).unwrap();
        assert_eq!(mode, 2, "the file should now give deleted items' space back");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn history_files_are_private() {
        use std::os::unix::fs::PermissionsExt;

        let (dir, _) = temp_db("private");
        let laccy_dir = dir.join("laccy");
        let path = laccy_dir.join("history.db");
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        // A directory and log left world-readable by an older version.
        std::fs::create_dir_all(&laccy_dir).unwrap();
        std::fs::set_permissions(&laccy_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(path.with_extension("db-wal"), b"").unwrap();
        std::fs::set_permissions(path.with_extension("db-wal"), std::fs::Permissions::from_mode(0o644)).unwrap();

        make_private(&path).unwrap();
        let mut history = History::open(&path).unwrap();
        history.add(&text("secret"), None, 10).unwrap();
        assert_eq!(mode(&laccy_dir), 0o700);
        for suffix in ["db", "db-wal", "db-shm"] {
            assert_eq!(mode(&path.with_extension(suffix)), 0o600, "{suffix}");
        }
        drop(history);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn deleting_shrinks_the_file() {
        let (dir, path) = temp_db("shrink");
        let mut history = History::open(&path).unwrap();
        let big = |n: usize| text(&format!("{n}{}", "x".repeat(200_000)));
        for n in 0..20 {
            history.add(&big(n), None, 100).unwrap();
        }
        history.set_pinned(history.items(SortOrder::LastCopied, PinPosition::Top).unwrap()[0].id, true).unwrap();
        let full = disk_size(&path);
        assert!(full > 4_000_000, "{full}");

        // Copying lets up to FREE_SPACE_KEPT build up before giving it back.
        history.add(&big(20), None, 18).unwrap();
        assert!(disk_size(&path) > full - 2 * FREE_SPACE_KEPT as u64);

        history.delete(history.items(SortOrder::LastCopied, PinPosition::Top).unwrap()[1].id).unwrap();
        history.clear(false).unwrap();
        // One pinned item of 200 KB is left, plus the log's 1 MiB limit at most.
        let cleared = disk_size(&path);
        assert!(cleared < 1_500_000, "{cleared}");
        assert_eq!(history.items(SortOrder::LastCopied, PinPosition::Top).unwrap().len(), 1);
        drop(history);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn disk_size_counts_the_database_and_its_log() {
        let (dir, path) = temp_db("disk-size");
        assert_eq!(disk_size(&path), 0);
        let mut history = History::open(&path).unwrap();
        history.add(&text(&"x".repeat(100_000)), None, 10).unwrap();
        let file_len = |suffix: &str| std::fs::metadata(path.with_extension(suffix)).map_or(0, |m| m.len());
        assert!(disk_size(&path) > 100_000);
        assert_eq!(disk_size(&path), file_len("db") + file_len("db-wal") + file_len("db-shm"));
        drop(history);
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn wal_len(path: &std::path::Path) -> u64 {
        std::fs::metadata(path.with_extension("db-wal")).map_or(0, |m| m.len())
    }

    #[test]
    fn write_ahead_log_shrinks_after_a_large_write() {
        let (dir, path) = temp_db("wal-limit");
        let mut history = History::open(&path).unwrap();
        // Over SQLite's 1000-page auto-checkpoint, so this commit checkpoints.
        history.add(&text(&"x".repeat(6 * 1024 * 1024)), None, 10).unwrap();
        assert!(wal_len(&path) > WAL_SIZE_LIMIT as u64);
        // The next write restarts the log and cuts the file back.
        history.add(&text("small"), None, 10).unwrap();
        assert!(wal_len(&path) <= WAL_SIZE_LIMIT as u64, "log still {} bytes", wal_len(&path));
        drop(history);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Each item's key, by text: pins made within a millisecond have no set order.
    fn pin_keys(history: &History) -> Vec<(String, Option<char>)> {
        let mut keys: Vec<_> = history
            .items(SortOrder::LastCopied, PinPosition::Top)
            .unwrap()
            .into_iter()
            .map(|item| (item.excerpt, item.pin_key))
            .collect();
        keys.sort();
        keys
    }

    #[test]
    fn pinned_items_get_free_keys_in_order() {
        let mut history = History::open_in_memory().unwrap();
        let a = history.add(&text("a"), None, 10).unwrap();
        let b = history.add(&text("b"), None, 10).unwrap();
        let c = history.add(&text("c"), None, 10).unwrap();
        history.set_pinned(a, true).unwrap();
        history.set_pinned(b, true).unwrap();
        // Pinning again keeps the key.
        history.set_pinned(a, true).unwrap();
        assert_eq!(pin_keys(&history), [("a".into(), Some('b')), ("b".into(), Some('d')), ("c".into(), None)]);

        // Unpinning gives the key back, and the next pin takes it.
        history.set_pinned(a, false).unwrap();
        history.set_pinned(c, true).unwrap();
        assert_eq!(pin_keys(&history), [("a".into(), None), ("b".into(), Some('d')), ("c".into(), Some('b'))]);
    }

    fn pin(history: &History, id: i64) -> (Option<String>, Option<char>) {
        let item =
            history.items(SortOrder::LastCopied, PinPosition::Top).unwrap().into_iter().find(|item| item.id == id);
        let item = item.unwrap();
        (item.name, item.pin_key)
    }

    #[test]
    fn edit_pin_renames_and_rekeys() {
        let mut history = History::open_in_memory().unwrap();
        let a = history.add(&text("a"), None, 10).unwrap();
        let b = history.add(&text("b"), None, 10).unwrap();
        let c = history.add(&text("c"), None, 10).unwrap();
        history.set_pinned(a, true).unwrap();
        history.set_pinned(b, true).unwrap();
        assert_eq!(history.free_pin_keys().unwrap()[..2], ['e', 'f']);

        history.edit_pin(a, "  Work email ", Some('x'), None).unwrap();
        // X isn't a pin key, so A loses its key.
        assert_eq!(pin(&history, a), (Some("Work email".into()), None));
        // Taking B's key moves it.
        history.edit_pin(a, "Work email", Some('d'), None).unwrap();
        assert_eq!(pin(&history, a), (Some("Work email".into()), Some('d')));
        assert_eq!(pin(&history, b), (None, None));

        // A pin left without a key keeps none when another item is pinned.
        history.set_pinned(c, true).unwrap();
        assert_eq!(pin(&history, b), (None, None));
        assert_eq!(pin(&history, c), (None, Some('b')));

        // A blank name removes it, and unpinned items can't be edited.
        history.edit_pin(a, "  ", Some('d'), None).unwrap();
        assert_eq!(pin(&history, a), (None, Some('d')));
        history.edit_pin(a, "Again", Some('d'), None).unwrap();
        history.set_pinned(a, false).unwrap();
        assert_eq!(pin(&history, a), (None, None));
        history.edit_pin(a, "Unpinned", Some('e'), None).unwrap();
        assert_eq!(pin(&history, a), (None, None));
    }

    #[test]
    fn edit_pin_replaces_text_and_drops_formats() {
        let mut history = History::open_in_memory().unwrap();
        let id = history.add(&text("hello"), None, 10).unwrap();
        history.set_formats(id, &[html("<b>hello</b>")]).unwrap();
        history.set_pinned(id, true).unwrap();

        // The same text, or none, keeps the formatting.
        history.edit_pin(id, "Greeting", Some('b'), Some("hello")).unwrap();
        history.edit_pin(id, "Greeting", Some('b'), None).unwrap();
        assert_eq!(history.formats(id).unwrap(), [html("<b>hello</b>")]);

        // Empty text is ignored.
        history.edit_pin(id, "Greeting", Some('b'), Some("")).unwrap();
        assert_eq!(history.content(id).unwrap(), Some(text("hello")));

        history.edit_pin(id, "Greeting", Some('b'), Some("hello, world")).unwrap();
        assert_eq!(history.content(id).unwrap(), Some(text("hello, world")));
        assert!(history.formats(id).unwrap().is_empty());
        assert_eq!(pin(&history, id), (Some("Greeting".into()), Some('b')));
        // Copying the new text finds the edited item.
        assert_eq!(history.add(&text("hello, world"), None, 10).unwrap(), id);

        // An image's content can't be replaced with text.
        let image_id = history.add(&image(b"png"), None, 10).unwrap();
        history.set_pinned(image_id, true).unwrap();
        history.edit_pin(image_id, "Logo", None, Some("text")).unwrap();
        assert_eq!(history.content(image_id).unwrap(), Some(image(b"png")));
        assert_eq!(pin(&history, image_id), (Some("Logo".into()), None));
    }

    #[test]
    fn exported_pins_import_into_another_history() {
        let mut source = History::open_in_memory().unwrap();
        let greeting = source.add(&text("hello"), None, 10).unwrap();
        source.set_formats(greeting, &[html("<b>hello</b>")]).unwrap();
        let logo = source.add(&image(b"\x89PNG logo"), None, 10).unwrap();
        let files = source.add(&Content::Files(vec!["file:///a".into(), "file:///b".into()]), None, 10).unwrap();
        source.add(&text("not pinned"), None, 10).unwrap();
        for id in [greeting, logo, files] {
            source.set_pinned(id, true).unwrap();
        }
        source.edit_pin(greeting, "Greeting", None, None).unwrap();
        let exported = source.pinned_for_export().unwrap();
        assert_eq!(exported.len(), 3);
        assert_eq!(exported[0].formats, [html("<b>hello</b>")]);

        let mut target = History::open_in_memory().unwrap();
        // Already pinned with its own key, and already copied but not pinned.
        let taken = target.add(&text("taken"), None, 10).unwrap();
        target.set_pinned(taken, true).unwrap();
        let copied = target.add(&Content::Files(vec!["file:///a".into(), "file:///b".into()]), None, 10).unwrap();
        let pins: Vec<_> = exported.into_iter().map(|pin| (pin, Some(b"thumb".to_vec()))).collect();
        assert_eq!(target.import_pins(&pins).unwrap(), 3);

        let items = target.items(SortOrder::LastCopied, PinPosition::Top).unwrap();
        let summary: Vec<_> =
            items.iter().map(|item| (item.kind, item.pinned, item.pin_key, item.name.as_deref())).collect();
        assert_eq!(
            summary,
            [
                (Kind::Text, true, Some('b'), None),
                (Kind::Text, true, Some('d'), Some("Greeting")),
                (Kind::Image, true, Some('e'), None),
                (Kind::Files, true, Some('f'), None),
            ]
        );
        assert_eq!(items[3].id, copied, "the copied duplicate is pinned, not added again");
        assert_eq!(target.formats(items[1].id).unwrap(), [html("<b>hello</b>")]);
        assert_eq!(target.content(items[2].id).unwrap(), Some(image(b"\x89PNG logo")));
        assert_eq!(target.thumbnail(items[2].id).unwrap().as_deref(), Some(&b"thumb"[..]));
        // Copying an imported item finds it.
        assert_eq!(target.add(&text("hello"), None, 10).unwrap(), items[1].id);

        // Importing again changes nothing but keeps every item pinned.
        assert_eq!(target.import_pins(&pins).unwrap(), 3);
        assert_eq!(target.items(SortOrder::LastCopied, PinPosition::Top).unwrap().len(), 4);
    }

    #[test]
    fn pins_beyond_the_keys_get_none() {
        let mut history = History::open_in_memory().unwrap();
        let count = PIN_KEYS.chars().count();
        for i in 0..=count {
            let id = history.add(&text(&format!("{i:02}")), None, 100).unwrap();
            history.set_pinned(id, true).unwrap();
        }
        let keys: Vec<Option<char>> = pin_keys(&history).into_iter().map(|(_, key)| key).collect();
        assert_eq!(keys[..count], PIN_KEYS.chars().map(Some).collect::<Vec<_>>()[..]);
        assert_eq!(keys[count], None);
    }

    #[test]
    fn migration_gives_existing_pins_keys_in_pin_order() {
        let (dir, path) = temp_db("migrate-pins");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.execute_batch(MIGRATION_V2).unwrap();
            conn.execute_batch(MIGRATION_V3).unwrap();
            for (text, pinned_at) in [("later", Some(20)), ("earlier", Some(10)), ("unpinned", None)] {
                conn.execute(
                    "INSERT INTO items (text, hash, first_copied, last_copied, pinned_at) VALUES (?1, 0, 1, 1, ?2)",
                    params![text, pinned_at],
                )
                .unwrap();
            }
        }
        let history = History::open(&path).unwrap();
        assert_eq!(
            pin_keys(&history),
            [("earlier".into(), Some('b')), ("later".into(), Some('d')), ("unpinned".into(), None)]
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
