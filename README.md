# wikigraph

Wikilink graph analysis for Obsidian vaults. Finds broken links, orphan pages, hub concepts, and `index.md` drift. Ships with a Claude Code skill for agent-driven workflows.

## Install

**One-line installer (recommended)** — binary + Claude Code skill:

```bash
# macOS / Linux
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/wikigraph/main/scripts/install.sh | bash

# Windows
irm https://raw.githubusercontent.com/junyeong-ai/wikigraph/main/scripts/install.ps1 | iex
```

**From source:**

```bash
cargo install --path .
```

**From a cloned repo with custom options:**

```bash
./scripts/install.sh --skill project --install-dir ~/bin
./scripts/install.sh --from-source --yes
```

Uninstall with `./scripts/uninstall.sh` (or `.ps1` on Windows).

## Usage

```bash
# Basic analysis
wikigraph --root ~/vault build
wikigraph --root ~/vault lint

# Individual checks
wikigraph --root ~/vault hubs --top 5
wikigraph --root ~/vault orphans
wikigraph --root ~/vault broken
wikigraph --root ~/vault index-sync

# Topic communities (Louvain modularity optimization)
wikigraph --root ~/vault cluster --label

# Full graph export (consume in scripts / wiki skill)
wikigraph --root ~/vault --json export --with-clusters

# JSON output (pipe to jq, scripts, etc.)
wikigraph --root ~/vault --json lint

# Auto-fix
wikigraph --root ~/vault index-sync --fix
wikigraph --root ~/vault normalize --fix
```

## Claude Code skill

The installer places a skill at `~/.claude/skills/wikigraph/` so Claude Code can invoke `/wikigraph` directly and trigger automatically on natural-language requests like "find broken wikilinks" or "wiki 정리 상태 확인".

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success, no findings |
| 1 | Findings detected (orphans, broken links, drift, unapplied renames) |
| 2 | Runtime error |

`build`, `hubs`, `cluster`, and `export` never exit 1 for findings; runtime errors still exit 2.

## Configuration

Create an optional `wikigraph.toml` in your vault root. All fields below show the defaults — the file is never required.

```toml
[scope]
dirs = ["wiki"]         # directories to scan
exclude = []            # glob patterns to skip (example: ["wiki/archive/**"])
follow_links = false

[graph]
min_hub_degree = 5      # minimum degree to appear as hub in lint
orphan_exclude = []     # IDs exempt from orphan + index-drift checks

[normalize]
case = "lower"          # lower | preserve
separator = "-"         # slug word separator
unicode = "nfkc"        # nfkc | nfc | none

[cluster]
resolution = 1.0        # higher = smaller communities
max_iterations = 100
min_community_size = 1

[output]
format = "text"         # text | json (overridden by --json)
color = "auto"          # auto | always | never
```

Unknown fields are rejected (catches typos like `seperator`).

## License

MIT
