use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub scope: ScopeConfig,
    pub graph: GraphConfig,
    pub normalize: NormalizeConfig,
    pub cluster: ClusterConfig,
    pub output: OutputConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScopeConfig {
    pub dirs: Vec<PathBuf>,
    pub exclude: Vec<String>,
    pub follow_links: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GraphConfig {
    pub min_hub_degree: usize,
    pub orphan_exclude: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NormalizeConfig {
    pub case: CaseRule,
    pub separator: String,
    pub unicode: UnicodeRule,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClusterConfig {
    pub resolution: f64,
    pub max_iterations: usize,
    pub min_community_size: usize,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OutputConfig {
    pub format: OutputFormat,
    pub color: ColorChoice,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaseRule {
    #[default]
    Lower,
    Preserve,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UnicodeRule {
    #[default]
    Nfkc,
    Nfc,
    None,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    #[default]
    Text,
    Json,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorChoice {
    #[default]
    Auto,
    Always,
    Never,
}

impl Default for ScopeConfig {
    fn default() -> Self {
        Self {
            dirs: vec![PathBuf::from("wiki")],
            exclude: Vec::new(),
            follow_links: false,
        }
    }
}

impl Default for GraphConfig {
    fn default() -> Self {
        Self {
            min_hub_degree: 5,
            orphan_exclude: Vec::new(),
        }
    }
}

impl Default for NormalizeConfig {
    fn default() -> Self {
        Self {
            case: CaseRule::default(),
            separator: "-".to_owned(),
            unicode: UnicodeRule::default(),
        }
    }
}

impl Default for ClusterConfig {
    fn default() -> Self {
        Self {
            resolution: 1.0,
            max_iterations: 100,
            min_community_size: 1,
        }
    }
}

impl Config {
    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join("wikigraph.toml");
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let config: Self = toml::from_str(&content)
            .with_context(|| format!("invalid config in {}", path.display()))?;
        config.validate()?;
        Ok(config)
    }

    pub(crate) fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            !self.normalize.separator.is_empty(),
            "normalize.separator must not be empty"
        );
        anyhow::ensure!(!self.scope.dirs.is_empty(), "scope.dirs must not be empty");
        anyhow::ensure!(
            self.cluster.resolution > 0.0,
            "cluster.resolution must be positive"
        );
        anyhow::ensure!(
            self.cluster.max_iterations > 0,
            "cluster.max_iterations must be positive"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        let config = Config::default();
        assert_eq!(config.scope.dirs, vec![PathBuf::from("wiki")]);
        assert!(config.scope.exclude.is_empty());
        assert!(!config.scope.follow_links);
        assert_eq!(config.graph.min_hub_degree, 5);
        assert_eq!(config.normalize.case, CaseRule::Lower);
        assert_eq!(config.normalize.separator, "-");
        assert_eq!(config.normalize.unicode, UnicodeRule::Nfkc);
        assert_eq!(config.output.format, OutputFormat::Text);
        assert_eq!(config.output.color, ColorChoice::Auto);
    }

    #[test]
    fn missing_config_file_uses_defaults() {
        let config = Config::load(Path::new("/nonexistent/path")).unwrap();
        assert_eq!(config.scope.dirs, vec![PathBuf::from("wiki")]);
    }

    #[test]
    fn partial_config_fills_defaults() {
        let toml_str = r"
[graph]
min_hub_degree = 10
";
        let config: Config = toml::from_str(toml_str).unwrap();
        assert_eq!(config.graph.min_hub_degree, 10);
        assert_eq!(config.scope.dirs, vec![PathBuf::from("wiki")]);
        assert_eq!(config.normalize.case, CaseRule::Lower);
    }

    #[test]
    fn full_config_parses() {
        let toml_str = r#"
[scope]
dirs = ["wiki", "docs"]
exclude = ["wiki/log.md"]
follow_links = true

[graph]
min_hub_degree = 3
orphan_exclude = ["wiki/index"]

[normalize]
case = "preserve"
separator = "_"
unicode = "nfc"

[output]
format = "json"
color = "never"
"#;
        let config: Config = toml::from_str(toml_str).unwrap();
        assert_eq!(config.scope.dirs.len(), 2);
        assert!(config.scope.follow_links);
        assert_eq!(config.graph.min_hub_degree, 3);
        assert_eq!(config.normalize.case, CaseRule::Preserve);
        assert_eq!(config.normalize.separator, "_");
        assert_eq!(config.normalize.unicode, UnicodeRule::Nfc);
        assert_eq!(config.output.format, OutputFormat::Json);
        assert_eq!(config.output.color, ColorChoice::Never);
    }

    #[test]
    fn empty_separator_rejected() {
        let toml_str = r#"
[normalize]
separator = ""
"#;
        let config: Config = toml::from_str(toml_str).unwrap();
        assert!(config.validate().is_err());
    }

    #[test]
    fn unknown_field_errors() {
        let toml_str = r"
[graph]
typo_field = true
";
        let result: Result<Config, _> = toml::from_str(toml_str);
        assert!(result.is_err());
    }
}
