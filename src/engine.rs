use crate::command::CommandRunner;
use crate::error::{Error, Result};

/// Container engine Distrobox is using. Chosen when Habitat runs, not at compile time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Podman,
    PodmanLauncher,
    Docker,
    Lilipod,
}

impl Engine {
    pub fn program(self) -> &'static str {
        match self {
            Self::Podman => "podman",
            Self::PodmanLauncher => "podman-launcher",
            Self::Docker => "docker",
            Self::Lilipod => "lilipod",
        }
    }
}

const AUTODETECT: [&str; 4] = ["podman", "podman-launcher", "docker", "lilipod"];

pub fn configured_manager() -> Option<String> {
    std::env::var("DBX_CONTAINER_MANAGER")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty() && value != "autodetect")
}

pub fn detect(runner: &impl CommandRunner, configured: Option<&str>) -> Result<Engine> {
    if let Some(name) = configured.map(str::trim).filter(|name| !name.is_empty()) {
        let Some(engine) = from_name(name) else {
            return Err(Error::EngineUnavailable(name.to_string()));
        };
        if runner.exists(engine.program()) {
            return Ok(engine);
        }
        return Err(Error::EngineUnavailable(name.to_string()));
    }
    for name in AUTODETECT {
        if runner.exists(name) {
            return Ok(from_name(name).expect("autodetect names are known engines"));
        }
    }
    Err(Error::EngineMissing)
}

fn from_name(name: &str) -> Option<Engine> {
    match name {
        "podman" => Some(Engine::Podman),
        "podman-launcher" => Some(Engine::PodmanLauncher),
        "docker" => Some(Engine::Docker),
        "lilipod" => Some(Engine::Lilipod),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::FakeRunner;

    #[test]
    fn prefers_podman_and_falls_back_to_docker() {
        let mut both = FakeRunner::with_tools();
        both.bins.insert("docker".to_string());
        assert_eq!(detect(&both, None).unwrap(), Engine::Podman);

        let mut docker_only = FakeRunner::with_tools();
        docker_only.bins.remove("podman");
        docker_only.bins.insert("docker".to_string());
        assert_eq!(detect(&docker_only, None).unwrap(), Engine::Docker);

        let mut none = FakeRunner::with_tools();
        none.bins.remove("podman");
        assert!(matches!(detect(&none, None), Err(Error::EngineMissing)));
        assert!(matches!(
            detect(&none, Some("docker")),
            Err(Error::EngineUnavailable(_))
        ));
    }
}
