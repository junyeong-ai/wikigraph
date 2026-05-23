# wikigraph — Implementation Plan

## Context

A personal Obsidian wiki following the Karpathy LLM Wiki pattern will grow to 1,000+ pages through daily AI briefing ingestion, team digest accumulation, and manual knowledge curation. The wiki skill (Claude Code) handles content creation; wikigraph handles structural analysis.

This plan covers the full implementation from current v0.1 scaffold to production-ready v1.0.

## Phase 1: Foundation (v0.1 → v0.2)

Goal: robust parsing, correct graph construction, all read-only commands working, config system, JSON output.

### 1.1 Config System (`src/config.rs`) — NEW

- [ ] Define `Config` struct with all fields from CLAUDE.md spec
- [ ] Load `wikigraph.toml` from `--root` directory (optional file)
- [ ] Merge: CLI flags override config file override defaults
- [ ] Validate: unknown fields → warning (not error, forward-compatible)
- [ ] Test: no config file → all defaults work

### 1.2 Parser Hardening (`src/parse.rs`) — IMPROVE

- [ ] Stream-parse files: read line-by-line, don't load full content for large files
- [ ] Extract frontmatter properly: YAML between `---` delimiters (handle edge cases: no frontmatter, malformed YAML)
- [ ] Extract `confidence` field from frontmatter (for semantic lint)
- [ ] Extract `sources` list from frontmatter (for sourceless concept detection)
- [ ] Handle encoding: UTF-8 with BOM, mixed line endings
- [ ] Respect `config.scope.exclude` glob patterns
- [ ] Scan multiple `config.scope.dirs` (not just `wiki/`)
- [ ] Performance: target < 200ms for 1000 files

### 1.3 Graph Model (`src/graph.rs`) — IMPROVE

- [ ] Use `HashMap<String, NodeId>` for O(1) lookup by slug
- [ ] Store both resolved edges (target exists) and unresolved edges (broken links)
- [ ] Implement `broken_links()` properly (currently stub)
- [ ] Component detection: union-find for O(n α(n)) performance
- [ ] Hub detection: pre-compute degree during build, sort once
- [ ] Orphan detection: respect `config.graph.orphan_exclude`

### 1.4 Index Sync (`src/index.rs`) — NEW MODULE

- [ ] Parse `index.md` wikilinks with section awareness (Documents / Concepts / Explorations)
- [ ] Diff against disk pages
- [ ] `--fix` mode: append missing pages to appropriate section in index.md
- [ ] Idempotent: running fix twice produces no changes
- [ ] Preserve existing index.md content outside of wiki sections

### 1.5 Output System (`src/output.rs`) — NEW MODULE

- [ ] Human-readable formatter (current behavior, with colors via `anstream`)
- [ ] JSON formatter: every command outputs `{"ok": true, "data": {...}}` with `--json`
- [ ] Respect `config.output.color` setting
- [ ] Consistent exit codes: 0 = success, 1 = findings exist, 2 = runtime error

### 1.6 Normalize Enhancement (`src/normalize.rs`) — IMPROVE

- [ ] `--fix` mode: rename files + update all wikilinks pointing to old name
- [ ] Respect `config.normalize.*` settings
- [ ] Dry-run by default (show what would change)
- [ ] Handle Korean, CJK, Cyrillic slugs correctly

## Phase 2: Scale (v0.3)

Goal: handle 1000+ pages efficiently, community clustering, incremental builds.

### 2.1 Community Clustering (`src/cluster.rs`) — NEW MODULE

- [ ] Add `petgraph` dependency
- [ ] Implement Louvain community detection (no external binary dependency)
- [ ] Optional Leiden via `graspologic` Python subprocess (if installed)
- [ ] Output: community ID per node, community size, cohesion score
- [ ] `wikigraph cluster --label` → use top-3 hub nodes as community label
- [ ] Config: `cluster.algorithm`, `cluster.resolution`, `cluster.max_community_fraction`
- [ ] Performance: < 2s for 1000 nodes

### 2.2 Incremental Build

- [ ] Compute SHA-256 per file during parse
- [ ] Cache graph + hashes in `_wikigraph_cache/graph.json`
- [ ] On re-run: only re-parse changed files (hash mismatch)
- [ ] `--full` flag to force full rebuild
- [ ] Cache invalidation: config file change → full rebuild

