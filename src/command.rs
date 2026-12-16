use std::path::Path;
use std::process::Command;

#[cfg(test)]
use std::collections::{HashMap, HashSet};

use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

pub trait CommandRunner {
    fn output(&self, program: &str, args: &[String]) -> Result<Output>;
    fn exec(&self, program: &str, args: &[String]) -> Result<()>;
    fn exists(&self, program: &str) -> bool;
}

pub struct SystemRunner;

impl CommandRunner for SystemRunner {
    fn output(&self, program: &str, args: &[String]) -> Result<Output> {
        let out = Command::new(program)
            .args(args)
            .output()
            .map_err(|source| Error::Spawn {
                program: program.to_string(),
                source,
            })?;
        Ok(Output {
            status: out.status.code().unwrap_or(1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }

    fn exec(&self, program: &str, args: &[String]) -> Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            let err = Command::new(program).args(args).exec();
            Err(Error::Spawn {
                program: program.to_string(),
                source: err,
            })
        }
        #[cfg(not(unix))]
        {
            let _ = (program, args);
            Err(Error::Command {
                program: program.to_string(),
                status: 1,
                message: "process replacement requires unix".to_string(),
            })
        }
    }

    fn exists(&self, program: &str) -> bool {
        program_exists(program)
    }
}

pub fn require(runner: &impl CommandRunner, program: &str) -> Result<()> {
    if runner.exists(program) {
        return Ok(());
    }
    Err(match program {
        "distrobox" => Error::DistroboxMissing,
        "podman" => Error::PodmanMissing,
        "foot" => Error::FootMissing,
        other => Error::Command {
            program: other.to_string(),
            status: 127,
            message: "not found".to_string(),
        },
    })
}

pub fn checked(runner: &impl CommandRunner, program: &str, args: &[String]) -> Result<Output> {
    let out = runner.output(program, args)?;
    if out.status == 0 {
        return Ok(out);
    }
    let message = one_line(if out.stderr.trim().is_empty() {
        &out.stdout
    } else {
        &out.stderr
    });
    let message = if message.is_empty() {
        "command failed".to_string()
    } else {
        message
    };
    Err(Error::Command {
        program: program.to_string(),
        status: out.status,
        message,
    })
}

fn one_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn program_exists(program: &str) -> bool {
    if program.is_empty() {
        return false;
    }
    if program.contains('/') {
        return is_runnable(Path::new(program));
    }
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| is_runnable(&dir.join(program)))
}

fn is_runnable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .map(|meta| meta.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(test)]
#[derive(Default)]
pub struct FakeRunner {
    pub bins: HashSet<String>,
    pub stdout: HashMap<String, String>,
    pub stderr: HashMap<String, String>,
    pub status: HashMap<String, i32>,
    pub calls: std::cell::RefCell<Vec<(String, Vec<String>)>>,
    pub execs: std::cell::RefCell<Vec<(String, Vec<String>)>>,
}

#[cfg(test)]
impl FakeRunner {
    pub fn with_tools() -> Self {
        let mut bins = HashSet::new();
        bins.insert("distrobox".to_string());
        bins.insert("podman".to_string());
        Self {
            bins,
            ..Self::default()
        }
    }

    pub fn key(program: &str, args: &[String]) -> String {
        match (program, args.first().map(String::as_str)) {
            ("podman", Some("ps")) => "podman ps".to_string(),
            ("podman", Some("start")) => "podman start".to_string(),
            ("distrobox", Some(cmd)) => format!("distrobox {cmd}"),
            _ => program.to_string(),
        }
    }
}

#[cfg(test)]
impl CommandRunner for FakeRunner {
    fn output(&self, program: &str, args: &[String]) -> Result<Output> {
        self.calls
            .borrow_mut()
            .push((program.to_string(), args.to_vec()));
        let key = Self::key(program, args);
        Ok(Output {
            status: self.status.get(&key).copied().unwrap_or(0),
            stdout: self.stdout.get(&key).cloned().unwrap_or_default(),
            stderr: self.stderr.get(&key).cloned().unwrap_or_default(),
        })
    }

    fn exec(&self, program: &str, args: &[String]) -> Result<()> {
        self.execs
            .borrow_mut()
            .push((program.to_string(), args.to_vec()));
        Ok(())
    }

    fn exists(&self, program: &str) -> bool {
        self.bins.contains(program)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_includes_stderr() {
        let mut runner = FakeRunner::with_tools();
        runner.status.insert("podman ps".to_string(), 125);
        runner
            .stderr
            .insert("podman ps".to_string(), "cannot connect\n".to_string());
        let err = checked(&runner, "podman", &["ps".to_string()]).unwrap_err();
        assert_eq!(err.to_string(), "podman failed (125): cannot connect");
    }
}
