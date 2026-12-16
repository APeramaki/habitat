use std::collections::BTreeMap;

use serde_json::Value;

use crate::command::{CommandRunner, checked};
use crate::config::{Config, expand_home, nonempty};
use crate::engine::{self, Engine};
use crate::error::{Error, Result};
use crate::models::{Environment, EnvironmentStatus, map_status, validate_name};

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
    let engine = engine::detect(runner, engine::configured_manager().as_deref())?;
    query_with(runner, engine)
}

pub fn query_with(runner: &impl CommandRunner, engine: Engine) -> Result<Vec<Environment>> {
    let out = checked(runner, engine.program(), &ps_args())?;
    parse_containers(&out.stdout)
}

pub fn parse_containers(text: &str) -> Result<Vec<Environment>> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let values = if text.starts_with('[') {
        serde_json::from_str::<Vec<Value>>(text).map_err(|err| Error::Parse(err.to_string()))?
    } else {
        text.lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_str(line).map_err(|err| Error::Parse(err.to_string())))
            .collect::<Result<Vec<_>>>()?
    };
    let mut found = Vec::new();
    for value in values {
        let Some(env) = container_from_value(&value)? else {
            continue;
        };
        found.push(env);
    }
    Ok(found)
}

fn container_from_value(value: &Value) -> Result<Option<Environment>> {
    if !value.is_object() {
        return Err(Error::Parse("container entry is not an object".to_string()));
    }
    let labels = labels_of(value);
    if labels.get("manager").map(String::as_str) != Some("distrobox") {
        return Ok(None);
    }
    let Some(name) = names_of(value).into_iter().find(|name| !name.is_empty()) else {
        return Ok(None);
    };
    let state = field(value, &["State", "state"]);
    let status = field(value, &["Status", "status"]);
    let raw_status = if status.trim().is_empty() {
        state.clone()
    } else {
        status.clone()
    };
    Ok(Some(Environment {
        name,
        description: None,
        status: status_of(&state, &status),
        raw_status,
        image: nonempty(Some(&field(value, &["Image", "image"]))),
        home: None,
        configured: false,
        id: nonempty(Some(&field(value, &["Id", "ID", "id"]))),
    }))
}

fn status_of(state: &str, status: &str) -> EnvironmentStatus {
    if state.trim().is_empty() && status.trim().to_ascii_lowercase().starts_with("up") {
        return EnvironmentStatus::Running;
    }
    map_status(state, status)
}

fn field(value: &Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(Value::as_str))
        .unwrap_or("")
        .to_string()
}

fn names_of(value: &Value) -> Vec<String> {
    match value.get("Names").or_else(|| value.get("names")) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(clean_name)
            .filter(|name| !name.is_empty())
            .collect(),
        Some(Value::String(text)) => text
            .split(',')
            .map(clean_name)
            .filter(|name| !name.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

fn clean_name(name: &str) -> String {
    name.trim().trim_start_matches('/').to_string()
}

fn labels_of(value: &Value) -> BTreeMap<String, String> {
    match value.get("Labels").or_else(|| value.get("labels")) {
        Some(Value::Object(map)) => map
            .iter()
            .filter_map(|(key, item)| item.as_str().map(|text| (key.clone(), text.to_string())))
            .collect(),
        Some(Value::String(text)) => text
            .split(',')
            .filter_map(|part| {
                let (key, value) = part.split_once('=')?;
                let key = key.trim();
                if key.is_empty() {
                    None
                } else {
                    Some((key.to_string(), value.trim().to_string()))
                }
            })
            .collect(),
        _ => BTreeMap::new(),
    }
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
        let found = parse_containers(PS).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "caltui");
        assert_eq!(found[0].status, EnvironmentStatus::Stopped);
        assert_eq!(found[0].raw_status, "Created");
        assert_eq!(found[0].id.as_deref().unwrap().len(), 64);
        assert_eq!(found[1].status, EnvironmentStatus::Running);
        assert!(parse_containers("[]").unwrap().is_empty());
        assert!(parse_containers("").unwrap().is_empty());
        assert!(parse_containers("not-json").is_err());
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
        let merged = merge(parse_containers(PS).unwrap(), &config, Some("/home/atte")).unwrap();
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

    #[test]
    fn parses_docker_ndjson_and_queries_docker_when_podman_is_absent() {
        let docker = r#"
{"ID":"abc","Names":"/caltui","Status":"Created","State":"created","Image":"fedora:45","Labels":"manager=distrobox"}
{"ID":"def","Names":"habitat","Status":"Up 2 minutes","State":"running","Image":"fedora:45","Labels":"manager=distrobox,org.opencontainers.image.title=fedora"}
{"ID":"fff","Names":"other","Status":"Up","State":"running","Image":"fedora","Labels":"manager=docker"}
"#;
        let found = parse_containers(docker).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "caltui");
        assert_eq!(found[0].status, EnvironmentStatus::Stopped);
        assert_eq!(found[1].status, EnvironmentStatus::Running);

        let mut runner = FakeRunner::with_tools();
        runner.bins.remove("podman");
        runner.bins.insert("docker".to_string());
        runner
            .stdout
            .insert("docker ps".to_string(), docker.to_string());
        let found = query(&runner).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(runner.calls.borrow()[0].0, "docker");
    }
}
