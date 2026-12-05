use std::collections::VecDeque;

pub const MAX_CLIPBOARD_ITEMS: usize = 10;
pub const MAX_PINNED_ITEMS: usize = 5;
pub const MAX_CLIPBOARD_ITEM_BYTES: usize = 16_384;
const PREVIEW_MAX_CHARS: usize = 44;

/// Returns `true` when `text` is non-whitespace and within `MAX_CLIPBOARD_ITEM_BYTES`.
pub fn is_valid_clip_text(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= MAX_CLIPBOARD_ITEM_BYTES
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardItem {
    pub text: String,
    pub pinned: bool,
}

#[derive(Debug, Default)]
pub struct ClipboardHistory {
    items: VecDeque<ClipboardItem>,
}

impl ClipboardHistory {
    pub fn items(&self) -> &VecDeque<ClipboardItem> {
        &self.items
    }

    pub fn pinned_count(&self) -> usize {
        self.items.iter().filter(|item| item.pinned).count()
    }

    pub fn pinned_texts(&self) -> Vec<String> {
        self.items
            .iter()
            .filter(|item| item.pinned)
            .map(|item| item.text.clone())
            .collect()
    }

    /// Seeds persisted pinned items at startup (ignoring blank or duplicate entries).
    pub fn seed_pinned(&mut self, pinned: Vec<String>) {
        for text in pinned {
            if self.pinned_count() >= MAX_PINNED_ITEMS || self.items.len() >= MAX_CLIPBOARD_ITEMS {
                break;
            }
            if !is_valid_clip_text(&text) || self.items.iter().any(|item| item.text == text) {
                continue;
            }
            let idx = self.pinned_count();
            self.items.insert(
                idx,
                ClipboardItem {
                    text,
                    pinned: true,
                },
            );
        }
    }

    /// Adds a copied string to the front of unpinned items, ignoring
    /// whitespace-only text, keeping pinned items anchored at the front,
    /// and moving any existing unpinned duplicate to the front of unpinned items.
    /// Returns `true` if changed.
    pub fn push(&mut self, text: &str) -> bool {
        if !is_valid_clip_text(text) {
            return false;
        }
        let pinned_count = self.pinned_count();
        if let Some(pos) = self.items.iter().position(|item| item.text == text) {
            if self.items[pos].pinned || pos == pinned_count {
                return false;
            }
            let existing = self.items.remove(pos).expect("valid index");
            self.items.insert(pinned_count, existing);
            return true;
        }
        self.items.insert(
            pinned_count,
            ClipboardItem {
                text: text.to_string(),
                pinned: false,
            },
        );
        while self.items.len() > MAX_CLIPBOARD_ITEMS {
            if self.items.back().is_some_and(|back| !back.pinned) {
                self.items.pop_back();
            } else {
                break;
            }
        }
        true
    }

    /// Toggles the pinned state of `text`. Returns `true` if changed, `false`
    /// if `text` was not found or `MAX_PINNED_ITEMS` has already been reached.
    pub fn toggle_pin(&mut self, text: &str) -> bool {
        let Some(pos) = self.items.iter().position(|item| item.text == text) else {
            return false;
        };
        let pinned_count = self.pinned_count();
        if self.items[pos].pinned {
            let mut item = self.items.remove(pos).expect("valid index");
            item.pinned = false;
            self.items.insert(pinned_count - 1, item);
            true
        } else if pinned_count < MAX_PINNED_ITEMS {
            let mut item = self.items.remove(pos).expect("valid index");
            item.pinned = true;
            self.items.insert(pinned_count, item);
            true
        } else {
            false
        }
    }

    /// Removes all unpinned items while keeping pinned items intact, returning
    /// the removed texts in their original order.
    pub fn clear_unpinned(&mut self) -> Vec<String> {
        let mut removed = Vec::new();
        self.items.retain(|item| {
            if item.pinned {
                true
            } else {
                removed.push(item.text.clone());
                false
            }
        });
        removed
    }

    /// Re-inserts saved unpinned items at the unpinned section, ignoring
    /// duplicates and capping total items at `MAX_CLIPBOARD_ITEMS`.
    pub fn restore_unpinned(&mut self, saved: Vec<String>) {
        for text in saved {
            if self.items.len() >= MAX_CLIPBOARD_ITEMS {
                break;
            }
            if !is_valid_clip_text(&text) || self.items.iter().any(|item| item.text == text) {
                continue;
            }
            self.items.push_back(ClipboardItem {
                text,
                pinned: false,
            });
        }
    }
}

pub fn format_preview(text: &str) -> String {
    let collapsed: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = collapsed.chars();
    let preview: String = chars.by_ref().take(PREVIEW_MAX_CHARS).collect();
    if chars.next().is_some() {
        format!("{preview}…")
    } else {
        preview
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_whitespace_and_deduplicates() {
        let mut h = ClipboardHistory::default();
        assert!(!h.push("   \n\t "));
        assert!(h.push("first"));
        assert!(h.push("second"));
        assert!(!h.push("second"));
        assert!(h.push("first"));
        assert_eq!(h.items().len(), 2);
        assert_eq!(h.items()[0].text, "first");
        assert_eq!(h.items()[1].text, "second");
    }

    #[test]
    fn caps_at_max_items() {
        let mut h = ClipboardHistory::default();
        for i in 0..15 {
            assert!(h.push(&format!("item-{i}")));
        }
        assert_eq!(h.items().len(), MAX_CLIPBOARD_ITEMS);
        assert_eq!(h.items()[0].text, "item-14");
        assert_eq!(h.items()[9].text, "item-5");
    }

    #[test]
    fn formats_multiline_preview() {
        assert_eq!(format_preview("  hello\n   world\t! "), "hello world !");
        let long = "a".repeat(60);
        let preview = format_preview(&long);
        assert!(preview.ends_with('…'));
        assert_eq!(preview.chars().count(), PREVIEW_MAX_CHARS + 1);
    }

    #[test]
    fn pinned_items_stay_at_top_and_never_evicted() {
        let mut h = ClipboardHistory::default();
        assert!(h.push("keep-me"));
        assert!(h.push("other"));
        assert!(h.toggle_pin("keep-me"));
        assert_eq!(h.items()[0], ClipboardItem { text: "keep-me".into(), pinned: true });
        assert!(!h.push("keep-me"));

        for i in 0..15 {
            assert!(h.push(&format!("new-{i}")));
        }
        assert_eq!(h.items().len(), MAX_CLIPBOARD_ITEMS);
        assert_eq!(h.items()[0], ClipboardItem { text: "keep-me".into(), pinned: true });
        assert_eq!(h.items()[1].text, "new-14");
        assert_eq!(h.items()[9].text, "new-6");
    }

    #[test]
    fn respects_max_pinned_items_and_unpins_to_front_of_unpinned() {
        let mut h = ClipboardHistory::default();
        for i in 0..7 {
            assert!(h.push(&format!("item-{i}")));
        }
        for i in 0..MAX_PINNED_ITEMS {
            assert!(h.toggle_pin(&format!("item-{i}")));
        }
        assert_eq!(h.pinned_count(), MAX_PINNED_ITEMS);
        assert!(!h.toggle_pin("item-5"));
        assert_eq!(h.pinned_count(), MAX_PINNED_ITEMS);

        assert!(h.toggle_pin("item-0"));
        assert_eq!(h.pinned_count(), MAX_PINNED_ITEMS - 1);
        assert_eq!(
            h.items()[MAX_PINNED_ITEMS - 1],
            ClipboardItem { text: "item-0".into(), pinned: false }
        );
    }

    #[test]
    fn clear_unpinned_and_restore_unpinned_preserve_pinned() {
        let mut h = ClipboardHistory::default();
        assert!(h.push("u1"));
        assert!(h.push("p1"));
        assert!(h.push("u2"));
        assert!(h.toggle_pin("p1"));

        let saved = h.clear_unpinned();
        assert_eq!(saved, vec!["u2".to_string(), "u1".to_string()]);
        assert_eq!(h.items().len(), 1);
        assert_eq!(h.items()[0], ClipboardItem { text: "p1".into(), pinned: true });

        h.restore_unpinned(saved);
        assert_eq!(h.items().len(), 3);
        assert_eq!(h.items()[0], ClipboardItem { text: "p1".into(), pinned: true });
        assert_eq!(h.items()[1], ClipboardItem { text: "u2".into(), pinned: false });
        assert_eq!(h.items()[2], ClipboardItem { text: "u1".into(), pinned: false });
    }

    #[test]
    fn seeds_and_exports_pinned_items() {
        let mut h = ClipboardHistory::default();
        h.seed_pinned(vec!["p1".into(), "  ".into(), "p1".into(), "p2".into()]);
        assert_eq!(h.pinned_texts(), vec!["p1".to_string(), "p2".to_string()]);
        assert!(h.push("u1"));
        assert_eq!(h.items().len(), 3);
        assert_eq!(h.items()[0], ClipboardItem { text: "p1".into(), pinned: true });
        assert_eq!(h.items()[1], ClipboardItem { text: "p2".into(), pinned: true });
        assert_eq!(h.items()[2], ClipboardItem { text: "u1".into(), pinned: false });
    }

    #[test]
    fn skips_oversized_clipboard_entries() {
        let mut h = ClipboardHistory::default();
        let at_limit = "x".repeat(MAX_CLIPBOARD_ITEM_BYTES);
        let too_big = "x".repeat(MAX_CLIPBOARD_ITEM_BYTES + 1);

        assert!(h.push(&at_limit));
        assert!(!h.push(&too_big));
        assert_eq!(h.items().len(), 1);

        h.seed_pinned(vec![too_big.clone(), "ok".into()]);
        assert_eq!(h.pinned_texts(), vec!["ok".to_string()]);
    }
}
