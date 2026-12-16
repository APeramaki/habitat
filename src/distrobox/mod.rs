mod discover;
mod lifecycle;

use crate::command::{CommandRunner, require};
use crate::config::{Config, home_dir};
use crate::error::Result;
use crate::models::Environment;

pub use lifecycle::{enter, start, start_and_stop_others, stop};

pub fn inventory(runner: &impl CommandRunner, config: &Config) -> Result<Vec<Environment>> {
    require(runner, "distrobox")?;
    let _engine = crate::engine::detect(runner, crate::engine::configured_manager().as_deref())?;
    let discovered = discover::query(runner)?;
    discover::merge(discovered, config, home_dir().as_deref())
}
