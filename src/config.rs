use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::models::validate_name;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    /// Parsed for a later selector backend. The launcher is always the TUI.
    #[allow(dead_code)]
    #[serde(default)]
    pub default_selector: Option<String>,
    /// Parsed for a later remove command. Not used in this slice.
    #[allow(dead_code)]
    #[serde(default = "default_true")]
    pub confirm_before_remove: bool,
    /// Parsed so existing configs load. Start does not enter.
    #[allow(dead_code)]
    #[serde(default = "default_true")]
    pub auto_enter_after_start: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_selector: None,
            confirm_before_remove: true,
            auto_enter_after_start: true,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct BoxConfig {
    pub description: Option<String>,
    pub image: Option<String>,
    pub home: Option<String>,
    /// Parsed for a later selector policy. The launcher asks for an action.
    #[allow(dead_code)]
    #[serde(default)]
    pub start_on_select: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Config {
    /// Kept so existing files load. This slice does not branch on it.
    #[allow(dead_code)]
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub boxes: BTreeMap<String, BoxConfig>,
}

pub fn config_path() -> PathBuf {
    let xdg = std::env::var("XDG_CONFIG_HOME").ok();
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    config_path_from(xdg.as_deref(), &home)
}

pub fn config_path_from(xdg: Option<&str>, home: &str) -> PathBuf {
    if let Some(xdg) = xdg
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("habitat/config.toml");
    }
    PathBuf::from(home).join(".config/habitat/config.toml")
}

pub fn load() -> Result<Config> {
    let path = config_path();
    match fs::read_to_string(&path) {
        Ok(text) => parse_config_at(&text, &path.display().to_string()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(source) => Err(Error::ConfigRead { path, source }),
    }
}

#[cfg(test)]
pub(crate) fn parse_config(text: &str) -> Result<Config> {
    parse_config_at(text, "<input>")
}

pub fn parse_config_at(text: &str, path: &str) -> Result<Config> {
    if text.trim().is_empty() {
        return Ok(Config::default());
    }
    let config: Config = toml::from_str(text).map_err(|source| Error::ConfigParse {
        path: path.to_string(),
        source,
    })?;
    for name in config.boxes.keys() {
        validate_name(name).map_err(|_| {
            Error::ConfigInvalid(format!("invalid environment name `{name}` in {path}"))
        })?;
    }
    Ok(config)
}

pub fn expand_home(path: &str, home: Option<&str>) -> Result<String> {
    if path == "~" || path.starts_with("~/") {
        let home = home
            .ok_or_else(|| Error::ConfigInvalid("cannot expand ~: HOME is not set".to_string()))?;
        if path == "~" {
            Ok(home.to_string())
        } else {
            Ok(format!("{home}{}", &path[1..]))
        }
    } else {
        Ok(path.to_string())
    }
}

pub fn nonempty(value: Option<&str>) -> Option<String> {
    value.and_then(|text| {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

pub fn home_dir() -> Option<String> {
    std::env::var("HOME").ok().filter(|home| !home.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
[settings]
default_selector = "tui"
confirm_before_remove = true
auto_enter_after_start = false

[boxes.rust-dev]
description = "Rust development environment"
image = "fedora:latest"
home = "~/Development/boxes/rust-dev"
start_on_select = true

[boxes.infra-dev]
description = "Infrastructure development"
image = "fedora:latest"
home = "~/Development/boxes/infra-dev"
"#;

    #[test]
    fn parses_sample_and_defaults() {
        let config = parse_config(SAMPLE).unwrap();
        assert_eq!(config.settings.default_selector.as_deref(), Some("tui"));
        assert!(!config.settings.auto_enter_after_start);
        assert!(config.settings.confirm_before_remove);
        assert_eq!(config.boxes.len(), 2);
        assert_eq!(
            config.boxes["rust-dev"].description.as_deref(),
            Some("Rust development environment")
        );

        let defaults = parse_config("[settings]\ndefault_selector = \"tui\"\n").unwrap();
        assert!(defaults.settings.confirm_before_remove);
        assert!(defaults.settings.auto_enter_after_start);
        assert!(parse_config("").unwrap().boxes.is_empty());
    }

    #[test]
    fn rejects_bad_names_and_unknown_fields() {
        let err = parse_config("[boxes.\"-bad\"]\ndescription = \"x\"\n").unwrap_err();
        assert!(
            err.to_string().contains("invalid environment name"),
            "{err}"
        );
        let err = parse_config("[boxes.ok]\ndescripton = \"x\"\n").unwrap_err();
        assert!(err.to_string().contains("invalid config"));
    }

    #[test]
    fn expands_tilde_and_picks_config_path() {
        assert_eq!(
            expand_home("~/Development/boxes/rust-dev", Some("/home/atte")).unwrap(),
            "/home/atte/Development/boxes/rust-dev"
        );
        assert_eq!(expand_home("~", Some("/home/atte")).unwrap(), "/home/atte");
        assert_eq!(expand_home("/abs", Some("/home/atte")).unwrap(), "/abs");
        assert_eq!(
            expand_home("~atte/x", Some("/home/atte")).unwrap(),
            "~atte/x"
        );
        assert!(expand_home("~/x", None).is_err());
        assert_eq!(
            config_path_from(Some("/tmp/xdg"), "/home/atte"),
            PathBuf::from("/tmp/xdg/habitat/config.toml")
        );
        assert_eq!(
            config_path_from(Some(""), "/home/atte"),
            PathBuf::from("/home/atte/.config/habitat/config.toml")
        );
    }
}
