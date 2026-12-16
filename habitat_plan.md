# Distrobox Controller — Implementation Plan

## 1. Project overview

Build a lightweight Rust application that simplifies managing Distrobox environments.

The application should provide a convenient interface for:

- Listing available Distrobox environments.
- Starting and entering environments.
- Stopping environments.
- Creating environments from configuration.
- Removing environments.
- Viewing environment status.
- Interactively selecting environments through Rofi.

The application should act as a frontend and orchestrator for the existing Distrobox CLI. It should not reimplement container management.

### Design principles

1. Use existing Distrobox functionality wherever possible.
2. Keep the application small and easy to maintain.
3. Never require root privileges for normal operations.
4. Keep configuration separate from application code.
5. Support both CLI and graphical workflows.
6. Make operations predictable and avoid destructive surprises.
7. Work on Fedora Atomic without modifying the immutable host.
8. Keep the architecture extensible for future Ansible integration.

## 2. Technology choices

- Language: Rust, using stable Rust.
- CLI parsing: clap.
- Serialization: serde.
- Configuration: TOML.
- Error handling: anyhow or thiserror.
- Logging: tracing.
- External commands: std::process::Command.
- Interactive selector: Rofi (`rofi -dmenu`).
- Testing: Rust unit and integration tests.

Avoid introducing a large framework or unnecessary dependencies.

## 3. Configuration

Configuration location:

`~/.config/distrobox-controller/config.toml`

Example:

```toml
[settings]
default_selector = "rofi"
confirm_before_remove = true
auto_enter_after_start = true

[boxes.rust-dev]
description = "Rust development environment"
image = "fedora:latest"
home = "~/Development/boxes/rust-dev"
start_on_select = true

[boxes.infra-dev]
description = "Infrastructure development"
image = "fedora:latest"
home = "~/Development/boxes/infra-dev"
start_on_select = true

[boxes.python-dev]
description = "Python development"
image = "fedora:latest"
start_on_select = true
```

Requirements:

- Configuration must be optional.
- Existing Distrobox environments should be discoverable even if they are not configured.
- Configured boxes can contain additional metadata.
- Validate configuration before executing operations.
- Support environment-specific image and home directory settings.
- Expand `~` correctly.
- Never store passwords, tokens or other secrets in this configuration.

Configuration describes desired environments; it should not automatically delete environments that are absent from the configuration.

## 4. CLI interface

Implement the following commands.

### Interactive selector

```bash
distrobox-controller
```

Open the configured selector.

Display all discovered environments with:

- Name.
- Description, when available.
- Current status.
- Whether the environment is configured.

Actions:

- Enter environment.
- Start environment.
- Stop environment.
- View details.
- Remove environment (with confirmation).

The selector should refresh after state-changing operations.

### List

```bash
distrobox-controller list
```

List all available environments and their current status.

### Start

```bash
distrobox-controller start rust-dev
```

Start an existing stopped environment.

Do not enter it unless `auto_enter_after_start` is enabled or the user explicitly requests it.

### Enter

```bash
distrobox-controller enter rust-dev
```

Enter the selected environment.

If stopped, start it first.

The application should replace its own process with the Distrobox enter process where practical, preserving normal interactive terminal behavior and exit codes.

### Stop

```bash
distrobox-controller stop rust-dev
```

Stop the selected environment.

Do not silently terminate other environments.

### Status

```bash
distrobox-controller status
distrobox-controller status rust-dev
```

Display environment status and relevant configuration information.

### Create

```bash
distrobox-controller create rust-dev
```

Create an environment using its configured definition.

Do not overwrite existing environments.

Allow an explicit option for creating an environment from a supplied image.

### Remove

```bash
distrobox-controller remove rust-dev
```

Remove an environment.

Require explicit confirmation unless an additional `--yes` flag is supplied.

Never remove an environment merely because it is missing from the configuration.

### Refresh

```bash
distrobox-controller refresh
```

Refresh the environment inventory and report differences between configured and discovered environments.

Do not perform destructive synchronization.

## 5. Rofi integration

Implement a Rofi-based selector.

Command:

```bash
distrobox-controller
```

The application should:

1. Discover available environments.
2. Build a human-readable selection list.
3. Launch Rofi in dmenu mode.
4. Read the selected environment.
5. Present available actions.
6. Execute the requested action.
7. Refresh the selection list when appropriate.

Suggested appearance:

```text
rust-dev       Rust development       Running
infra-dev      Infrastructure         Stopped
python-dev     Python development     Stopped
```

Use Rofi's existing configuration and theming. Do not introduce a custom graphical toolkit.

Requirements:

- Handle cancellation without errors.
- Handle missing Rofi gracefully.
- Provide a CLI alternative.
- Do not depend on Wayland-specific APIs.
- Avoid parsing display text to identify environments; use stable identifiers.

## 6. Distrobox integration

Use the Distrobox CLI as the primary integration interface.

Expected commands include:

