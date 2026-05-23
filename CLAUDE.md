# wikigraph

Read-only wikilink graph analysis CLI for Obsidian vaults. Zero side effects unless `--fix` is explicitly passed.

## Quick Start

```bash
cargo test                                       # 60 unit + integration tests
cargo run -- --root tests/fixtures/small build    # run against 5-page fixture
cargo run -- --root tests/fixtures/small --json lint
```

## Source Layout

```
src/
├── main.rs        # clap CLI, dispatch, exit codes (0/1/2)
├── config.rs      # wikigraph.toml with #[serde(default, deny_unknown_fields)]
├── parse.rs       # vault scan (rayon), frontmatter, wikilink extraction, normalize_slug
├── graph.rs       # petgraph DiGraph with dual index (id_to_node + name_to_node)
├── index.rs       # index.md ↔ disk drift, --fix appends missing entries
├── normalize.rs   # slug scan + --fix (file rename + wikilink rewrite)
├── cluster.rs     # Louvain modularity optimization (undirected projection)
├── export.rs      # JSON graph export (nodes + edges + optional community)
└── output.rs      # report structs (Serialize) + text/JSON formatters
```

## Architecture

**Wikilink resolution** is filename-based: `[[concept-a]]` matches any `concept-a.md` regardless of directory depth. Anchors (`#heading`, `^block`) are stripped via `split_wikilink_target()` before resolution.

**Page IDs** are directory-qualified slugs (`wiki/concept-a`). Wikilink targets are filename-only slugs (`concept-a`). Graph lookup uses `name_to_node` (filename slug -> NodeIndex). On duplicate filenames across directories, first alphabetical page ID wins with a warning.

**Mutations** are gated: only `index::fix()` and `normalize::apply()` touch the filesystem, only when `--fix` is passed. `normalize::apply()` pre-checks all rename targets before any rename, and detects slug collisions in `scan()`.

**Determinism**: `parse_vault()` sorts + deduplicates file paths, then sorts parsed pages by ID. All output lists are sorted.

**Exit codes**: 0 = success or no findings. 1 = findings exist (orphans, broken links, drift, unapplied renames). 2 = runtime error.

## Commands

| Command | Finds | Exit 1 when |
|---|---|---|
| `build` | page/link/component stats | never |
| `hubs [--top N]` | highest-degree pages | never |
| `orphans` | zero-link pages | orphans found |
| `broken` | unresolved wikilinks | broken links found |
| `index-sync [--fix]` | index.md vs disk drift | unfixed drift remains |
| `normalize [--fix]` | denormalized filenames | unapplied renames |
| `cluster [--label] [--min-size N]` | Louvain communities, modularity | never |
| `export [--with-clusters]` | full node-link graph (JSON-only payload) | never |
| `lint` | all checks combined | any findings |

`--json` (global) wraps every command output in `{"ok": true, "data": {...}}`.

## Config: wikigraph.toml

Optional. Every field defaults. Unknown fields are rejected (`deny_unknown_fields`). `Config::validate()` rejects empty `separator` and empty `dirs`.

```toml
[scope]
dirs = ["wiki"]         # directories to scan (default: ["wiki"])
exclude = []            # glob patterns to skip
follow_links = false

[graph]
min_hub_degree = 5      # minimum degree to appear as hub in lint
orphan_exclude = []     # page IDs exempt from orphan checks

[normalize]
case = "lower"          # lower | preserve
separator = "-"         # slug word separator
unicode = "nfkc"        # nfkc | nfc | none

[cluster]
resolution = 1.0        # higher = smaller communities
max_iterations = 100
min_community_size = 1

[output]
format = "text"         # text | json (overridden by --json flag)
color = "auto"          # auto | always | never
```

## Error Handling

- Missing scan directory -> exit 2 with path
- Malformed markdown -> warn to stderr, skip file, continue
- Missing `wikigraph.toml` -> all defaults silently
- Invalid `wikigraph.toml` -> exit 2 with parse error context
- Missing `index.md` -> empty drift (nothing to compare)
- Normalize slug collision -> skip second file with warning
