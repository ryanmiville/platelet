//! Pictures in notes: a pasted image (or an image file given to `rymi attach`) is saved into the
//! notes folder's `attachments/` and the note gets a Markdown image line, `![](attachments/…)`,
//! with the path relative to the note so any Markdown editor opening the folder shows it too.
//! After Obsidian's "Pasted image" attachments, with plain CommonMark links instead of `![[…]]`.
//! A Markdown file opened from outside the folder keeps its pictures in `attachments/` beside it.

use std::fs;
use std::path::Path;

use crate::store::{Store, StoreError};

/// The folder inside the notes folder that holds the pictures.
pub const FOLDER: &str = "attachments";

/// The image types a note can hold (what Rune decodes), by extension.
pub const KINDS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "avif", "bmp", "tiff", "svg"];

/// `path`'s extension, lowercased, when it names an image a note can hold.
pub fn image_ext(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    KINDS.contains(&ext.as_str()).then_some(ext)
}

/// The Markdown line that shows the picture at `rel` (a path from the notes folder).
pub fn line(rel: &str) -> String {
    // `<…>` keeps a path with spaces or parentheses one link (CommonMark).
    if rel.contains([' ', '(', ')']) { format!("![](<{rel}>)") } else { format!("![]({rel})") }
}

/// A pasted picture's file name: `pasted-20261221-191346.png`, from the wall clock in ms (UTC).
pub fn pasted_name(now_ms: u64, ext: &str) -> String {
    let secs = now_ms / 1000;
    let (days, rem) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil(days as i64);
    format!("pasted-{y:04}{m:02}{d:02}-{:02}{:02}{:02}.{ext}", rem / 3600, rem / 60 % 60, rem % 60)
}

/// Days since 1970-01-01 as a (year, month, day): Howard Hinnant's `civil_from_days`.
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

impl Store {
    /// Saves `bytes` as `attachments/<name>` (`name 2.png`, … when one exists), returning the
    /// path from the note's folder for [`line`].
    pub fn attach(&self, id: &str, name: &str, bytes: &[u8]) -> Result<String, StoreError> {
        let name = name.replace(['/', '\\', '\0'], "-");
        if name.is_empty() || name.starts_with('.') {
            return Err(StoreError::Invalid(format!("“{name}” can't be an attachment's name")));
        }
        let dir = self.folder(id).join(FOLDER);
        fs::create_dir_all(&dir).map_err(|e| StoreError::Io(format!("can't create {}: {e}", dir.display())))?;
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s.to_owned(), format!(".{e}")),
            _ => (name.clone(), String::new()),
        };
        let mut file = name.clone();
        let mut n = 2;
        while dir.join(&file).exists() {
            file = format!("{stem} {n}{ext}");
            n += 1;
        }
        let path = dir.join(&file);
        let tmp = dir.join(format!(".{file}.tmp"));
        fs::write(&tmp, bytes).map_err(|e| StoreError::Io(format!("can't write {}: {e}", tmp.display())))?;
        fs::rename(&tmp, &path).map_err(|e| StoreError::Io(format!("can't save {}: {e}", path.display())))?;
        Ok(format!("{FOLDER}/{file}"))
    }

    /// Copies the image file at `from` into `attachments/`, keeping its name.
    pub fn attach_file(&self, id: &str, from: &Path) -> Result<String, StoreError> {
        if image_ext(from).is_none() {
            return Err(StoreError::Invalid(format!("{} isn't an image (png, jpg, gif, webp, svg…)", from.display())));
        }
        let bytes = fs::read(from).map_err(|e| StoreError::Io(format!("can't read {}: {e}", from.display())))?;
        let name = from.file_name().and_then(|n| n.to_str()).unwrap_or("image.png");
        self.attach(id, name, &bytes)
    }
}
