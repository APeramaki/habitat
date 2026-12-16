use crate::command::{CommandRunner, checked, require};
use crate::config::Config;
use crate::distrobox::inventory;
use crate::engine::{self, Engine};
use crate::error::{Error, Result};
use crate::models::{Environment, EnvironmentStatus, validate_name};

pub fn start(runner: &impl CommandRunner, config: &Config, name: &str) -> Result<String> {
    let env = live(runner, config, name)?;
    if env.status == EnvironmentStatus::Running {
        return Ok(format!("{name} is already running"));
    }
    // Distrobox 1.8 has no start command. Use the same engine Distrobox would.
    let engine = current_engine(runner)?;
    checked(
        runner,
        engine.program(),
        &["start".to_string(), name.to_string()],
    )?;
    Ok(format!("started {name}"))
}

pub fn stop(runner: &impl CommandRunner, config: &Config, name: &str) -> Result<String> {
    let env = live(runner, config, name)?;
    if env.status == EnvironmentStatus::Stopped {
        return Ok(format!("{name} is already stopped"));
    }
    let args = stop_args(name);
    debug_assert!(!args.iter().any(|arg| arg == "--all" || arg == "-a"));
    checked(runner, "distrobox", &args)?;
    Ok(format!("stopped {name}"))
}

pub fn enter(runner: &impl CommandRunner, config: &Config, name: &str) -> Result<()> {
    live(runner, config, name)?;
    runner.exec("distrobox", &enter_args(name))
}

/// Start `name` and stop every other running box, each by its own name.
pub fn start_and_stop_others(
    runner: &impl CommandRunner,
    config: &Config,
    name: &str,
) -> Result<String> {
    validate_name(name)?;
    require(runner, "distrobox")?;
    let _engine = current_engine(runner)?;
    let items = inventory(runner, config)?;
    let selected = items
        .iter()
        .find(|env| env.name == name && env.status != EnvironmentStatus::Absent)
        .ok_or_else(|| Error::NotFound(name.to_string()))?;
    let others: Vec<String> = items
        .iter()
        .filter(|env| env.name != name && env.status == EnvironmentStatus::Running)
        .map(|env| env.name.clone())
        .collect();
    let selected_running = selected.status == EnvironmentStatus::Running;

    let mut stopped = Vec::new();
    let mut errors = Vec::new();
    for other in &others {
        match stop(runner, config, other) {
            Ok(_) => stopped.push(other.clone()),
            Err(err) => errors.push(err.to_string()),
        }
    }
    let started = if selected_running {
        None
    } else {
        match start(runner, config, name) {
            Ok(message) => Some(message),
            Err(err) => {
                errors.push(err.to_string());
                None
            }
        }
    };
    if !errors.is_empty() {
        return Err(Error::Command {
            program: "habitat".to_string(),
            status: 1,
            message: errors.join("; "),
        });
    }
    let mut parts = Vec::new();
    if let Some(message) = started {
        parts.push(message);
    }
    if !stopped.is_empty() {
        parts.push(format!("stopped {}", stopped.join(", ")));
    }
    if parts.is_empty() {
        return Ok(format!("{name} is already the only running box"));
    }
    Ok(parts.join("; "))
}

pub fn stop_args(name: &str) -> Vec<String> {
    vec!["stop".to_string(), "--yes".to_string(), name.to_string()]
}

pub fn enter_args(name: &str) -> Vec<String> {
    vec!["enter".to_string(), "--name".to_string(), name.to_string()]
}

fn current_engine(runner: &impl CommandRunner) -> Result<Engine> {
    engine::detect(runner, engine::configured_manager().as_deref())
}

