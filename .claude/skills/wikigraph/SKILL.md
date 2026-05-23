---
name: wikigraph
description: JSON-first CLI for wikilink graph analysis of Obsidian vaults. Find broken wikilinks, orphan pages, hub concepts, and `index.md` drift. Detect topic communities via Louvain modularity optimization. Export the full node-link graph as JSON for downstream tooling. Normalize slugs (NFKC + lowercase + hyphen) with safe file rename + body wikilink rewrite. Read-only by default; mutations require explicit `--fix`. Scales to 1000+ page wikis (<50ms for cluster).
when_to_use: broken link, orphan page, hub page, hub concept, index drift, index.md sync, vault structure, wiki structure, wiki lint, wiki status, vault status, denormalized slug, file rename, wikilink rewrite, vault graph, knowledge graph analysis, broken wikilink, missing page, isolated page, central concept, top concepts, topic clusters, community detection, modularity, graph export, broken 링크, 끊긴 링크, orphan 찾기, 고립된 페이지, 허브 페이지, 중심 개념, index 동기화, vault 정리, wiki 분석, wiki 정리, wiki 상태, 토픽 클러스터, 커뮤니티, 그래프 내보내기
argument-hint: "[--root path] [--json] <subcommand> [--fix | --top N | --label | --min-size N | --with-clusters]"
allowed-tools: Bash(wikigraph *)
---

# wikigraph — wikilink graph analysis CLI

Read-only by default. Filesystem mutations only happen when `--fix` is passed to `index-sync` or `normalize`. Every command supports `--json` for piping into `jq`, scripts, or other agents.

## Output contract

Default is human-readable text. With `--json` (global flag), every command emits:

```json
{"ok": true, "data": {...}}
```

The `data` shape depends on the subcommand (documented below). On runtime error, output goes to stderr and exit code is 2; the JSON envelope is not emitted on error paths.

**Exit codes** (stable):

| Code | Meaning |
|------|---------|
| 0 | Success, or no findings detected |
| 1 | Findings present (orphans, broken links, drift, denormalized slugs) |
| 2 | Runtime error (missing scan directory, invalid config, IO failure) |

`build`, `hubs`, `cluster`, and `export` never return 1 — they are pure analysis, no pass/fail semantics.

## Always pass `--root`

Every command accepts `--root <vault-path>` (default: current directory). Pass it explicitly when running outside the vault:

```bash
wikigraph --root ~/Documents/Obsidian/MyVault lint
```

`--root` must come **before** the subcommand. `--json` is also global and goes before the subcommand.

## Commands

### `build` — graph statistics

```bash
wikigraph --root <vault> build                # page/link/component counts
wikigraph --root <vault> --json build         # {"pages": N, "wikilinks": N, "components": N}
```

Never exits 1 for findings; runtime errors still exit 2. Use this to confirm the vault parses cleanly before running other analysis.

### `hubs` — highest-degree pages

```bash
wikigraph --root <vault> hubs                 # top 10 by default
wikigraph --root <vault> hubs --top 5         # top 5
wikigraph --root <vault> --json hubs --top 20
```

JSON `data.hubs[]`: `{id, title, degree, outgoing, incoming}`. Sorted by degree descending, then id ascending. Never exits 1 for findings; runtime errors still exit 2.

### `orphans` — zero-link pages

```bash
wikigraph --root <vault> orphans
wikigraph --root <vault> --json orphans       # {"orphans": [...], "count": N}
```

Returns pages with zero incoming AND zero outgoing wikilinks. Respects `graph.orphan_exclude` in `wikigraph.toml`. Exit 1 if any orphans found.

### `broken` — unresolved wikilinks

```bash
wikigraph --root <vault> broken
wikigraph --root <vault> --json broken        # {"broken": [{"source": ..., "target": ...}], "count": N}
```

Wikilinks whose target page does not exist on disk. Anchors (`#heading`, `^block`) are stripped before resolution — `[[concept-a#overview]]` resolves to `concept-a`. Exit 1 if any broken links found.

### `index-sync` — `index.md` ↔ disk drift

```bash
wikigraph --root <vault> index-sync           # report drift, no mutation
wikigraph --root <vault> index-sync --fix     # append missing pages to wiki/index.md
wikigraph --root <vault> --json index-sync
```

JSON `data`: `{missing_from_index: [...], missing_from_disk: [...], fixed: N?}`. `fixed` only present after `--fix`. Without `--fix`: exit 1 on any drift. With `--fix`: exit 0 after successful append, except exit 1 when `missing_from_disk` is non-empty (auto-fix cannot resolve those).

If `index.md` does not exist, drift is empty (nothing to compare). Only pages under `scope.dirs[0]` are checked against the index.

### `normalize` — slug normalization

```bash
wikigraph --root <vault> normalize            # dry-run; shows would-rename pairs
wikigraph --root <vault> normalize --fix      # rename files + rewrite wikilinks
wikigraph --root <vault> --json normalize
```

JSON `data`: `{renames: [{from, to}], applied: N?}`. Detects filenames that violate NFKC + lowercase + hyphen-separator convention. With `--fix`, renames each file sequentially and updates every wikilink pointing to it (anchors and display text preserved: `[[Bad_Name#section|Label]]` → `[[bad-name#section|Label]]`).

**Collision detection**: if two source files would normalize to the same target slug, the second is skipped with a warning (prevents overwrite). All rename targets are checked for prior existence before any rename executes — aborts cleanly if any target already exists.

Exit 1 when renames remain unapplied; exit 0 after successful `--fix`.