### 2.3 Export (`src/export.rs`) — NEW MODULE

- [ ] `wikigraph export --format json` → full node-link graph
- [ ] `wikigraph export --format graphml` → for Neo4j / Gephi import
- [ ] `wikigraph export --format mermaid` → Mermaid diagram (top 50 nodes only)
- [ ] Include community labels in export

## Phase 3: Intelligence (v0.4)

Goal: semantic-aware analysis that goes beyond pure graph structure.

### 3.1 Confidence Aggregation

- [ ] Read `confidence` frontmatter from all concept pages
- [ ] Report: % extracted / % inferred / % ambiguous
- [ ] `wikigraph confidence --ambiguous` → list all ambiguous concepts
- [ ] Integration: wiki skill uses this to prioritize human review

### 3.2 Staleness Detection

- [ ] Read `created` / `updated` frontmatter
- [ ] Flag pages older than `config.stale_days` (default: 90)
- [ ] Cross-reference with hub status: stale hubs are highest priority

### 3.3 Topic Drift Detection

- [ ] Compare community assignments between two runs
- [ ] Report: "concept X moved from community A to community B"
- [ ] Use case: detect when a concept is being pulled in multiple directions

## Phase 4: Production (v1.0)

Goal: CI-ready, installable, documented.

### 4.1 CI Integration

- [ ] `wikigraph lint --json --exit-code` → non-zero if findings above threshold
- [ ] GitHub Action wrapper (optional)
- [ ] Pre-commit hook example

### 4.2 Distribution

- [ ] `cargo install wikigraph` (crates.io publish)
- [ ] Homebrew formula
- [ ] Binary releases via GitHub Actions (linux/mac/windows)

### 4.3 Documentation

- [ ] README.md with examples
- [ ] `wikigraph --help` comprehensive help text
- [ ] Integration guide: "Using wikigraph with the Claude Code wiki skill"

## File Structure (target)

```
wikigraph/
├── Cargo.toml
├── CLAUDE.md              # AI-readable project identity
├── PLAN.md                # This file
├── README.md              # Human-readable documentation
├── src/
│   ├── main.rs            # CLI dispatch
│   ├── config.rs          # wikigraph.toml loading + defaults
│   ├── parse.rs           # Markdown scanning + wikilink extraction
│   ├── graph.rs           # Adjacency model + algorithms
│   ├── index.rs           # index.md sync
│   ├── normalize.rs       # Slug normalization
│   ├── cluster.rs         # Community detection (Phase 2)
│   ├── export.rs          # Graph export formats (Phase 2)
│   ├── cache.rs           # Incremental build cache (Phase 2)
│   └── output.rs          # Text + JSON formatters
└── tests/
    ├── fixtures/          # Sample wiki directories for testing
    │   ├── small/         # 5-page wiki
    │   ├── medium/        # 50-page wiki
    │   └── large/         # 500+ page wiki (generated)
    ├── parse_test.rs
    ├── graph_test.rs
    ├── config_test.rs
    ├── index_test.rs
    └── cli_test.rs        # Integration tests via compiled binary

## Non-Goals

- Content creation (→ wiki skill)
- Rule enforcement (→ nodex)
- Network access (→ scripts)
- LLM integration (→ wiki skill)
- Real-time file watching (defer to v1.0+ if proven needed)
- Obsidian plugin (stay CLI-only; Obsidian MCP bridges the gap)
```

## Verification

After each phase, verify with:

```bash
# Phase 1: basic correctness
wikigraph --root ~/Documents/Obsidian\ Vault lint
wikigraph --root ~/Documents/Obsidian\ Vault lint --json | jq .

# Phase 2: scale test
./tests/generate_large_wiki.sh 1000  # generate 1000-page fixture
time wikigraph --root tests/fixtures/large build
wikigraph --root tests/fixtures/large cluster

# Phase 3: semantic checks
wikigraph --root ~/Documents/Obsidian\ Vault confidence --ambiguous

# Phase 4: CI integration
wikigraph lint --json --exit-code || echo "findings detected"
```
