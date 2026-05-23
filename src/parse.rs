use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use anyhow::{Context, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use rayon::prelude::*;
use regex::Regex;
use unicode_normalization::UnicodeNormalization;
use walkdir::WalkDir;

use crate::config::{CaseRule, Config, UnicodeRule};

pub static WIKILINK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[\[([^\]|]+)(?:\|[^\]]+)?\]\]").unwrap());

#[derive(Debug, Clone)]
pub struct Page {
    pub id: String,
    pub path: PathBuf,
    pub title: String,
    pub outgoing: Vec<String>,
    #[allow(dead_code)]
    pub frontmatter: Frontmatter,
}

#[derive(Debug, Clone, Default)]
pub struct Frontmatter {
    pub title: Option<String>,
    pub confidence: Option<String>,
    pub sources: Vec<String>,
    pub created: Option<String>,
    pub updated: Option<String>,
    pub tags: Vec<String>,
}

pub fn parse_vault(root: &Path, config: &Config) -> Result<Vec<Page>> {
    let exclude = build_exclude_set(&config.scope.exclude)?;
    let mut file_paths: Vec<PathBuf> = Vec::new();

    for dir in &config.scope.dirs {
        let scan_dir = root.join(dir);
        if !scan_dir.exists() {
            anyhow::bail!("scan directory not found: {}", scan_dir.display());
        }

        let walker = WalkDir::new(&scan_dir).follow_links(config.scope.follow_links);

        for entry in walker {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    eprintln!("warning: skipping unreadable path: {e}");
                    continue;
                }
            };
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "md") {
                let rel = path.strip_prefix(root).unwrap_or(path);
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                if !exclude.is_match(&rel_str) {
                    file_paths.push(path.to_path_buf());
                }
            }
        }
    }

    file_paths.sort();
    file_paths.dedup();

    let mut pages: Vec<Page> = file_paths
        .par_iter()
        .map(|path| match parse_file(path, root, config) {
            Ok(page) => Some(page),
            Err(e) => {
                eprintln!("warning: skipping {}: {e}", path.display());
                None
            }
        })
        .collect::<Vec<_>>()
        .into_iter()
        .flatten()
        .collect();

    pages.sort_by(|a, b| a.id.cmp(&b.id));

    Ok(pages)
}

fn parse_file(path: &Path, root: &Path, config: &Config) -> Result<Page> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;

    let content = raw.strip_prefix('\u{feff}').unwrap_or(&raw);

    let (frontmatter, body) = split_and_parse_frontmatter(content);

    let title = frontmatter
        .title
        .clone()
        .or_else(|| extract_first_heading(body))
        .unwrap_or_else(|| {
            path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("untitled")
                .to_owned()
        });

    let rel = path.strip_prefix(root).unwrap_or(path);
    let id = slug_from_path(rel, config);

    let mut outgoing = Vec::new();
    let mut seen = HashSet::new();
    for cap in WIKILINK_RE.captures_iter(body) {
        let (raw_target, _) = split_wikilink_target(&cap[1]);
        if raw_target.is_empty() {
            continue;
        }
        let target = normalize_slug(raw_target, config);
        if !target.is_empty() && seen.insert(target.clone()) {
            outgoing.push(target);
        }
    }

    Ok(Page {
        id,
        path: rel.to_path_buf(),
        title,
        outgoing,
        frontmatter,
    })
}

fn split_and_parse_frontmatter(content: &str) -> (Frontmatter, &str) {
    let Some(first_nl) = content.find('\n') else {
        return (Frontmatter::default(), content);
    };

    if content[..first_nl].trim() != "---" {
        return (Frontmatter::default(), content);
    }

    let after_open = first_nl + 1;
    let rest = &content[after_open..];

    let mut search = 0;
    loop {
        let Some(p) = rest[search..].find("---") else {
            return (Frontmatter::default(), content);
        };
        let pos = search + p;

        let at_line_start = pos == 0 || rest.as_bytes()[pos - 1] == b'\n';
        let after = pos + 3;

        let at_line_end = if after >= rest.len() {
            true
        } else {
            let remaining_line = &rest[after..];
            let nl_pos = remaining_line.find('\n').unwrap_or(remaining_line.len());
            remaining_line[..nl_pos].trim().is_empty()
        };

        if at_line_start && at_line_end {
            let fm_text = rest[..pos].trim_end_matches(['\n', '\r']);

            let mut body_start = after;
            if body_start < rest.len() && rest.as_bytes()[body_start] == b'\r' {
                body_start += 1;
            }
            if body_start < rest.len() && rest.as_bytes()[body_start] == b'\n' {
                body_start += 1;
            }

            let body = if body_start <= rest.len() {
                &rest[body_start..]
            } else {
                ""
            };

            let fm = parse_frontmatter_text(fm_text);
            return (fm, body);
        }

        search = after;
    }
}

