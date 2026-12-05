use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_SHELF_ITEMS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelfItem {
    pub path: PathBuf,
    pub name: String,
    pub size_bytes: u64,
    pub ext_badge: String,
    pub is_dir: bool,
}

#[derive(Default, Debug)]
pub struct ShelfStore {
    items: Vec<ShelfItem>,
}

impl ShelfStore {
    pub fn items(&self) -> &[ShelfItem] {
        &self.items
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn add_paths(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> usize {
        let mut added = 0;
        for path in paths {
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            let is_dir = meta.is_dir();
            let size_bytes = if is_dir { 0 } else { meta.len() };
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| path.display().to_string());
            let ext_badge = ext_badge_for_path(&path, is_dir);

            if let Some(pos) = self.items.iter().position(|existing| existing.path == path) {
                self.items.remove(pos);
            }
            self.items.insert(
                0,
                ShelfItem {
                    path,
                    name,
                    size_bytes,
                    ext_badge,
                    is_dir,
                },
            );
            if self.items.len() > MAX_SHELF_ITEMS {
                self.items.truncate(MAX_SHELF_ITEMS);
            }
            added += 1;
        }
        added
    }

    pub fn remove_at(&mut self, idx: usize) -> Option<ShelfItem> {
        if idx < self.items.len() {
            Some(self.items.remove(idx))
        } else {
            None
        }
    }

    pub fn clear(&mut self) -> bool {
        if self.items.is_empty() {
            return false;
        }
        self.items.clear();
        true
    }
}

pub fn ext_badge_for_path(path: &Path, is_dir: bool) -> String {
    if is_dir {
        return "DIR".to_string();
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.trim().to_ascii_uppercase())
        .filter(|e| !e.is_empty());
    match ext {
        Some(e) if e.len() <= 4 => e,
        Some(e) => e.chars().take(4).collect(),
        None => "FILE".to_string(),
    }
}

pub fn format_file_size(bytes: u64, is_dir: bool) -> String {
    if is_dir {
        return "Folder".to_string();
    }
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MB {
        format!("{:.0} KB", b / KB)
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{:.1} GB", b / GB)
    }
}

pub fn parse_uri_list(raw: &str) -> Vec<PathBuf> {
    raw.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let rest = line.strip_prefix("file://")?;
            let path_part = rest.strip_prefix("localhost").unwrap_or(rest);
            if !path_part.starts_with('/') {
                return None;
            }
            Some(PathBuf::from(percent_decode(path_part)))
        })
        .collect()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ext_badge_handles_dirs_extensions_and_plain_files() {
        assert_eq!(ext_badge_for_path(Path::new("/tmp/folder"), true), "DIR");
        assert_eq!(ext_badge_for_path(Path::new("/tmp/shot.png"), false), "PNG");
        assert_eq!(
            ext_badge_for_path(Path::new("/tmp/archive.tar.markdown"), false),
            "MARK"
        );
        assert_eq!(ext_badge_for_path(Path::new("/tmp/Makefile"), false), "FILE");
    }

    #[test]
    fn format_file_size_scales_units_cleanly() {
        assert_eq!(format_file_size(0, true), "Folder");
        assert_eq!(format_file_size(512, false), "512 B");
        assert_eq!(format_file_size(148 * 1024, false), "148 KB");
        assert_eq!(format_file_size(1_258_291, false), "1.2 MB");
    }

    #[test]
    fn parse_uri_list_decodes_file_urls_and_skips_comments() {
        let raw = "# comment\nfile:///tmp/my%20file.png\nhttps://example.com\nfile://localhost/tmp/a.txt\n";
        assert_eq!(
            parse_uri_list(raw),
            vec![
                PathBuf::from("/tmp/my file.png"),
                PathBuf::from("/tmp/a.txt"),
            ]
        );
    }

    #[test]
    fn shelf_store_deduplicates_caps_and_clears() {
        let dir = std::env::temp_dir().join(format!("notch-shelf-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let mut paths = Vec::new();
        for idx in 0..10 {
            let p = dir.join(format!("file-{idx}.txt"));
            fs::write(&p, format!("hello {idx}")).unwrap();
            paths.push(p);
        }

        let mut store = ShelfStore::default();
        assert_eq!(store.add_paths(paths.clone()), 10);
        assert_eq!(store.len(), MAX_SHELF_ITEMS);
        assert_eq!(store.items()[0].name, "file-9.txt");

        // Re-adding an existing item moves it to the top without duplicating.
        assert_eq!(store.add_paths([paths[5].clone()]), 1);
        assert_eq!(store.len(), MAX_SHELF_ITEMS);
        assert_eq!(store.items()[0].name, "file-5.txt");

        assert!(store.remove_at(0).is_some());
        assert_eq!(store.len(), MAX_SHELF_ITEMS - 1);
        assert!(store.clear());
        assert!(store.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
