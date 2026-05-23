mod graph;
mod normalize;
mod parse;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "wikigraph", about = "Wikilink graph analysis for Obsidian vaults")]
struct Cli {
    #[arg(long, default_value = ".")]
    root: PathBuf,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Build the wikilink graph and show stats
    Build,
    /// Find hub pages (highest wikilink degree)
    Hubs {
        #[arg(short, long, default_value = "10")]
        top: usize,
    },
    /// Find orphan pages (zero incoming + zero outgoing wikilinks)
    Orphans,
    /// Find broken wikilinks (targets that don't exist)
    Broken,
    /// Sync index.md with actual wiki pages on disk
    IndexSync {
        #[arg(long)]
        fix: bool,
    },
    /// Normalize slugs (NFKC, lowercase, spaces→hyphens)
    Normalize {
        #[arg(long)]
        dry_run: bool,
    },
    /// Full lint: orphans + broken + hubs + index drift
    Lint,
}

fn main() {
    let cli = Cli::parse();
    let root = &cli.root;

    let pages = match parse::scan_vault(root) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
    };

    let g = graph::WikiGraph::build(&pages);

    match cli.command {
        Commands::Build => {
            println!("pages: {}", g.node_count());
            println!("wikilinks: {}", g.edge_count());
            println!("components: {}", g.component_count());
        }
        Commands::Hubs { top } => {
            let hubs = g.hubs(top);
            for (id, degree) in &hubs {
                println!("{degree:4} links  {id}");
            }
            if hubs.is_empty() {
                println!("(no hubs found)");
            }
        }
        Commands::Orphans => {
            let orphans = g.orphans();
            for id in &orphans {
                println!("  {id}");
            }
            println!("{} orphan(s)", orphans.len());
        }
        Commands::Broken => {
            let broken = g.broken_links();
            for (source, target) in &broken {
                println!("  {source} → {target} (not found)");
            }
            println!("{} broken link(s)", broken.len());
        }
        Commands::IndexSync { fix } => {
            let drift = g.index_drift(root);
            if drift.missing_from_index.is_empty() && drift.missing_from_disk.is_empty() {
                println!("index.md is in sync");
            } else {
                for p in &drift.missing_from_index {
                    println!("  +index  {p}");
                }
                for p in &drift.missing_from_disk {
                    println!("  -disk   {p}");
                }
                if fix {
                    println!("(auto-fix not yet implemented)");
                }
            }
        }
        Commands::Normalize { dry_run } => {
            let fixes = normalize::find_denormalized(&pages);
            for (old, new) in &fixes {
                if dry_run {
                    println!("  would rename: {old} → {new}");
                } else {
                    println!("  renamed: {old} → {new}");
                }
            }
            if fixes.is_empty() {
                println!("all slugs normalized");
            }
        }
        Commands::Lint => {
            let orphans = g.orphans();
            let broken = g.broken_links();
            let hubs = g.hubs(5);
            let drift = g.index_drift(root);

            println!("=== Lint Report ===");
            println!("pages: {}, links: {}", g.node_count(), g.edge_count());

            if !hubs.is_empty() {
                println!("\n📌 Hub concepts:");
                for (id, deg) in &hubs {
                    println!("  {deg:4} links  {id}");
                }
            }
            if !orphans.is_empty() {
                println!("\n⚠️  Orphans ({}):", orphans.len());
                for id in &orphans {
                    println!("  {id}");
                }
            }
            if !broken.is_empty() {
                println!("\n❌ Broken links ({}):", broken.len());
                for (src, tgt) in &broken {
                    println!("  {src} → {tgt}");
                }
            }
            if !drift.missing_from_index.is_empty() || !drift.missing_from_disk.is_empty() {
                println!("\n📋 Index drift:");
                for p in &drift.missing_from_index {
                    println!("  +index  {p}");
                }
                for p in &drift.missing_from_disk {
                    println!("  -disk   {p}");
                }
            }
            let total = orphans.len() + broken.len() + drift.missing_from_index.len() + drift.missing_from_disk.len();
            if total == 0 {
                println!("\n✅ No issues found");
            }
        }
    }
}
