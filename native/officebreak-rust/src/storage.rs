//! Storage and file helpers that depend only on the Rust standard library.
//!
//! Nothing here touches Android, egui or the document engines, so the tests run
//! on any machine without downloading crates:
//!
//!     rustc --edition 2021 --test native/officebreak-rust/src/storage.rs -o /tmp/storage-tests
//!     /tmp/storage-tests

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// Longest file name (in bytes) produced by [`safe_file_name`].
const MAX_NAME_BYTES: usize = 120;

const DOCUMENT_EXTENSIONS: &[&str] = &[
    "docx", "doc", "xml", "odt", "ott", "fodt", "rtf", "html", "htm", "md", "tex", "txt", "xlsx",
    "xlsm", "xls", "ods", "csv", "tsv", "pptx", "potx", "ppt", "odp",
];

pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut raw = path.as_os_str().to_owned();
    raw.push(suffix);
    PathBuf::from(raw)
}

/// Writes a file so that readers see either the old content or the new content.
/// The data goes to a temporary sibling, is flushed to disk, then renamed.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = with_suffix(path, &format!(".{}.tmp", NEXT_ID.fetch_add(1, Ordering::Relaxed)));
    let result = (|| {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// An ID that stays unique for calls made within the same instant.
pub fn unique_doc_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("doc_{nanos}_{}", NEXT_ID.fetch_add(1, Ordering::Relaxed))
}

/// Splits `Report.final.docx` into (`Report.final`, `Some("docx")`).
pub fn split_name(name: &str) -> (&str, Option<&str>) {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => (&name[..i], Some(&name[i + 1..])),
        _ => (name, None),
    }
}

/// Appends `default_ext` unless the name already ends in a known document extension.
pub fn ensure_extension(name: &str, default_ext: &str) -> String {
    let known = split_name(name)
        .1
        .map(|ext| DOCUMENT_EXTENSIONS.iter().any(|k| k.eq_ignore_ascii_case(ext)))
        .unwrap_or(false);
    if known {
        name.to_string()
    } else {
        format!("{}.{default_ext}", name.trim_end_matches('.'))
    }
}

/// The name a document is saved under: its own, or one ending in `native_ext`
/// (docx, xlsx or pptx) when the engine cannot write the format it was opened
/// from, or that format cannot hold the document's password.
pub fn save_name(name: &str, native_ext: &str, protected: bool) -> String {
    let (stem, ext) = split_name(name);
    let kept: &[&str] = match native_ext {
        "xlsx" => &["xlsx"],
        "pptx" => &["pptx", "potx"],
        _ if protected => &["docx", "odt", "ott"],
        _ => &["docx", "odt", "ott", "fodt", "rtf", "xml", "html", "htm", "md", "tex", "txt"],
    };
    if ext.is_some_and(|e| kept.iter().any(|k| k.eq_ignore_ascii_case(e))) {
        name.to_string()
    } else {
        format!("{stem}.{native_ext}")
    }
}

/// True for text formats, which cannot hold everything a document can contain.
pub fn loses_formatting(name: &str) -> bool {
    split_name(name)
        .1
        .is_some_and(|e| ["html", "htm", "md", "tex", "txt"].iter().any(|k| k.eq_ignore_ascii_case(e)))
}

fn truncate_to_boundary(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Turns a display name into one safe path component. Letters from any script
/// are kept, path separators and control characters are replaced, and long
/// names are shortened without losing the extension.
pub fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ' | '(' | ')') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_start_matches('.');
    if cleaned.is_empty() {
        return "Document".to_string();
    }
    if cleaned.len() <= MAX_NAME_BYTES {
        return cleaned.to_string();
    }
    match split_name(cleaned) {
        (stem, Some(ext)) if ext.len() < 16 => {
            format!("{}.{ext}", truncate_to_boundary(stem, MAX_NAME_BYTES - ext.len() - 1))
        }
        _ => truncate_to_boundary(cleaned, MAX_NAME_BYTES).to_string(),
    }
}