### `cluster` — Louvain modularity optimization

```bash
wikigraph --root <vault> cluster                    # communities only
wikigraph --root <vault> cluster --label            # include top-hub label per community
wikigraph --root <vault> cluster --min-size 3       # drop communities smaller than 3
wikigraph --root <vault> --json cluster --label
```

JSON `data`: `{communities: [{id, size, label?, members: [...]}], modularity, iterations}`. Uses Louvain modularity optimization on the undirected projection of the wikilink graph. Communities are sorted by size descending with deterministic ids. Label is the highest-degree page id in the community (only present when `--label` is passed). `min_community_size` filtered-out members are treated as singletons when computing modularity, so the reported value reflects the actually-returned partition. Never exits 1 for findings; runtime errors still exit 2.

### `export` — full node-link graph

```bash
wikigraph --root <vault> export                     # text summary only
wikigraph --root <vault> --json export              # full graph JSON
wikigraph --root <vault> --json export --with-clusters
```

JSON `data`: `{nodes: [{id, title, community?}], edges: [{source, target}]}`. Use this to consume the full graph in downstream tools — wiki skill, dependency analysis, custom dashboards. With `--with-clusters`, each node gets the community id it belongs to. Nodes sorted by id, edges sorted by (source, target). Never exits 1 for findings; runtime errors still exit 2.

### `lint` — all checks in one pass

```bash
wikigraph --root <vault> lint
wikigraph --root <vault> --json lint
```

JSON `data`: `{pages, wikilinks, components, hubs, orphans, broken, index, findings}`. The `findings` count aggregates all problem categories. Exit 1 when `findings > 0`. Use this as the canonical pre-commit / CI check.

## Config: `wikigraph.toml` (optional)

Place at vault root. Every field defaults; the file is never required. Unknown fields are rejected (`deny_unknown_fields` — catches typos like `seperator`).

All fields shown are defaults. Example illustrative values are commented inline.

```toml
[scope]
dirs = ["wiki"]                  # directories to scan
exclude = []                     # glob patterns (e.g. ["wiki/archive/**"])
follow_links = false

[graph]
min_hub_degree = 5               # minimum degree for lint hubs section
orphan_exclude = []              # IDs exempt from orphan + index-drift checks (e.g. ["wiki/index"])

[normalize]
case = "lower"                   # lower | preserve
separator = "-"                  # slug word separator (must be non-empty)
unicode = "nfkc"                 # nfkc | nfc | none

[cluster]
resolution = 1.0                 # higher = smaller communities
max_iterations = 100             # Louvain safety cap
min_community_size = 1           # default keeps singletons

[output]
format = "text"                  # text | json (overridden by --json)
color = "auto"                   # auto | always | never
```

## Workflows

**Pre-commit / CI gate** — single canonical check:

```bash
wikigraph --root <vault> --json lint | jq .data.findings
# exit 1 = action needed; pipe `data.broken[]` and `data.orphans[]` for triage
```

**Daily ingestion** — after adding new wiki pages, sync index and verify graph:

```bash
wikigraph --root <vault> build                          # confirm clean parse
wikigraph --root <vault> index-sync --fix               # add new pages to index.md
wikigraph --root <vault> lint                           # confirm no new broken links
```

**Slug normalization** — review before applying:

```bash
wikigraph --root <vault> normalize                      # dry-run, exits 1 if renames pending
wikigraph --root <vault> normalize --fix                # apply
wikigraph --root <vault> broken                         # verify wikilinks still resolve
```

**Vault triage** — identify high-priority pages:

```bash
wikigraph --root <vault> --json hubs --top 5 | jq '.data.hubs[] | .id'
wikigraph --root <vault> --json orphans     | jq '.data.orphans[]'
wikigraph --root <vault> --json broken      | jq '.data.broken[]'
```

**Cross-vault analysis** — same command against multiple vaults:

```bash
for vault in ~/vaults/*/; do
  echo "=== $vault ==="
  wikigraph --root "$vault" --json lint | jq '{findings: .data.findings, pages: .data.pages}'
done
```

**Topic discovery** — surface latent structure as the vault grows:

```bash
wikigraph --root <vault> --json cluster --label --min-size 5 | \
  jq '.data.communities[] | {label, size}'
```

**Downstream consumption** — feed the full graph into other tools:

```bash
wikigraph --root <vault> --json export --with-clusters > graph.json
# nodes/edges with community assignments, ready for visualization or analytics
```

## Wikilink resolution model

Resolution is **filename-based**, matching Obsidian. `[[concept-a]]` matches any `concept-a.md` regardless of subdirectory depth. Anchors and block refs (`#heading`, `^block`) are stripped before lookup.

Page IDs are directory-qualified (`wiki/concept-a`) and used for output. Wikilink targets are filename-only slugs (`concept-a`). When two files in different directories share a filename, the alphabetically-first page ID wins resolution and a warning is emitted to stderr.

## Error handling

| Cause | Behavior | Exit |
|-------|----------|------|
| Scan directory not found | stderr error, no JSON envelope | 2 |
| Invalid `wikigraph.toml` | stderr error with parse context | 2 |
| Missing `wikigraph.toml` | use all defaults silently | — |
| Missing `index.md` | empty drift (treats index as empty) | — |
| File read failure during scan | stderr warning, skip file, continue | — |
| Normalize collision | stderr warning, skip second file | — |
| Rename target exists | refuse before any rename | 2 |

Stderr warnings during parallel parse may interleave; stdout JSON is never corrupted.