fn parse_frontmatter_text(text: &str) -> Frontmatter {
    let mut fm = Frontmatter::default();
    let mut current_list: Option<&str> = None;

    for line in text.lines() {
        let trimmed = line.trim();

        if trimmed.is_empty() {
            continue;
        }

        if let Some(field) = current_list {
            if let Some(item) = trimmed.strip_prefix("- ") {
                let value = unquote(item.trim());
                match field {
                    "sources" => fm.sources.push(value),
                    "tags" => fm.tags.push(value),
                    _ => {}
                }
                continue;
            }
            current_list = None;
        }

        if let Some((key, value)) = trimmed.split_once(':') {
            let key = key.trim();
            let value = value.trim();

            match key {
                "title" => fm.title = Some(unquote(value)),
                "confidence" if !value.is_empty() => {
                    fm.confidence = Some(unquote(value));
                }
                "created" if !value.is_empty() => {
                    fm.created = Some(unquote(value));
                }
                "updated" if !value.is_empty() => {
                    fm.updated = Some(unquote(value));
                }
                "sources" => {
                    if value.is_empty() {
                        current_list = Some("sources");
                    } else if let Some(inner) =
                        value.strip_prefix('[').and_then(|v| v.strip_suffix(']'))
                    {
                        fm.sources = split_inline_list(inner);
                    }
                }
                "tags" => {
                    if value.is_empty() {
                        current_list = Some("tags");
                    } else if let Some(inner) =
                        value.strip_prefix('[').and_then(|v| v.strip_suffix(']'))
                    {
                        fm.tags = split_inline_list(inner);
                    }
                }
                _ => {}
            }
        }
    }

    fm
}

fn split_inline_list(text: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for c in text.chars() {
        match (quote, c) {
            (None, '"' | '\'') if current.trim().is_empty() => {
                quote = Some(c);
                current.push(c);
            }
            (Some(q), c) if c == q => {
                quote = None;
                current.push(c);
            }
            (None, ',') => {
                let trimmed = current.trim();
                if !trimmed.is_empty() {
                    items.push(unquote(trimmed));
                }
                current.clear();
            }
            (_, c) => current.push(c),
        }
    }
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        items.push(unquote(trimmed));
    }
    items
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        s[1..s.len() - 1].to_owned()
    } else {
        s.to_owned()
    }
}

fn extract_first_heading(body: &str) -> Option<String> {
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(heading) = trimmed.strip_prefix("# ") {
            return Some(heading.trim().to_owned());
        }
    }
    None
}

pub(crate) fn split_wikilink_target(target: &str) -> (&str, &str) {
    if let Some(pos) = target.find('#') {
        (&target[..pos], &target[pos..])
    } else if let Some(pos) = target.find('^') {
        (&target[..pos], &target[pos..])
    } else {
        (target, "")
    }
}

pub fn normalize_slug(raw: &str, config: &Config) -> String {
    let normalized: String = match config.normalize.unicode {
        UnicodeRule::Nfkc => raw.nfkc().collect(),
        UnicodeRule::Nfc => raw.nfc().collect(),
        UnicodeRule::None => raw.to_owned(),
    };

    let mut result = normalized.trim().to_owned();

    match config.normalize.case {
        CaseRule::Lower => result = result.to_lowercase(),
        CaseRule::Preserve => {}
    }

    let sep = &config.normalize.separator;
    result = result.replace([' ', '_'], sep);

    result
}

pub fn slug_from_path(rel: &Path, config: &Config) -> String {
    let s = rel.with_extension("").to_string_lossy().replace('\\', "/");
    normalize_slug(&s, config)
}

