---
paths:
  - "src/**/*.rs"
  - "tests/**/*.rs"
---

# Rust conventions

Edition 2024, `rust-version = "1.85"`. Keep `cargo fmt`, `cargo clippy -D warnings`, and `cargo test --locked` green.

## Determinism (load-bearing)

Output must be reproducible: identical input always yields identical bytes.
- Sort every collection before it leaves a function for output.
- When iteration order affects results (community ids, edge walks), use `BTreeMap`/`BTreeSet`, never `HashMap`/`HashSet`.
- `HashMap`/`HashSet` are fine only for membership/lookup where iteration order is never observed.
- Parallel parse (`rayon`) collects then re-sorts by page id — never rely on completion order.

## Errors

- `anyhow::Result` for the application path; add `.with_context(...)` at IO boundaries.
- `thiserror` for typed errors when a caller needs to match variants.
- `unwrap`/`expect` only on invariants that cannot fail given prior code (document via the expect message). Never on parsed user data or filesystem contents.
- Boundary failures (missing scan dir, invalid config) bubble to `main` which maps them to exit code 2.

## Graph boundary

`petgraph::NodeIndex` stays inside `graph.rs`. Public `WikiGraph` methods speak dense `usize` indices (`node_id`, `node_degree`, `edge_pairs`) and string ids (`node_index`, `resolve_filename`) so the storage backend can change without touching `cluster.rs`/`export.rs`.

## Concurrency

`rayon` for data parallelism (file parsing). No async runtime — this is a synchronous CLI.

## Naming

- Module-level verbs: `detect_communities`, `label_communities`, `parse_vault`, `slug_from_path`.
- `WikiGraph` accessors: `node_id(index)`, `node_title(index)`, `node_degree(index)` (singular, index-keyed); `node_ids()` (plural, iterator).
- Report structs mirror command names: `BuildReport`, `ClusterReport`, … in `output.rs`.

## Tests

Each module carries its own `#[cfg(test)] mod tests`. CLI behavior (exit codes, JSON envelope, `--fix` mutation) lives in `tests/cli_test.rs` driving the compiled binary. Use `tempfile::TempDir` for any test that writes to disk.
