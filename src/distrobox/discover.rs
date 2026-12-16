use std::collections::BTreeMap;

use serde::Deserialize;

use crate::command::{CommandRunner, checked};
use crate::config::{Config, expand_home, nonempty};
use crate::error::{Error, Result};
use crate::models::{Environment, EnvironmentStatus, map_status, validate_name};

#[derive(Debug, Deserialize)]
struct PodmanContainer {
    #[serde(rename = "Id", default)]
    id: String,
    #[serde(rename = "Names", default)]
    names: Vec<String>,
    #[serde(rename = "Status", default)]
    status: String,
    #[serde(rename = "State", default)]
    state: String,
    #[serde(rename = "Image", default)]
    image: String,
    #[serde(rename = "Labels", default)]
    labels: BTreeMap<String, String>,
}

pub fn ps_args() -> Vec<String> {
    [
        "ps",
        "-a",
        "--filter",
        "label=manager=distrobox",
        "--format",
        "json",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

pub fn query(runner: &impl CommandRunner) -> Result<Vec<Environment>> {
    let out = checked(runner, "podman", &ps_args())?;
    parse_podman_ps(&out.stdout)
}

pub fn parse_podman_ps(text: &str) -> Result<Vec<Environment>> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let containers: Vec<PodmanContainer> =
        serde_json::from_str(text).map_err(|err| Error::Parse(err.to_string()))?;
    let mut found = Vec::new();
    for container in containers {
        if container.labels.get("manager").map(String::as_str) != Some("distrobox") {
            continue;
        }
        let Some(name) = container.names.into_iter().find(|name| !name.is_empty()) else {
            continue;
        };
        let raw_status = if container.status.trim().is_empty() {
            container.state.clone()
        } else {
            container.status.clone()
        };
        found.push(Environment {
            name,
            description: None,
            status: map_status(&container.state, &container.status),
            raw_status,
            image: nonempty(Some(&container.image)),
            home: None,
            configured: false,
            id: nonempty(Some(&container.id)),
        });
    }
    Ok(found)
}

pub fn merge(
    discovered: Vec<Environment>,
    config: &Config,
    home: Option<&str>,
) -> Result<Vec<Environment>> {
    let mut by_name = BTreeMap::new();
    for env in discovered {
        by_name.insert(env.name.clone(), env);
    }
    for (name, spec) in &config.boxes {
        validate_name(name)
            .map_err(|_| Error::ConfigInvalid(format!("invalid environment name `{name}`")))?;
        let description = nonempty(spec.description.as_deref());
        let configured_home = match nonempty(spec.home.as_deref()) {
            Some(path) => Some(expand_home(&path, home)?),
            None => None,
        };
        let configured_image = nonempty(spec.image.as_deref());
        if let Some(env) = by_name.get_mut(name) {
            env.configured = true;
            env.description = description;
            env.home = configured_home;
        } else {
            by_name.insert(
                name.clone(),
                Environment {
                    name: name.clone(),
                    description,
                    status: EnvironmentStatus::Absent,
                    raw_status: "not created".to_string(),
                    image: configured_image,
                    home: configured_home,
                    configured: true,
                    id: None,
                },
            );
        }
    }
    Ok(by_name.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::FakeRunner;
    use crate::config::parse_config;

    const PS: &str = r#"
[
  {
    "Id": "a482c3344f51d3b4c7acaa66866dc04a61ba6cb3fe205aa564875e9258df64bc",
    "Names": ["caltui"],
    "Status": "Created",
    "State": "created",
    "Image": "registry.fedoraproject.org/fedora:45",
    "Labels": {"manager": "distrobox"}
  },
  {
    "Id": "6021d53c527f1c99feea198262953c2921f314df6f737c7f3a3cb32b19c982ab",
    "Names": ["habitat"],
    "Status": "Up 2 minutes",
    "State": "running",
    "Image": "registry.fedoraproject.org/fedora:45",
    "Labels": {"manager": "distrobox", "org.opencontainers.image.title": "fedora"}
  },
  {
    "Id": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
    "Names": ["not-a-box"],
    "Status": "Up",
    "State": "running",
    "Image": "fedora:45",
    "Labels": {"manager": "podman"}
  }
]
"#;

    #[test]
    fn parses_created_and_running_and_skips_other_managers() {
        let found = parse_podman_ps(PS).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "caltui");
        assert_eq!(found[0].status, EnvironmentStatus::Stopped);
        assert_eq!(found[0].raw_status, "Created");
        assert_eq!(found[0].id.as_deref().unwrap().len(), 64);
        assert_eq!(found[1].status, EnvironmentStatus::Running);
        assert!(parse_podman_ps("[]").unwrap().is_empty());
        assert!(parse_podman_ps("").unwrap().is_empty());
        assert!(parse_podman_ps("not-json").is_err());
    }

    #[test]
    fn merges_config_without_dropping_unknown_boxes() {
        let config = parse_config(
            r#"
            [boxes.caltui]
            description = "Caltui"
            home = "~/boxes/caltui"
            [boxes.rust-dev]
            description = "Rust development"
            image = "fedora:latest"
            home = "~/Development/boxes/rust-dev"
            "#,
        )
        .unwrap();
        let merged = merge(parse_podman_ps(PS).unwrap(), &config, Some("/home/atte")).unwrap();
        assert_eq!(merged.len(), 3);
        let caltui = merged.iter().find(|env| env.name == "caltui").unwrap();
        assert!(caltui.configured);
        assert_eq!(caltui.home.as_deref(), Some("/home/atte/boxes/caltui"));
        assert_eq!(caltui.status, EnvironmentStatus::Stopped);
        let missing = merged.iter().find(|env| env.name == "rust-dev").unwrap();
        assert_eq!(missing.status, EnvironmentStatus::Absent);
        assert_eq!(missing.image.as_deref(), Some("fedora:latest"));
        assert!(
            merged
                .iter()
                .any(|env| env.name == "habitat" && !env.configured)
        );
    }

    #[test]
    fn query_uses_label_filter_and_not_distrobox_list() {
        let mut runner = FakeRunner::with_tools();
        runner
            .stdout
            .insert("podman ps".to_string(), "[]".to_string());
        query(&runner).unwrap();
        let calls = runner.calls.borrow().clone();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "podman");
        assert!(calls[0].1.windows(2).any(|pair| {
            pair.len() == 2 && pair[0] == "--filter" && pair[1] == "label=manager=distrobox"
        }));
        assert!(
            !calls
                .iter()
                .any(|(program, args)| program == "distrobox"
                    || args.iter().any(|arg| arg == "list"))
        );
    }
}
