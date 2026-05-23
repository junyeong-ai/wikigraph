use crate::parse::{self, Page};

pub fn find_denormalized(pages: &[Page]) -> Vec<(String, String)> {
    let mut fixes = Vec::new();
    for page in pages {
        let stem = page
            .path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        let normalized = parse::normalize_slug(stem);
        let current = stem.to_string();
        if current != normalized && !normalized.is_empty() {
            fixes.push((current, normalized));
        }
    }
    fixes.sort();
    fixes
}