fn live(runner: &impl CommandRunner, config: &Config, name: &str) -> Result<Environment> {
    validate_name(name)?;
    require(runner, "distrobox")?;
    let _engine = current_engine(runner)?;
    inventory(runner, config)?
        .into_iter()
        .find(|env| env.name == name && env.status != EnvironmentStatus::Absent)
        .ok_or_else(|| Error::NotFound(name.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::FakeRunner;
    use crate::config::parse_config;

    fn runner_with(json: &str) -> FakeRunner {
        let mut runner = FakeRunner::with_tools();
        runner
            .stdout
            .insert("podman ps".to_string(), json.to_string());
        runner
    }

    fn created(name: &str) -> String {
        format!(
            r#"[{{"Id":"abc","Names":["{name}"],"Status":"Created","State":"created","Image":"fedora:45","Labels":{{"manager":"distrobox"}}}}]"#
        )
    }

    #[test]
    fn start_uses_podman_only_for_a_known_box() {
        let config = parse_config("").unwrap();
        let runner = runner_with(&created("caltui"));
        assert_eq!(start(&runner, &config, "caltui").unwrap(), "started caltui");
        let calls = runner.calls.borrow().clone();
        assert!(calls.iter().any(|(program, args)| {
            program == "podman" && args == &["start".to_string(), "caltui".to_string()]
        }));
        assert!(start(&runner, &config, "missing").is_err());
        assert!(
            !runner
                .calls
                .borrow()
                .iter()
                .any(|(_, args)| args.iter().any(|arg| arg == "missing"))
        );
        assert!(start(&runner, &config, "bad name").is_err());
    }

    #[test]
    fn start_uses_docker_when_podman_is_absent() {
        let mut runner = runner_with(&created("caltui"));
        runner.bins.remove("podman");
        runner.bins.insert("docker".to_string());
        runner
            .stdout
            .insert("docker ps".to_string(), created("caltui"));
        let config = parse_config("").unwrap();
        assert_eq!(start(&runner, &config, "caltui").unwrap(), "started caltui");
        assert!(runner.calls.borrow().iter().any(|(program, args)| {
            program == "docker" && args == &["start".to_string(), "caltui".to_string()]
        }));
    }

    #[test]
    fn start_is_quiet_when_already_running() {
        let json = r#"[{"Id":"abc","Names":["habitat"],"Status":"Up","State":"running","Image":"fedora","Labels":{"manager":"distrobox"}}]"#;
        let runner = runner_with(json);
        let config = parse_config("").unwrap();
        assert_eq!(
            start(&runner, &config, "habitat").unwrap(),
            "habitat is already running"
        );
        assert!(
            !runner
                .calls
                .borrow()
                .iter()
                .any(|(_, args)| args.first().map(String::as_str) == Some("start"))
        );
    }

    #[test]
    fn stop_never_passes_all_and_skips_created_boxes() {
        let runner = runner_with(&created("all"));
        let config = parse_config("").unwrap();
        assert_eq!(
            stop(&runner, &config, "all").unwrap(),
            "all is already stopped"
        );
        assert!(runner.calls.borrow().iter().all(|(program, args)| {
            program != "distrobox" && !args.iter().any(|arg| arg == "stop" || arg == "--all")
        }));

        let json = r#"[{"Id":"abc","Names":["habitat"],"Status":"Up","State":"running","Image":"fedora","Labels":{"manager":"distrobox"}}]"#;
        let runner = runner_with(json);
        assert_eq!(
            stop(&runner, &config, "habitat").unwrap(),
            "stopped habitat"
        );
        let stop = runner
            .calls
            .borrow()
            .iter()
            .find(|(_, args)| args.first().map(String::as_str) == Some("stop"))
            .cloned()
            .unwrap();
        assert_eq!(stop.1, stop_args("habitat"));
        assert!(!stop.1.iter().any(|arg| arg == "--all" || arg == "-a"));
    }

    #[test]
    fn enter_execs_distrobox_with_the_name_not_the_label() {
        let runner = runner_with(&created("caltui"));
        let config = parse_config("").unwrap();
        enter(&runner, &config, "caltui").unwrap();
        assert_eq!(
            runner.execs.borrow()[0],
            ("distrobox".to_string(), enter_args("caltui"))
        );
        assert!(enter(&runner, &config, "nope").is_err());
    }

    #[test]
    fn solo_stops_each_other_box_by_name() {
        let json = r#"[
            {"Id":"aaa","Names":["caltui"],"Status":"Created","State":"created","Image":"fedora:45","Labels":{"manager":"distrobox"}},
            {"Id":"bbb","Names":["habitat"],"Status":"Up","State":"running","Image":"fedora:45","Labels":{"manager":"distrobox"}}
        ]"#;
        let runner = runner_with(json);
        let config = parse_config("").unwrap();
        let message = start_and_stop_others(&runner, &config, "caltui").unwrap();
        assert!(message.contains("started caltui"), "{message}");
        assert!(message.contains("stopped habitat"), "{message}");
        let calls = runner.calls.borrow().clone();
        assert!(
            calls
                .iter()
                .any(|(program, args)| { program == "distrobox" && args == &stop_args("habitat") })
        );
        assert!(calls.iter().any(|(program, args)| {
            program == "podman" && args == &["start".to_string(), "caltui".to_string()]
        }));
        assert!(!calls.iter().any(|(program, args)| {
            program == "distrobox"
                && args.first().map(String::as_str) == Some("stop")
                && args
                    .iter()
                    .any(|arg| arg == "--all" || arg == "-a" || arg == "caltui")
        }));
    }

    #[test]
    fn missing_distrobox_fails_before_a_command() {
        let mut runner = FakeRunner::with_tools();
        runner.bins.remove("distrobox");
        let config = parse_config("").unwrap();
        assert!(matches!(
            start(&runner, &config, "caltui"),
            Err(Error::DistroboxMissing)
        ));
        assert!(runner.calls.borrow().is_empty());
    }
}
