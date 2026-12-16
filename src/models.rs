#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvironmentStatus {
    Running,
    Stopped,
    Unknown,
    Absent,
}

impl EnvironmentStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Stopped => "stopped",
            Self::Unknown => "unknown",
            Self::Absent => "absent",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Self::Running => "*",
            Self::Stopped => "-",
            Self::Unknown => "?",
            Self::Absent => ".",
        }
    }
}

/// Map a Podman `State` (or a status string when state is missing).
pub fn map_status(state: &str, status: &str) -> EnvironmentStatus {
    let primary = if state.trim().is_empty() {
        status
    } else {
        state
    };
    match primary.trim().to_ascii_lowercase().as_str() {
        "running" => EnvironmentStatus::Running,
        "created" | "exited" | "stopped" | "configured" | "dead" => EnvironmentStatus::Stopped,
        _ => EnvironmentStatus::Unknown,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    pub name: String,
    pub description: Option<String>,
    pub status: EnvironmentStatus,
    pub raw_status: String,
    pub image: Option<String>,
    pub home: Option<String>,
    pub configured: bool,
    pub id: Option<String>,
}

pub fn is_valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() || name.len() > 64 {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

pub fn validate_name(name: &str) -> crate::error::Result<()> {
    if is_valid_name(name) {
        Ok(())
    } else {
        Err(crate::error::Error::InvalidName(name.to_string()))
    }
}

/// Description when set, otherwise the image name without the registry.
pub fn secondary_label(env: &Environment) -> String {
    if let Some(description) = env
        .description
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        return description.to_string();
    }
    short_image(env.image.as_deref().unwrap_or(""))
}

pub fn short_image(image: &str) -> String {
    let image = image.trim();
    if image.is_empty() {
        return String::new();
    }
    image.rsplit('/').next().unwrap_or(image).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_created_to_stopped() {
        assert_eq!(map_status("created", "Created"), EnvironmentStatus::Stopped);
        assert_eq!(
            map_status("running", "Up 2 minutes"),
            EnvironmentStatus::Running
        );
        assert_eq!(
            map_status("exited", "Exited (0) 1 hour ago"),
            EnvironmentStatus::Stopped
        );
        assert_eq!(map_status("", "Created"), EnvironmentStatus::Stopped);
        assert_eq!(map_status("", "Up 2 minutes"), EnvironmentStatus::Unknown);
        assert_eq!(map_status("paused", "Paused"), EnvironmentStatus::Unknown);
    }

    #[test]
    fn rejects_unsafe_names() {
        assert!(is_valid_name("rust-dev"));
        assert!(is_valid_name("a"));
        assert!(is_valid_name("box_1.2"));
        assert!(!is_valid_name(""));
        assert!(!is_valid_name("-bad"));
        assert!(!is_valid_name("has space"));
        assert!(!is_valid_name("semi;colon"));
        assert!(!is_valid_name("../x"));
        assert!(!is_valid_name(&"a".repeat(65)));
    }

    #[test]
    fn short_image_drops_the_registry() {
        assert_eq!(
            short_image("registry.fedoraproject.org/fedora:45"),
            "fedora:45"
        );
        assert_eq!(short_image("fedora:latest"), "fedora:latest");
        assert_eq!(short_image(""), "");
        let env = Environment {
            name: "caltui".to_string(),
            description: None,
            status: EnvironmentStatus::Stopped,
            raw_status: "Created".to_string(),
            image: Some("registry.fedoraproject.org/fedora:45".to_string()),
            home: None,
            configured: false,
            id: None,
        };
        assert_eq!(secondary_label(&env), "fedora:45");
    }
}
