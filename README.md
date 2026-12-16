# Habitat

A small Distrobox launcher. It discovers boxes, shows their status, and can start, stop, and enter them. It does not reimplement containers and it never uses sudo.

The main interface is a Rosé Pine main TUI, meant to sit in a small floating Foot window. Create and remove are not in this slice.

## Dependencies

- Distrobox
- Podman or Docker. Habitat picks the same engine Distrobox would: Podman if it is on `PATH`, otherwise Docker. Set `DBX_CONTAINER_MANAGER` to force one.
- Foot, if you want the floating window. From an existing terminal, Habitat draws in place.
- A Sway snippet is optional. See `contrib/sway.conf`.

## Build

Stable Rust. On Fedora Atomic, keep the toolchain in your home directory or in a Distrobox so the host stays unmodified.

```bash
cargo build --release
mkdir -p ~/.local/bin
cp target/release/habitat ~/.local/bin/
```

If Rust lives in a Distrobox whose home is this checkout:

```bash
distrobox enter habitat -- bash -lc 'cargo build --release'
cp target/release/habitat ~/.local/bin/
```

The binary talks to host Distrobox and its container engine. Run it on the host, not inside a box.

## Config

Optional. `~/.config/habitat/config.toml`, or `$XDG_CONFIG_HOME/habitat/config.toml`.

Missing config is fine. Boxes that exist but are not listed here still show up. A configured box that does not exist yet is listed by the CLI as `absent`. It is not offered in the launcher, and nothing is deleted because it is missing from the file.

```toml
[settings]
confirm_before_remove = true
auto_enter_after_start = true

[boxes.rust-dev]
description = "Rust development environment"
image = "fedora:latest"
home = "~/Development/boxes/rust-dev"
```

`~` is expanded. Do not put secrets in this file.

`image` and `home` are metadata for now. `habitat start` does not enter the box, even if `auto_enter_after_start` is set.

## CLI

```bash
habitat                 # launcher
habitat list
habitat status
habitat status rust-dev
habitat start rust-dev
habitat stop rust-dev
habitat enter rust-dev
```

`enter` replaces this process with `distrobox enter`, so the shell keeps the terminal. If the box is stopped, Distrobox starts it.

`stop` passes `--yes` for that one name. It never passes `--all`.

## Launcher

With no terminal, `habitat` opens a Foot window sized to the list, app-id `habitat`, in Rosé Pine main. Sway should float that window and not force a size. With a terminal, it draws there and leaves your shell on exit.

```text
┌ habitat ──────────────────────┐
│ > * habitat   rust box running│
│   - caltui    fedora:45 stopped│
│ >                             │
│ 1/2  enter start/stop  → options│
└───────────────────────────────┘
```

- Enter starts a stopped box and stops a running one. The line shows `starting <name>` or `stopping <name>` while that runs.
- Right arrow opens options: enter, start, stop, details, and start, stop others. `1`–`5` run those. Enter in that menu runs the highlighted one. Left arrow or Esc closes it.
- `start, stop others` starts the selected box and stops every other running box by name. It never passes `--all`.
- Type to filter by name, description, or image. Letters always filter, including `c`.
- `j` / `k` and up/down move when you are not filtering.
- Esc backs out of a filter. From the list, Esc or `q` cancels with exit code 0.
- The floating window uses a 16pt monospace font. That does not change Foot or Warp elsewhere.
- Details grows the floating window to fit, then shrinks it again on the way back. Up and down scroll if a line still does not fit.
- The enter option replaces the Foot window with the box shell.
- A missing description is filled with the short image name, such as `fedora:45`.
- Start uses `podman start` or `docker start` because Distrobox 1.8 has no start command, and only after the name was discovered as a Distrobox.

A box the engine reports as `Created` is shown as stopped.

## Sway

```bash
# from contrib/sway.conf
for_window [app_id="habitat"] {
    floating enable
    border pixel 2
    move position center
}
bindsym $mod+b exec habitat
```

## Troubleshooting

- `distrobox is not installed or not on PATH`: the launcher is a host tool.
- `foot is not installed`: run `habitat` from a terminal, or install Foot.
- `no container engine found` or `podman failed` / `docker failed`: start and discovery need the user engine socket. Do not prefix Habitat with sudo.
- A status of `unknown` means Podman reported a state this version does not map. Details still show the raw string.

## Tests

```bash
cargo test
```

The suite does not need a running Distrobox. It uses a fake command runner.