- `distrobox list`
- `distrobox create`
- `distrobox enter`
- `distrobox stop`
- `distrobox rm`

Use the official CLI rather than directly manipulating Podman containers.

Important implementation requirements:

- Check that Distrobox is installed.
- Check command availability before executing operations.
- Capture stdout and stderr.
- Return meaningful errors.
- Handle non-zero exit codes.
- Avoid shell command construction and shell injection.
- Pass arguments directly to process execution.
- Handle missing environments.
- Handle already-running and already-stopped environments gracefully.

Environment discovery and status detection should be implemented as separate modules.

Do not assume the textual output of `distrobox list` is a stable machine-readable API. Isolate its parsing behind a dedicated adapter and test against representative output from the installed Distrobox version.

Prefer authoritative container state information from supported Distrobox/Podman interfaces where possible.

## 7. Application architecture

Keep the implementation modular.

Suggested structure:

```text
src/
├── main.rs
├── cli.rs
├── config.rs
├── error.rs
├── models.rs
├── distrobox/
│   ├── mod.rs
│   ├── client.rs
│   ├── discovery.rs
│   └── lifecycle.rs
├── selector/
│   ├── mod.rs
│   └── rofi.rs
└── commands/
    ├── mod.rs
    ├── list.rs
    ├── start.rs
    ├── stop.rs
    ├── enter.rs
    ├── create.rs
    └── remove.rs
```

Suggested environment model:

```rust
struct Environment {
    name: String,
    description: Option<String>,
    status: EnvironmentStatus,
    configured: bool,
}

enum EnvironmentStatus {
    Running,
    Stopped,
    Unknown,
}
```

The exact implementation can be adjusted as the project develops.

Keep Distrobox command execution isolated from CLI parsing and selector logic.

## 8. Error handling and safety

The application must:

- Never use sudo automatically.
- Never silently delete environments.
- Never stop all environments as a side effect of entering another.
- Never modify existing containers without explicit user action.
- Never assume that a failed command means an environment is absent.
- Provide actionable error messages.
- Handle missing configuration gracefully.
- Handle interrupted processes and selector cancellation.

For interactive operations, show the environment name and action before destructive changes.

## 9. Testing

Create tests for:

- Configuration loading.
- Configuration validation.
- Home directory expansion.
- Environment discovery.
- Environment status mapping.
- Invalid environment names.
- Missing Distrobox installation.
- Command execution failures.
- Rofi cancellation.
- Rofi selection parsing.
- Removal confirmation.

Use mocked command execution for unit and integration tests.

Do not require an actual Distrobox installation to run the ordinary test suite.

Provide a separate manual integration test procedure using disposable environments.

## 10. Documentation

Create a README covering:

- Project purpose.
- Dependencies.
- Installation.
- Configuration.
- CLI usage.
- Rofi integration.
- Troubleshooting.
- Fedora Atomic compatibility.

Include example configuration and screenshots or terminal examples.

## 11. Implementation phases

### Phase 1 — Foundation

- Initialize Rust project.
- Implement CLI parsing.
- Implement configuration loading.
- Implement Distrobox command adapter.
- Implement environment discovery.
- Implement list and status.

Deliverable: A working CLI that can discover and display environments.

### Phase 2 — Lifecycle management

- Implement start.
- Implement stop.
- Implement enter.
- Implement create.
- Implement remove with confirmation.
- Implement error handling.

Deliverable: Complete basic environment management from the terminal.

### Phase 3 — Rofi integration

- Implement environment selector.
- Implement action selection.
- Add status indicators.
- Handle cancellation.
- Refresh after operations.

Deliverable: Interactive graphical environment manager.

### Phase 4 — Quality and packaging

- Complete tests.
- Improve error messages.
- Write documentation.
- Add installation instructions.
- Test on Fedora Sway Atomic.
- Ensure all application files can be installed under the user's home directory.

Deliverable: Usable first release.

## 12. Explicitly out of scope

Do not implement these features in the initial release:

- Docker Compose management.
- Project directory management.
- Automatic project switching.
- Automatic stopping of previously active environments.
- Container resource monitoring.
- Container networking management.
- Kubernetes management.
- Automatic package installation inside environments.
- Automatic updates of all environments.

These may be considered for future versions.

## 13. Future direction

The application should leave room for:

- Project-to-environment mappings.
- Docker Compose lifecycle integration.
- Multiple environments per project.
- Ansible-managed environment definitions.
- Environment templates.
- Environment update management.
- A dedicated development workspace selector.

The initial release should remain a focused Distrobox controller rather than becoming a general-purpose container manager.

## 14. Definition of done

The first release is complete when:

1. The application discovers existing Distrobox environments.
2. It displays their current status.
3. It can start, stop and enter environments.
4. It can create environments from configuration.
5. It can safely remove environments.
6. It provides a functional Rofi selector.
7. It works without root privileges.
8. It works on Fedora Sway Atomic.
9. Its core functionality is covered by automated tests.
10. It is documented and can be installed without modifying the immutable host.