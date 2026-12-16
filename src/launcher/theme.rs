use std::path::Path;

use ratatui::style::Color;

pub const BASE: Color = Color::Rgb(0x19, 0x17, 0x24);
pub const OVERLAY: Color = Color::Rgb(0x26, 0x23, 0x3a);
pub const MUTED: Color = Color::Rgb(0x6e, 0x6a, 0x86);
pub const SUBTLE: Color = Color::Rgb(0x90, 0x8c, 0xaa);
pub const TEXT: Color = Color::Rgb(0xe0, 0xde, 0xf4);
pub const LOVE: Color = Color::Rgb(0xeb, 0x6f, 0x92);
pub const GOLD: Color = Color::Rgb(0xf6, 0xc1, 0x77);
pub const FOAM: Color = Color::Rgb(0x9c, 0xcf, 0xd8);
pub const IRIS: Color = Color::Rgb(0xc4, 0xa7, 0xe7);
pub const HIGHLIGHT_MED: Color = Color::Rgb(0x40, 0x3d, 0x52);
pub const HIGHLIGHT_HIGH: Color = Color::Rgb(0x52, 0x4f, 0x67);

pub const WINDOW_COLS: u16 = 52;
pub const LAUNCHER_FONT: &str = "monospace:size=16";

/// Borders, prompt, and hint, plus one row per box.
/// Never shorter than the options menu, and capped so a long list stays small.
pub fn window_rows(live_boxes: usize) -> u16 {
    let list = live_boxes.clamp(1, 8) as u16 + 4;
    list.max(7)
}

pub fn foot_args(exe: &Path, cols: u16, rows: u16) -> Vec<String> {
    let mut args = vec![
        "--app-id=habitat".to_string(),
        "--title=habitat".to_string(),
        format!("--font={LAUNCHER_FONT}"),
        format!("--window-size-chars={cols}x{rows}"),
    ];
    for (key, value) in FOOT_COLORS {
        args.push(format!("--override={key}={value}"));
    }
    args.push(exe.display().to_string());
    args
}

const FOOT_COLORS: &[(&str, &str)] = &[
    ("colors.background", "191724"),
    ("colors.foreground", "e0def4"),
    ("colors.selection-background", "403d52"),
    ("colors.selection-foreground", "e0def4"),
    ("colors.regular0", "26233a"),
    ("colors.regular1", "eb6f92"),
    ("colors.regular2", "31748f"),
    ("colors.regular3", "f6c177"),
    ("colors.regular4", "9ccfd8"),
    ("colors.regular5", "c4a7e7"),
    ("colors.regular6", "ebbcba"),
    ("colors.regular7", "e0def4"),
    ("colors.bright0", "6e6a86"),
    ("colors.bright1", "eb6f92"),
    ("colors.bright2", "31748f"),
    ("colors.bright3", "f6c177"),
    ("colors.bright4", "9ccfd8"),
    ("colors.bright5", "c4a7e7"),
    ("colors.bright6", "ebbcba"),
    ("colors.bright7", "e0def4"),
];

pub fn needs_window(stdin_tty: bool, stdout_tty: bool) -> bool {
    !(stdin_tty && stdout_tty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foot_launch_is_direct_and_themed() {
        let args = foot_args(
            Path::new("/usr/local/bin/habitat"),
            WINDOW_COLS,
            window_rows(2),
        );
        assert_eq!(args[0], "--app-id=habitat");
        assert!(args.iter().any(|arg| arg == "--font=monospace:size=16"));
        assert!(args.iter().any(|arg| arg == "--window-size-chars=52x7"));
        assert_eq!(window_rows(0), 7);
        assert_eq!(window_rows(9), 12);
        assert!(
            args.iter()
                .any(|arg| arg == "--override=colors.background=191724")
        );
        assert_eq!(
            args.last().map(String::as_str),
            Some("/usr/local/bin/habitat")
        );
        assert!(
            !args
                .iter()
                .any(|arg| arg.contains("sh -c") || arg == "--all")
        );
        assert!(needs_window(false, false));
        assert!(needs_window(true, false));
        assert!(!needs_window(true, true));
    }
}
