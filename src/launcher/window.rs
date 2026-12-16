use std::process::Command;

use serde_json::Value;

/// Pixel height of the list window, captured before the first details resize.
#[derive(Clone, Copy)]
pub struct ListWindow {
    height_px: i32,
    rows: u16,
}

/// Remember the current list window, then grow it from that fixed cell size.
/// Later closes restore `height_px` exactly, so rounding cannot shrink the list.
pub fn grow_from_list(saved: &mut Option<ListWindow>, current_rows: u16, target_rows: u16) {
    if saved.is_none()
        && current_rows > 0
        && let Some(height_px) = habitat_height_px()
    {
        *saved = Some(ListWindow {
            height_px,
            rows: current_rows,
        });
    }
    let Some(list) = *saved else {
        return;
    };
    let target = pixel_height(list.height_px, list.rows, target_rows).max(list.height_px);
    set_height(target);
}

pub fn restore(list: ListWindow) {
    set_height(list.height_px);
}

fn pixel_height(list_px: i32, list_rows: u16, target_rows: u16) -> i32 {
    if list_rows == 0 || target_rows == 0 {
        return list_px;
    }
    let cell = list_px as f32 / list_rows as f32;
    (cell * target_rows as f32).ceil() as i32
}

fn set_height(height_px: i32) {
    if height_px <= 0 {
        return;
    }
    let _ = Command::new("swaymsg")
        .arg(format!(
            "[app_id=\"habitat\"] resize set height {height_px}px"
        ))
        .status();
}

fn habitat_height_px() -> Option<i32> {
    let output = Command::new("swaymsg")
        .args(["-t", "get_tree"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let tree: Value = serde_json::from_slice(&output.stdout).ok()?;
    find_height(&tree, "habitat")
}

fn find_height(node: &Value, app_id: &str) -> Option<i32> {
    if node.get("app_id").and_then(Value::as_str) == Some(app_id) {
        return node
            .get("rect")
            .and_then(|rect| rect.get("height"))
            .and_then(Value::as_i64)
            .map(|height| height as i32);
    }
    let children = node
        .get("nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .chain(
            node.get("floating_nodes")
                .and_then(Value::as_array)
                .into_iter()
                .flatten(),
        );
    for child in children {
        if let Some(height) = find_height(child, app_id) {
            return Some(height);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_floating_habitat_window() {
        let tree = serde_json::json!({
            "nodes": [{
                "floating_nodes": [{
                    "app_id": "habitat",
                    "rect": { "height": 220 }
                }]
            }]
        });
        assert_eq!(find_height(&tree, "habitat"), Some(220));
        assert_eq!(find_height(&tree, "other"), None);
    }

    #[test]
    fn restore_uses_the_original_pixels_not_the_grown_window() {
        let grown = pixel_height(220, 7, 12);
        assert!(grown > 220);
        assert_eq!(pixel_height(220, 7, 7), 220);
    }
}
