use crate::models::Environment;

pub fn format_list(envs: &[Environment]) -> String {
    if envs.is_empty() {
        return "no environments\n".to_string();
    }
    let mut lines = vec![row("name", "status", "configured", "description")];
    for env in envs {
        lines.push(row(
            &env.name,
            env.status.label(),
            if env.configured { "yes" } else { "no" },
            env.description.as_deref().unwrap_or("-"),
        ));
    }
    format!("{}\n", lines.join("\n"))
}

pub fn format_status(envs: &[Environment]) -> String {
    if envs.is_empty() {
        return "no environments\n".to_string();
    }
    let blocks: Vec<String> = envs.iter().map(format_one).collect();
    format!("{}\n", blocks.join("\n"))
}

fn format_one(env: &Environment) -> String {
    format!(
        "name:        {}\nstatus:      {}\npodman:      {}\nimage:       {}\nhome:        {}\nconfigured:  {}\ndescription: {}\nid:          {}",
        env.name,
        env.status.label(),
        dash(&env.raw_status),
        dash(env.image.as_deref().unwrap_or("")),
        dash(env.home.as_deref().unwrap_or("")),
        if env.configured { "yes" } else { "no" },
        dash(env.description.as_deref().unwrap_or("")),
        dash(env.id.as_deref().map(short_id).unwrap_or("")),
    )
}

fn row(name: &str, status: &str, configured: &str, description: &str) -> String {
    format!(
        "{:<20} {:<9} {:<11} {}",
        cut(name, 20),
        cut(status, 9),
        cut(configured, 11),
        description
    )
}

fn cut(text: &str, width: usize) -> String {
    text.chars().take(width).collect()
}

fn dash(text: &str) -> &str {
    if text.is_empty() { "-" } else { text }
}

fn short_id(id: &str) -> &str {
    id.get(..12).unwrap_or(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::EnvironmentStatus;

    fn env(name: &str, status: EnvironmentStatus) -> Environment {
        Environment {
            name: name.to_string(),
            description: Some("Rust development".to_string()),
            status,
            raw_status: "Created".to_string(),
            image: Some("fedora:45".to_string()),
            home: None,
            configured: true,
            id: Some("a482c3344f51ffff".to_string()),
        }
    }

    #[test]
    fn list_is_a_stable_table() {
        let text = format_list(&[env("caltui", EnvironmentStatus::Stopped)]);
        assert_eq!(
            text,
            "\
name                 status    configured  description
caltui               stopped   yes         Rust development
"
        );
        assert_eq!(format_list(&[]), "no environments\n");
    }

    #[test]
    fn status_shows_raw_created_state() {
        let text = format_status(&[env("caltui", EnvironmentStatus::Stopped)]);
        assert!(text.contains("status:      stopped"));
        assert!(text.contains("podman:      Created"));
        assert!(text.contains("id:          a482c3344f51"));
    }
}