fn build_exclude_set(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob =
            Glob::new(pattern).with_context(|| format!("invalid exclude pattern: {pattern}"))?;
        builder.add(glob);
    }
    Ok(builder.build()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn default_config() -> Config {
        Config::default()
    }

    #[test]
    fn normalize_slug_basic() {
        let config = default_config();
        assert_eq!(normalize_slug("Concept A", &config), "concept-a");
        assert_eq!(normalize_slug("foo_bar", &config), "foo-bar");
        assert_eq!(normalize_slug("  spaces  ", &config), "spaces");
        assert_eq!(normalize_slug("UPPER", &config), "upper");
    }

    #[test]
    fn normalize_slug_unicode() {
        let config = default_config();
        let result = normalize_slug("\u{ff21}\u{ff22}", &config); // Ａ Ｂ fullwidth
        assert_eq!(result, "ab");
    }

    #[test]
    fn normalize_slug_preserve_case() {
        let mut config = default_config();
        config.normalize.case = CaseRule::Preserve;
        assert_eq!(normalize_slug("FooBar", &config), "FooBar");
    }

    #[test]
    fn frontmatter_basic() {
        let content = "---\ntitle: Hello World\nconfidence: extracted\n---\nBody text\n";
        let (fm, body) = split_and_parse_frontmatter(content);
        assert_eq!(fm.title.as_deref(), Some("Hello World"));
        assert_eq!(fm.confidence.as_deref(), Some("extracted"));
        assert_eq!(body.trim(), "Body text");
    }

    #[test]
    fn frontmatter_quoted_title() {
        let content = "---\ntitle: \"Foo: Bar\"\n---\nbody\n";
        let (fm, _) = split_and_parse_frontmatter(content);
        assert_eq!(fm.title.as_deref(), Some("Foo: Bar"));
    }

    #[test]
    fn frontmatter_list_fields() {
        let content = "---\ntags:\n  - ai\n  - ml\nsources:\n  - https://example.com\n---\n";
        let (fm, _) = split_and_parse_frontmatter(content);
        assert_eq!(fm.tags, vec!["ai", "ml"]);
        assert_eq!(fm.sources, vec!["https://example.com"]);
    }

    #[test]
    fn frontmatter_inline_list() {
        let content = "---\ntags: [ai, ml, rust]\n---\n";
        let (fm, _) = split_and_parse_frontmatter(content);
        assert_eq!(fm.tags, vec!["ai", "ml", "rust"]);
    }

    #[test]
    fn no_frontmatter() {
        let content = "# Just a heading\n\nSome body text.\n";
        let (fm, body) = split_and_parse_frontmatter(content);
        assert!(fm.title.is_none());
        assert_eq!(body, content);
    }

    #[test]
    fn unclosed_frontmatter() {
        let content = "---\ntitle: Oops\nno closing delimiter\n";
        let (fm, body) = split_and_parse_frontmatter(content);
        assert!(fm.title.is_none());
        assert_eq!(body, content);
    }

    #[test]
    fn frontmatter_body_title_not_extracted() {
        let content = "---\nconfidence: high\n---\ntitle: not frontmatter\n";
        let (fm, _) = split_and_parse_frontmatter(content);
        assert!(fm.title.is_none());
        assert_eq!(fm.confidence.as_deref(), Some("high"));
    }

    #[test]
    fn wikilink_extraction() {
        let re = &*WIKILINK_RE;
        let text = "Link to [[Foo]] and [[Bar|display]] and [[Baz]]";
        let targets: Vec<&str> = re
            .captures_iter(text)
            .map(|c| c.get(1).unwrap().as_str())
            .collect();
        assert_eq!(targets, vec!["Foo", "Bar", "Baz"]);
    }

    #[test]
    fn bom_handling() {
        let content = "\u{feff}---\ntitle: BOM Test\n---\nbody\n";
        let (fm, body) =
            split_and_parse_frontmatter(content.strip_prefix('\u{feff}').unwrap_or(content));
        assert_eq!(fm.title.as_deref(), Some("BOM Test"));
        assert_eq!(body.trim(), "body");
    }

    #[test]
    fn slug_from_path_basic() {
        let config = default_config();
        let path = Path::new("wiki/Concept A.md");
        assert_eq!(slug_from_path(path, &config), "wiki/concept-a");
    }

    #[test]
    fn split_inline_list_handles_quoted_commas() {
        assert_eq!(split_inline_list("ai, ml, rust"), vec!["ai", "ml", "rust"]);
        assert_eq!(split_inline_list(r#""a, b", c"#), vec!["a, b", "c"]);
        assert_eq!(
            split_inline_list(r"'first, item', second"),
            vec!["first, item", "second"]
        );
        assert!(split_inline_list("").is_empty());
        assert!(split_inline_list("   ").is_empty());
    }

    #[test]
    fn split_inline_list_mid_token_quote_is_literal() {
        // Quote in the middle of a token does NOT activate quote mode —
        // the comma must still split the list.
        assert_eq!(
            split_inline_list(r#"a"in"middle, b"#),
            vec![r#"a"in"middle"#, "b"]
        );
    }

    #[test]
    fn unquote_balanced() {
        assert_eq!(unquote("\"hello\""), "hello");
        assert_eq!(unquote("'hello'"), "hello");
        assert_eq!(unquote("hello"), "hello");
        assert_eq!(unquote("\"hello"), "\"hello");
    }

    #[test]
    fn frontmatter_dates() {
        let content = "---\ncreated: 2024-01-15\nupdated: 2024-03-20\n---\n";
        let (fm, _) = split_and_parse_frontmatter(content);
        assert_eq!(fm.created.as_deref(), Some("2024-01-15"));
        assert_eq!(fm.updated.as_deref(), Some("2024-03-20"));
    }

    #[test]
    fn empty_frontmatter() {
        let content = "---\n---\nbody only\n";
        let (fm, body) = split_and_parse_frontmatter(content);
        assert!(fm.title.is_none());
        assert_eq!(body.trim(), "body only");
    }

    #[test]
    fn split_target_heading() {
        assert_eq!(split_wikilink_target("Page#Heading"), ("Page", "#Heading"));
        assert_eq!(split_wikilink_target("Page#"), ("Page", "#"));
    }

    #[test]
    fn split_target_block_ref() {
        assert_eq!(
            split_wikilink_target("Page^block-id"),
            ("Page", "^block-id")
        );
    }

    #[test]
    fn split_target_plain() {
        assert_eq!(split_wikilink_target("plain-page"), ("plain-page", ""));
    }

    #[test]
    fn split_target_anchor_only() {
        assert_eq!(
            split_wikilink_target("#heading-only"),
            ("", "#heading-only")
        );
    }

    #[test]
    fn unquote_single_char_quote() {
        assert_eq!(unquote("\""), "\"");
        assert_eq!(unquote("'"), "'");
    }
}
