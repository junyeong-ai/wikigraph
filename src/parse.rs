use std::collections::HashSet;
use std::path::{Path, PathBuf};

use regex::Regex;
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct Page {
    pub id: String,
    pub path: PathBuf,
    pub title: String,
    pub outgoing: Vec<String>,
}

pub fn scan_vault(root: &Path) -> Result<Vec<Page>, String> {
    let wiki_dir = root.join("wiki");
    if !wiki_dir.exists() {
        return Err(format!("wiki/ directory not found at {}", wiki_dir.display()));
    }

    let wikilink_re = Regex::new(r"\[\[([^\]|]+)(?:\|[^\]]+)?\]\]").unwrap();
    let mut pages = Vec::new();

    for entry in WalkDir::new(&wiki_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "md"))
    {
        let path = entry.path();
        let rel = path.strip_prefix(root).unwrap_or(path);
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;

        let title = extract_title(&content, rel);
        let id = slug_from_path(rel);

        let mut outgoing = Vec::new();
        let mut seen = HashSet::new();
        for cap in wikilink_re.captures_iter(&content) {
            let target = normalize_slug(&cap[1]);
            if seen.insert(target.clone()) {
                outgoing.push(target);
            }
        }

        pages.push(Page { id, path: rel.to_path_buf(), title, outgoing });
    }

    Ok(pages)
}

fn extract_title(content: &str, path: &Path) -> String {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("# ") {
            return trimmed[2..].trim().to_string();
        }
        if trimmed == "---" {
            continue;
        }
        if trimmed.starts_with("title:") {
            let val = trimmed["title:".len()..].trim();
            return val.trim_matches('"').trim_matches('\'').to_string();
        }
    }
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("untitled")
        .to_string()
}

pub fn normalize_slug(raw: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let normalized: String = raw.nfkc().collect();
    normalized
        .trim()
        .to_lowercase()
        .replace(' ', "-")
        .replace('_', "-")
}

fn slug_from_path(rel: &Path) -> String {
    let s = rel
        .with_extension("")
        .to_string_lossy()
        .replace('\\', "/");
    normalize_slug(&s)
}
