# wikigraph — Implementation Plan

## Context

A personal Obsidian wiki following the Karpathy LLM Wiki pattern grows to 1,000+ pages through daily AI briefing ingestion, team digest accumulation, and manual knowledge curation. The wiki skill (Claude Code) handles content creation; wikigraph handles structural analysis.

## Phase 1: Foundation (v0.2) — COMPLETE

Goal: robust parsing, correct graph construction, all read-only commands working, config system, JSON output.

- [x] Config system with `wikigraph.toml` (optional, defaults for everything, `deny_unknown_fields`)
- [x] Parser with frontmatter boundary detection, BOM handling, glob exclude, parallel parse via rayon
- [x] petgraph `DiGraph` with dual index (`id_to_node` + `name_to_node`), filename-based wikilink resolution
- [x] Wikilink anchor stripping (`#heading`, `^block`) via `split_wikilink_target`
- [x] `index.md` ↔ disk drift detection with `--fix`
- [x] Slug normalization with `--fix` (file rename + body wikilink rewrite, anchors preserved)
- [x] Structured Report types + JSON envelope (`{"ok": true, "data": {...}}`)
- [x] Exit codes: 0 success, 1 findings, 2 runtime error
- [x] 60+ tests (unit + CLI integration)

## Phase 2: Graph Intelligence (v0.3) — DONE

Goal: surface topic structure and expose the full graph for external tooling.

### 2.1 Community Clustering (`src/cluster.rs`) — DONE

- [x] Louvain modularity optimization on the undirected projection of the petgraph `DiGraph`
- [x] Config: `cluster.resolution`, `cluster.max_iterations`, `cluster.min_community_size`
- [x] `wikigraph cluster [--label] [--min-size N]` — communities sorted by size, deterministic ids
- [x] Label = highest-degree page id in the community
- [x] Performance: < 50ms for 1000 nodes (50× under budget)

### 2.2 Graph Export (`src/export.rs`) — DONE

- [x] `wikigraph export [--with-clusters]` — JSON `{nodes: [...], edges: [...]}` with optional community assignments
- [x] Deterministic ordering (nodes by id, edges by source/target)
- [x] Consumed by external scripts, wiki skill integration, downstream analytics

## Phase 3: Intelligence (v0.4)

Goal: semantic-aware analysis beyond pure graph structure.

### 3.1 Confidence Aggregation

- [ ] Read `confidence` frontmatter (already parsed in Phase 1)
- [ ] `wikigraph confidence` → % extracted / inferred / ambiguous
- [ ] `wikigraph confidence --ambiguous` → list ambiguous concepts

### 3.2 Staleness Detection

- [ ] Read `created` / `updated` frontmatter (already parsed in Phase 1)
- [ ] Flag pages older than `config.stale_days` (default: 90)
- [ ] Cross-reference with hub status: stale hubs are highest priority

## Phase 4: Production (v1.0)

Goal: CI-ready, installable, documented.

- [ ] `wikigraph lint --json --exit-code` for CI gates
- [ ] Pre-commit hook example
- [ ] `cargo install wikigraph` (crates.io publish)
- [ ] Binary releases via GitHub Actions (linux musl x86_64/aarch64, macOS aarch64, windows msvc)
- [ ] Comprehensive `--help` text + integration guide for wiki skill

## File Structure

```
wikigraph/
├── Cargo.toml
├── CLAUDE.md
├── PLAN.md
├── README.md
├── src/
│   ├── main.rs        # CLI dispatch (clap) + exit code control
│   ├── config.rs      # wikigraph.toml + defaults + validation
│   ├── parse.rs       # Vault scanning, frontmatter, normalization
│   ├── graph.rs       # petgraph DiGraph + algorithms
│   ├── index.rs       # index.md sync
│   ├── normalize.rs   # Slug normalization + rename
│   ├── cluster.rs     # Louvain modularity optimization
│   ├── export.rs      # JSON graph export
│   ├── output.rs      # Text + JSON formatters + Report types
│   └── parse.rs
├── tests/
│   ├── fixtures/small/
│   └── cli_test.rs
├── scripts/
│   ├── install.sh / install.ps1
│   └── uninstall.sh / uninstall.ps1
└── .github/workflows/
    ├── ci.yml         # fmt + clippy + test (ubuntu, macos)
    └── release.yml    # tag-triggered multi-target binary + skill release
```

## Performance Budget (measured)

| Operation | 1000 pages, 8000+ wikilinks | Budget |
|-----------|------------------------------|--------|
| `build`   | ~10ms                        | < 500ms |
| `lint`    | ~10ms                        | < 1s |
| `cluster` | ~35ms                        | < 2s |
| `export`  | ~30ms                        | n/a |

All well under budget. Incremental caching is not justified at this scale.

## Non-Goals

- Content creation (→ wiki skill)
- Rule enforcement (→ nodex)
- Network access (→ scripts)
- LLM integration (→ wiki skill)
- Real-time file watching
- Obsidian plugin (CLI-only; Obsidian MCP bridges the gap)
- Python subprocess dependencies (all algorithms pure Rust)

## Verification

```bash
cargo test --locked                                       # full test suite
wikigraph --root ~/vault lint                             # combined report
wikigraph --root ~/vault --json lint | jq .data.findings  # CI gate
wikigraph --root ~/vault cluster --label                  # topic structure
wikigraph --root ~/vault --json export --with-clusters    # full graph for downstream
```
