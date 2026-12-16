use std::io;
use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("distrobox is not installed or not on PATH")]
    DistroboxMissing,
    #[error("no container engine found; install podman or docker")]
    EngineMissing,
    #[error("container engine `{0}` is not on PATH")]
    EngineUnavailable(String),
    #[error("foot is not installed; run habitat inside a terminal instead")]
    FootMissing,
    #[error("invalid environment name `{0}`")]
    InvalidName(String),
    #[error("environment not found: {0}")]
    NotFound(String),
    #[error("{program} failed ({status}): {message}")]
    Command {
        program: String,
        status: i32,
        message: String,
    },
    #[error("failed to run {program}: {source}")]
    Spawn {
        program: String,
        #[source]
        source: io::Error,
    },
    #[error("failed to read config {path}: {source}")]
    ConfigRead {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("invalid config {path}: {source}")]
    ConfigParse {
        path: String,
        #[source]
        source: toml::de::Error,
    },
    #[error("invalid config: {0}")]
    ConfigInvalid(String),
    #[error("failed to parse container list: {0}")]
    Parse(String),
    #[error(transparent)]
    Io(#[from] io::Error),
}
