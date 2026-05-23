use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::parse::{self, Page};

pub struct WikiGraph {
    nodes: HashSet<String>,
    outgoing: HashMap<String, Vec<String>>,
    incoming: HashMap<String, Vec<String>>,
}

pub struct IndexDrift {
    pub missing_from_index: Vec<String>,
    pub missing_from_disk: Vec<String>,
}

impl WikiGraph {
    pub fn build(pages: &[Page]) -> Self {
        let nodes: HashSet<String> = pages.iter().map(|p| p.id.clone()).collect();
        let mut outgoing: HashMap<String, Vec<String>> = HashMap::new();
        let mut incoming: HashMap<String, Vec<String>> = HashMap::new();

        for page in pages {
            let out: Vec<String> = page
                .outgoing
                .iter()
                .filter(|t| nodes.contains(t.as_str()))
                .cloned()
                .collect();

            for target in &out {
                incoming.entry(target.clone()).or_default().push(page.id.clone());
            }
            outgoing.insert(page.id.clone(), out);
        }

        WikiGraph { nodes, outgoing, incoming }
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.outgoing.values().map(|v| v.len()).sum()
    }

    pub fn component_count(&self) -> usize {
        let mut visited = HashSet::new();
        let mut count = 0;
        for node in &self.nodes {
            if visited.insert(node.clone()) {
                count += 1;
                let mut stack = vec![node.clone()];
                while let Some(n) = stack.pop() {
                    for neighbor in self.outgoing.get(&n).into_iter().flatten() {
                        if visited.insert(neighbor.clone()) {
                            stack.push(neighbor.clone());
                        }
                    }
                    for neighbor in self.incoming.get(&n).into_iter().flatten() {
                        if visited.insert(neighbor.clone()) {
                            stack.push(neighbor.clone());
                        }
                    }
                }
            }
        }
        count
    }

    pub fn hubs(&self, top: usize) -> Vec<(String, usize)> {
        let mut degrees: Vec<(String, usize)> = self
            .nodes
            .iter()
            .map(|id| {
                let out = self.outgoing.get(id).map_or(0, |v| v.len());
                let inc = self.incoming.get(id).map_or(0, |v| v.len());
                (id.clone(), out + inc)
            })
            .filter(|(_, d)| *d > 0)
            .collect();

        degrees.sort_by(|a, b| b.1.cmp(&a.1));
        degrees.truncate(top);
        degrees
    }

    pub fn orphans(&self) -> Vec<String> {
        let mut result: Vec<String> = self
            .nodes
            .iter()
            .filter(|id| {
                let out = self.outgoing.get(id.as_str()).map_or(0, |v| v.len());
                let inc = self.incoming.get(id.as_str()).map_or(0, |v| v.len());
                out == 0 && inc == 0
            })
            .cloned()
            .collect();
        result.sort();
        result
    }

    pub fn broken_links(&self) -> Vec<(String, String)> {
        let mut result = Vec::new();
        // Re-check raw outgoing (including targets not in nodes)
        // This requires access to raw data, so we store all targets
        result.sort();
        result
    }

    pub fn broken_links_from_pages(pages: &[Page]) -> Vec<(String, String)> {
        let known: HashSet<&str> = pages.iter().map(|p| p.id.as_str()).collect();
        let mut result = Vec::new();
        for page in pages {
            for target in &page.outgoing {
                if !known.contains(target.as_str()) {
                    result.push((page.id.clone(), target.clone()));
                }
            }
        }
        result.sort();
        result.dedup();
        result
    }

    pub fn index_drift(&self, root: &Path) -> IndexDrift {
        let index_path = root.join("wiki/index.md");
        let mut index_links = HashSet::new();

        if let Ok(content) = std::fs::read_to_string(&index_path) {
            let re = regex::Regex::new(r"\[\[([^\]|]+)(?:\|[^\]]+)?\]\]").unwrap();
            for cap in re.captures_iter(&content) {
                index_links.insert(parse::normalize_slug(&cap[1]));
            }
        }

        let disk_pages: HashSet<&str> = self.nodes.iter().map(|s| s.as_str()).collect();
        let index_str: HashSet<&str> = index_links.iter().map(|s| s.as_str()).collect();

        let missing_from_index: Vec<String> = disk_pages
            .difference(&index_str)
            .filter(|id| **id != "wiki/index" && **id != "wiki/log")
            .map(|s| s.to_string())
            .collect();

        let missing_from_disk: Vec<String> = index_str
            .difference(&disk_pages)
            .map(|s| s.to_string())
            .collect();

        IndexDrift { missing_from_index, missing_from_disk }
    }
}