/// The file name for a copy in the user's folder: what was typed, without
/// characters file systems reject, ending in the extension of `original`.
/// `None` when nothing usable was typed.
pub fn renamed_copy(typed: &str, original: &str) -> Option<String> {
    let extension = split_name(original).1;
    let cleaned: String = typed
        .chars()
        .map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .collect();
    let mut stem = cleaned.trim();
    if let (shorter, Some(typed_extension)) = split_name(stem) {
        if extension.is_some_and(|e| e.eq_ignore_ascii_case(typed_extension)) {
            stem = shorter;
        }
    }
    let stem = stem.trim_start_matches('.').trim_end_matches('.').trim();
    if stem.is_empty() {
        return None;
    }
    let suffix = extension.map(|e| format!(".{e}")).unwrap_or_default();
    let stem = truncate_to_boundary(stem, MAX_NAME_BYTES.saturating_sub(suffix.len()));
    Some(format!("{stem}{suffix}"))
}

/// Returns `desired`, or `Name (2).ext`, `Name (3).ext`... until `taken` says no.
pub fn unique_name(desired: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(desired) {
        return desired.to_string();
    }
    let (stem, ext) = split_name(desired);
    let mut n = 2usize;
    loop {
        let candidate = match ext {
            Some(ext) => format!("{stem} ({n}).{ext}"),
            None => format!("{stem} ({n})"),
        };
        if !taken(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// Result of [`load_with_backup`].
pub struct IndexLoad<T> {
    pub value: Option<T>,
    /// The main file was unusable and the value came from the backup copy.
    pub used_backup: bool,
    /// A file existed but could not be used. A copy of it has been kept.
    pub damaged: bool,
}

/// Reads `path`, falling back to `path.bak`. A damaged main file is copied
/// aside so that a later save cannot destroy the only evidence of its content.
pub fn load_with_backup<T>(path: &Path, parse: impl Fn(&str) -> Option<T>) -> IndexLoad<T> {
    let backup = with_suffix(path, ".bak");
    if let Some(value) = fs::read_to_string(path).ok().and_then(|s| parse(&s)) {
        return IndexLoad { value: Some(value), used_backup: false, damaged: false };
    }
    let primary_exists = path.exists();
    if !primary_exists && !backup.exists() {
        return IndexLoad { value: None, used_backup: false, damaged: false };
    }
    if primary_exists {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = fs::copy(path, with_suffix(path, &format!(".corrupt-{secs}")));
    }
    let value = fs::read_to_string(&backup).ok().and_then(|s| parse(&s));
    let used_backup = value.is_some();
    IndexLoad { value, used_backup, damaged: true }
}

/// Saves `bytes` to `path`, first keeping the previous good version as `path.bak`.
pub fn save_with_backup(
    path: &Path,
    bytes: &[u8],
    is_valid: impl Fn(&str) -> bool,
) -> io::Result<()> {
    if let Ok(previous) = fs::read_to_string(path) {
        if is_valid(&previous) {
            write_atomic(&with_suffix(path, ".bak"), previous.as_bytes())?;
        }
    }
    write_atomic(path, bytes)
}

/// Reads the ID and display name back from a library file name such as
/// `doc_1700000000_3_Report.docx`. Used to rebuild a damaged index.
pub fn parse_library_file_name(file_name: &str) -> Option<(String, String)> {
    if file_name.ends_with(".tmp") {
        return None;
    }
    let mut parts = file_name.splitn(4, '_');
    let (prefix, time, seq, name) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if prefix != "doc" || !digits(time) || !digits(seq) || name.is_empty() {
        return None;
    }
    Some((format!("doc_{time}_{seq}"), name.to_string()))
}

/// Password protected OOXML files are OLE compound files, not plain ZIP archives.
pub fn is_ole_compound(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1])
}

fn be16(bytes: &[u8], at: usize) -> Option<u16> {
    let s = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([s[0], s[1]]))
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    let s = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

/// Structural check of a TrueType/OpenType file: the table directory must fit,
/// every table must lie inside the file and the essential tables must exist.
/// This rejects truncated or mislabelled files; it does not validate glyph data.
pub fn looks_like_font(bytes: &[u8]) -> bool {
    let start = if bytes.starts_with(b"ttcf") {
        match be32(bytes, 12) {
            Some(offset) => offset as usize,
            None => return false,
        }
    } else {
        0
    };
    let Some(version) = be32(bytes, start) else { return false };
    if ![0x0001_0000, 0x4F54_544F, 0x7472_7565].contains(&version) {
        return false;
    }
    let Some(count) = be16(bytes, start + 4) else { return false };
    if count == 0 || count > 512 {
        return false;
    }
    let mut found = 0u8;
    for i in 0..count as usize {
        let record = start + 12 + i * 16;
        let (Some(tag), Some(offset), Some(length)) = (
            bytes.get(record..record + 4),
            be32(bytes, record + 8),
            be32(bytes, record + 12),
        ) else {
            return false;
        };
        if u64::from(offset) + u64::from(length) > bytes.len() as u64 {
            return false;
        }
        found |= match tag {
            b"cmap" => 1,
            b"head" => 2,
            b"hhea" => 4,
            b"hmtx" => 8,
            b"maxp" => 16,
            _ => 0,
        };
    }
    found == 31
}

/// Decides when a changed document should be written to a recovery snapshot:
/// after a short pause in editing, or after a maximum interval of constant editing.
#[derive(Default)]
pub struct SnapshotClock {
    first_unsaved: Option<Instant>,
    last_edit: Option<Instant>,
}

impl SnapshotClock {
    pub fn note_edit(&mut self, now: Instant) {
        self.first_unsaved.get_or_insert(now);
        self.last_edit = Some(now);
    }

    pub fn is_dirty(&self) -> bool {
        self.first_unsaved.is_some()
    }

    pub fn due(&self, now: Instant, idle: Duration, max_wait: Duration) -> bool {
        match (self.first_unsaved, self.last_edit) {
            (Some(first), Some(last)) => {
                now.saturating_duration_since(last) >= idle
                    || now.saturating_duration_since(first) >= max_wait
            }
            _ => false,
        }
    }

    pub fn mark_clean(&mut self) {
        self.first_unsaved = None;
        self.last_edit = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ob-{label}-{}", unique_doc_id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn digits_only(s: &str) -> Option<String> {
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.to_string())
    }

    #[test]
    fn folder_copy_names_keep_the_extension() {
        assert_eq!(renamed_copy("Budget v2", "Budget.xlsx").as_deref(), Some("Budget v2.xlsx"));
        assert_eq!(renamed_copy(" Budget.XLSX ", "Budget.xlsx").as_deref(), Some("Budget.xlsx"));
        assert_eq!(renamed_copy("v1.5 notes", "a.docx").as_deref(), Some("v1.5 notes.docx"));
        assert_eq!(renamed_copy("a/b: c?", "a.docx").as_deref(), Some("a_b_ c_.docx"));
        assert_eq!(renamed_copy("Résumé, Ali's", "a.docx").as_deref(), Some("Résumé, Ali's.docx"));
        assert_eq!(renamed_copy("   ", "a.docx"), None);
        assert_eq!(renamed_copy("..", "a.docx"), None);
        let long = renamed_copy(&"é".repeat(200), "a.pptx").unwrap();
        assert!(long.len() <= MAX_NAME_BYTES && long.ends_with(".pptx"));
    }

    #[test]
    fn ids_never_repeat() {
        let ids: std::collections::HashSet<String> = (0..10_000).map(|_| unique_doc_id()).collect();
        assert_eq!(ids.len(), 10_000);
    }

    #[test]
    fn atomic_write_replaces_and_leaves_no_temp_file() {
        let dir = temp_dir("atomic");
        let path = dir.join("sub/file.bin");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(fs::read_dir(dir.join("sub")).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn atomic_write_reports_failure_and_keeps_old_content() {
        let dir = temp_dir("atomic-fail");
        let target = dir.join("folder");
        fs::create_dir_all(target.join("child")).unwrap();
        assert!(write_atomic(&target, b"data").is_err());
        assert!(target.join("child").is_dir());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn duplicate_names_get_a_number() {
        let taken = ["Report.docx", "Report (2).docx", "notes"];
        let is_taken = |n: &str| taken.iter().any(|t| t.eq_ignore_ascii_case(n));
        assert_eq!(unique_name("report.docx", is_taken), "report (3).docx");
        assert_eq!(unique_name("Other.docx", is_taken), "Other.docx");
        assert_eq!(unique_name("notes", is_taken), "notes (2)");
    }

    #[test]
    fn extensions_are_added_only_when_missing() {
        assert_eq!(ensure_extension("Report", "docx"), "Report.docx");
        assert_eq!(ensure_extension("Plan v1.2", "pptx"), "Plan v1.2.pptx");
        assert_eq!(ensure_extension("data.CSV", "xlsx"), "data.CSV");
        assert_eq!(ensure_extension("end.", "docx"), "end.docx");
    }

    #[test]
    fn every_import_type_is_saved_in_a_format_the_engine_writes() {
        // (native, extension opened, saved as, saved as with a password)
        let cases = [
            ("docx", "docx", "docx", "docx"),
            ("docx", "odt", "odt", "odt"),
            ("docx", "ott", "ott", "ott"),
            ("docx", "doc", "docx", "docx"),
            ("docx", "fodt", "fodt", "docx"),
            ("docx", "rtf", "rtf", "docx"),
            ("docx", "xml", "xml", "docx"),
            ("docx", "html", "html", "docx"),
            ("docx", "htm", "htm", "docx"),
            ("docx", "md", "md", "docx"),
            ("docx", "tex", "tex", "docx"),
            ("docx", "txt", "txt", "docx"),
            ("xlsx", "xlsx", "xlsx", "xlsx"),
            ("xlsx", "xlsm", "xlsx", "xlsx"),
            ("xlsx", "xls", "xlsx", "xlsx"),
            ("xlsx", "ods", "xlsx", "xlsx"),
            ("xlsx", "csv", "xlsx", "xlsx"),
            ("xlsx", "tsv", "xlsx", "xlsx"),
            ("pptx", "pptx", "pptx", "pptx"),
            ("pptx", "potx", "potx", "potx"),
            ("pptx", "ppt", "pptx", "pptx"),
            ("pptx", "odp", "pptx", "pptx"),
        ];
        for ext in DOCUMENT_EXTENSIONS {
            assert!(cases.iter().any(|c| c.1 == *ext), "no rule tested for .{ext}");
        }
        for (native, ext, plain, protected) in cases {
            let name = format!("Plan v1.2.{ext}");
            assert_eq!(save_name(&name, native, false), format!("Plan v1.2.{plain}"));
            assert_eq!(save_name(&name, native, true), format!("Plan v1.2.{protected}"));
        }
        assert_eq!(save_name("OLD.DOC", "docx", false), "OLD.docx");
        assert_eq!(save_name("Keep.DOCX", "docx", true), "Keep.DOCX");
        assert!(loses_formatting("a.TXT") && !loses_formatting("a.docx") && !loses_formatting("a.rtf"));
    }

    #[test]
    fn file_names_are_safe_and_bounded() {
        assert_eq!(safe_file_name("../a/b:c.docx"), "_a_b_c.docx");
        assert_eq!(safe_file_name("报告 (2).docx"), "报告 (2).docx");
        assert_eq!(safe_file_name("..."), "Document");
        let long = format!("{}.docx", "é".repeat(200));
        let short = safe_file_name(&long);
        assert!(short.len() <= MAX_NAME_BYTES && short.ends_with(".docx"));
    }

    #[test]
    fn damaged_index_falls_back_to_backup_and_is_preserved() {
        let dir = temp_dir("index");
        let path = dir.join("library.json");
        let valid = |s: &str| digits_only(s).is_some();

        let fresh = load_with_backup(&path, digits_only);
        assert!(fresh.value.is_none() && !fresh.damaged);

        save_with_backup(&path, b"1", valid).unwrap();
        save_with_backup(&path, b"2", valid).unwrap();
        fs::write(&path, b"cut off{").unwrap();

        let loaded = load_with_backup(&path, digits_only);
        assert_eq!(loaded.value.as_deref(), Some("1"));
        assert!(loaded.used_backup && loaded.damaged);
        assert!(fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().contains(".corrupt-")));

        // Saving over a damaged file must not copy the damage into the backup.
        save_with_backup(&path, b"3", valid).unwrap();
        assert_eq!(fs::read(with_suffix(&path, ".bak")).unwrap(), b"1");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn library_file_names_can_be_read_back() {
        assert_eq!(
            parse_library_file_name("doc_1700000000_3_My_Report.docx"),
            Some(("doc_1700000000_3".to_string(), "My_Report.docx".to_string()))
        );
        assert_eq!(parse_library_file_name("doc_1_2_a.docx.7.tmp"), None);
        assert_eq!(parse_library_file_name("notes.txt"), None);
    }

    #[test]
    fn encrypted_container_is_recognised() {
        assert!(is_ole_compound(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, 0]));
        assert!(!is_ole_compound(b"PK\x03\x04"));
    }

    fn tiny_font() -> Vec<u8> {
        let tags: [&[u8; 4]; 5] = [b"cmap", b"head", b"hhea", b"hmtx", b"maxp"];
        let data_start = 12 + tags.len() * 16;
        let mut font = vec![0, 1, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0];
        for (i, tag) in tags.iter().enumerate() {
            font.extend_from_slice(*tag);
            font.extend_from_slice(&0u32.to_be_bytes());
            font.extend_from_slice(&((data_start + i * 4) as u32).to_be_bytes());
            font.extend_from_slice(&4u32.to_be_bytes());
        }
        font.extend_from_slice(&[0u8; 20]);
        font
    }

    #[test]
    fn broken_fonts_are_rejected() {
        let good = tiny_font();
        assert!(looks_like_font(&good));
        assert!(!looks_like_font(&good[..good.len() - 1]));
        assert!(!looks_like_font(&[0, 1, 0, 0]));
        assert!(!looks_like_font(b"ttcf"));
        let mut missing_table = good.clone();
        missing_table[12] = b'x';
        assert!(!looks_like_font(&missing_table));
    }

    #[test]
    fn bundled_fonts_pass_the_check() {
        // Runs only from the repository root, as CI does.
        let Ok(entries) = fs::read_dir("fonts") else { return };
        for path in entries.flatten().map(|e| e.path()) {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if ext.eq_ignore_ascii_case("ttf") || ext.eq_ignore_ascii_case("otf") {
                assert!(looks_like_font(&fs::read(&path).unwrap()), "{}", path.display());
            }
        }
    }

    #[test]
    fn snapshots_wait_for_a_pause_but_not_forever() {
        let (idle, max) = (Duration::from_secs(4), Duration::from_secs(30));
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut clock = SnapshotClock::default();
        assert!(!clock.due(at(100), idle, max));
        clock.note_edit(t0);
        assert!(clock.is_dirty());
        assert!(!clock.due(at(3), idle, max));
        assert!(clock.due(at(4), idle, max));
        for s in (2..=30).step_by(2) {
            clock.note_edit(at(s));
        }
        assert!(clock.due(at(30), idle, max));
        clock.mark_clean();
        assert!(!clock.is_dirty() && !clock.due(at(99), idle, max));
    }
}
