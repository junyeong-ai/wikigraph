# wikigraph

Read-only wikilink graph analysis CLI for Obsidian vaults.
Designed for 1,000+ page wikis. Zero side effects.

## Identity

wikigraph answers "what is the structural state of this wiki?"
It does NOT create content (wiki skill), enforce rules (nodex), or fetch data (scripts).

```
f(directory) → structural report
```

No network. No LLM. No file mutations. No required config.

## Architecture

```
src/
├── main.rs          # CLI dispatch (clap)
├── config.rs        # wikigraph.toml loading (optional file, defaults for everything)
├── parse.rs         # Markdown scanner: wikilink extraction, frontmatter, title
├── graph.rs         # Adjacency model: hubs, orphans, components, broken links
├── normalize.rs     # NFKC slug normalization, rename detection
├── index.rs         # index.md ↔ disk drift detection and sync
├── cluster.rs       # Community detection (petgraph + Leiden, v0.3+)
└── output.rs        # Human-readable + JSON formatters
```

## Commands

| Command | Purpose | Output |
|---|---|---|
| `build` | Parse all wiki markdown, report node/edge/component counts | Stats |
| `hubs [--top N]` | Pages with highest total degree (incoming + outgoing) | Ranked list |
| `orphans` | Pages with zero links in either direction | List |
| `broken` | Wikilinks pointing to non-existent pages | Source → target pairs |
| `index-sync [--fix]` | Diff index.md links vs pages on disk | Drift report, optional auto-fix |
| `normalize [--fix]` | Find slugs violating NFKC/lowercase/hyphen convention | Rename pairs, optional auto-fix |
| `cluster` | Community detection on wikilink graph (v0.3+) | Topic groups with labels |
| `lint` | Run all checks in one pass | Combined report |
| `export [--format json\|graphml]` | Export full graph for external tools | Structured data |

## Config: wikigraph.toml (optional)

Every field has a sensible default. The file is never required.

```toml
[scope]
dirs = ["wiki/"]                    # directories to scan (default: ["wiki/"])
exclude = ["wiki/log.md"]           # glob patterns to skip
follow_links = false                # follow symlinks (default: false)

[graph]
hub_min_degree = 5                  # minimum degree to flag as hub (default: 5)
orphan_exclude = ["wiki/index", "wiki/log"]  # IDs exempt from orphan detection

[normalize]
case = "lower"                      # lower | preserve (default: lower)
separator = "-"                     # slug word separator (default: "-")
unicode = "nfkc"                    # nfkc | nfc | none (default: nfkc)

[cluster]                           # v0.3+
algorithm = "leiden"                # leiden | louvain (default: leiden)
resolution = 1.0                    # clustering resolution
max_community_fraction = 0.25       # split communities larger than this

[output]
format = "text"                     # text | json (default: text, overridden by --json)
color = "auto"                      # auto | always | never
```

## Design Principles

1. **Pure function**: input is a directory path, output is a report. No mutations unless explicitly --fix.
2. **Config optional**: every setting has a default. wikigraph works on any vault with zero setup.
3. **Scale to 1000+**: use streaming parsers, avoid loading all file contents into memory simultaneously. Index by ID (HashMap), not by content.
4. **Deterministic**: same input directory always produces same output. No randomness, no timestamps in output.
5. **Composable**: `--json` output on every command for piping into jq, scripts, or the wiki skill.
6. **Incremental-ready**: file hashing for future `--since` support (skip unchanged files on re-scan).

## Performance Budget (1000 pages target)

- `build`: < 500ms (parse + graph construction)
- `hubs/orphans/broken`: < 50ms after build
- `lint`: < 1s total
- Memory: < 100MB for 1000 pages × 10KB average

## Error Handling

- Missing wiki/ directory → exit 2 with clear message
- Malformed markdown → warn and skip file, continue scan
- Missing wikigraph.toml → use all defaults, no warning
- Invalid wikigraph.toml → exit 2 with parse error location

## Relationship to Other Tools

| Tool | Relationship |
|---|---|
| wiki skill | wikigraph is called BY the skill for `/wiki lint` and `/wiki status` |
| nodex | Separate concern. nodex governs AI Plan/Meeting/Onboarding; wikigraph analyzes wiki/ |
| Obsidian MCP | wikigraph reads files directly; MCP reads through Obsidian. Both valid, different contexts |
