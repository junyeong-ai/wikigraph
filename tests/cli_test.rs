use std::process::Command;

fn wikigraph() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wikigraph"))
}

fn small_fixture() -> &'static str {
    "tests/fixtures/small"
}

#[test]
fn build_shows_stats() {
    let output = wikigraph()
        .args(["--root", small_fixture(), "build"])
        .output()
        .expect("failed to run");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("pages:"));
    assert!(stdout.contains("wikilinks:"));
    assert!(stdout.contains("components:"));
}

#[test]
fn build_correct_counts() {
    let output = wikigraph()
        .args(["--root", small_fixture(), "build"])
        .output()
        .expect("failed to run");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("pages:      5"));
}

#[test]
fn build_json_output() {
    let output = wikigraph()
        .args(["--root", small_fixture(), "--json", "build"])
        .output()
        .expect("failed to run");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let json: serde_json::Value = serde_json::from_str(&stdout).expect("invalid JSON");
    assert_eq!(json["ok"], true);
    assert!(json["data"]["pages"].as_u64().unwrap() >= 5);
}

#[test]
fn hubs_returns_results() {
    let output = wikigraph()
        .args(["--root", small_fixture(), "hubs", "--top", "3"])
        .output()
        .expect("failed to run");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("links"));
}

#[test]
fn orphans_detected() {
    let output = wikigraph()
        .args(["--root", small_fixture(), "orphans"])
        .output()
        .expect("failed to run");

    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("orphan"));
}

#[test]
fn broken_links_detected() {
    let output = wikigraph()
        .args(["--root", small_fixture(), "broken"])
        .output()
        .expect("failed to run");

    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("nonexistent-page"));
    assert!(stdout.contains("broken link(s)"));
}

#[test]
fn broken_json_output() {
    let output = wikigraph()
        .args(["--root", small_fixture(), "--json", "broken"])
        .output()
        .expect("failed to run");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let json: serde_json::Value = serde_json::from_str(&stdout).expect("invalid JSON");
    assert_eq!(json["ok"], true);
    assert!(json["data"]["count"].as_u64().unwrap() >= 1);
    assert!(json["data"]["broken"].is_array());
}

#[test]
fn index_sync_detects_drift() {
    let output = wikigraph()
        .args(["--root", small_fixture(), "index-sync"])
        .output()
        .expect("failed to run");

    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("+index"));
}

#[test]
fn normalize_detects_nothing_in_fixture() {
    let output = wikigraph()
        .args(["--root", small_fixture(), "normalize"])
        .output()
        .expect("failed to run");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("all slugs normalized"));
}

#[test]
fn lint_combined_report() {
    let output = wikigraph()
        .args(["--root", small_fixture(), "lint"])
        .output()
        .expect("failed to run");

    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Lint Report"));
    assert!(stdout.contains("finding(s)"));
}

#[test]
fn lint_json_envelope() {
    let output = wikigraph()
        .args(["--root", small_fixture(), "--json", "lint"])
        .output()
        .expect("failed to run");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let json: serde_json::Value = serde_json::from_str(&stdout).expect("invalid JSON");
    assert_eq!(json["ok"], true);
    assert!(json["data"]["pages"].is_u64());
    assert!(json["data"]["orphans"].is_array());
    assert!(json["data"]["broken"].is_array());
    assert!(json["data"]["findings"].as_u64().unwrap() > 0);
}

#[test]
fn missing_directory_exits_2() {
    let output = wikigraph()
        .args(["--root", "/nonexistent/path", "build"])
        .output()
        .expect("failed to run");

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("error:"));
}

#[test]
fn exit_code_0_for_build() {
    let output = wikigraph()
        .args(["--root", small_fixture(), "build"])
        .output()
        .expect("failed to run");

    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn cluster_json_envelope() {
    let output = wikigraph()
        .args(["--root", small_fixture(), "--json", "cluster", "--label"])
        .output()
        .expect("failed to run");

    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let json: serde_json::Value = serde_json::from_str(&stdout).expect("invalid JSON");
    assert_eq!(json["ok"], true);
    let data = &json["data"];
    assert!(data["communities"].is_array());
    assert!(data["modularity"].is_number());
    assert!(data["iterations"].is_u64());
    assert!(
        data.get("total").is_none(),
        "removed `total` field reappeared"
    );
    let first = &data["communities"][0];
    assert!(first["id"].is_u64());
    assert!(first["size"].is_u64());
    assert!(first["members"].is_array());
    assert!(first["label"].is_string());
}

#[test]
fn export_json_envelope_with_clusters() {
    let output = wikigraph()
        .args([
            "--root",
            small_fixture(),
            "--json",
            "export",
            "--with-clusters",
        ])
        .output()
        .expect("failed to run");

    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let json: serde_json::Value = serde_json::from_str(&stdout).expect("invalid JSON");
    assert_eq!(json["ok"], true);
    let data = &json["data"];
    assert!(data["nodes"].is_array());
    assert!(data["edges"].is_array());
    assert!(data["nodes"][0]["community"].is_u64());
    assert!(data["nodes"][0]["id"].is_string());
    assert!(data["nodes"][0]["title"].is_string());
}

#[test]
fn index_sync_fix_mutates_and_idempotent() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let wiki = tmp.path().join("wiki");
    std::fs::create_dir_all(&wiki).unwrap();
    std::fs::write(wiki.join("index.md"), "# Index\n\n- [[alpha]]\n").unwrap();
    std::fs::write(wiki.join("alpha.md"), "# Alpha\n").unwrap();
    std::fs::write(wiki.join("beta.md"), "# Beta\n").unwrap();

    let no_fix = wikigraph()
        .args(["--root", tmp.path().to_str().unwrap(), "index-sync"])
        .output()
        .expect("failed to run");
    assert_eq!(no_fix.status.code(), Some(1));

    let fixed = wikigraph()
        .args([
            "--root",
            tmp.path().to_str().unwrap(),
            "index-sync",
            "--fix",
        ])
        .output()
        .expect("failed to run");
    assert_eq!(fixed.status.code(), Some(0));

    let content = std::fs::read_to_string(wiki.join("index.md")).unwrap();
    assert!(content.contains("[[beta]]"));

    let again = wikigraph()
        .args(["--root", tmp.path().to_str().unwrap(), "index-sync"])
        .output()
        .expect("failed to run");
    assert_eq!(again.status.code(), Some(0));
}

#[test]
fn normalize_fix_renames_and_rewrites_wikilinks() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let wiki = tmp.path().join("wiki");
    std::fs::create_dir_all(&wiki).unwrap();
    std::fs::write(wiki.join("Bad_Name.md"), "# Bad Name\n").unwrap();
    std::fs::write(wiki.join("other.md"), "# Other\n\nSee [[Bad_Name]].\n").unwrap();

    let dry_run = wikigraph()
        .args(["--root", tmp.path().to_str().unwrap(), "normalize"])
        .output()
        .expect("failed to run");
    assert_eq!(dry_run.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&dry_run.stdout);
    assert!(stdout.contains("would rename"));

    let applied = wikigraph()
        .args(["--root", tmp.path().to_str().unwrap(), "normalize", "--fix"])
        .output()
        .expect("failed to run");
    assert_eq!(applied.status.code(), Some(0));

    assert!(!wiki.join("Bad_Name.md").exists());
    assert!(wiki.join("bad-name.md").exists());
    let content = std::fs::read_to_string(wiki.join("other.md")).unwrap();
    assert!(content.contains("[[bad-name]]"));
}

#[test]
fn invalid_config_exits_2() {
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(tmp.path().join("wiki")).unwrap();
    std::fs::write(
        tmp.path().join("wikigraph.toml"),
        "[graph]\nunknown_typo_field = 1\n",
    )
    .unwrap();
    let output = wikigraph()
        .args(["--root", tmp.path().to_str().unwrap(), "build"])
        .output()
        .expect("failed to run");

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("error:"));
}
