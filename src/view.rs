//! The view: the screen's layout, the camera over the world, and the minimap's
//! scale. The camera moves by the arrow keys or WASD, and by the pointer at an
//! edge of the screen.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

/// The canvas, `Game::CANVAS_SIZE`.
pub const SCREEN_W: f32 = 480.0;
pub const SCREEN_H: f32 = 270.0;
/// The view of the world is the canvas above the panel.
pub const VIEW_H: f32 = 230.0;
/// The world, the map's 200×120 cells of 8 pixels.
pub const WORLD_W: f32 = 1600.0;
pub const WORLD_H: f32 = 960.0;
/// The minimap on the panel: one pixel for `MINIMAP_SCALE` world pixels.
pub const MINIMAP: Rect = Rect::new(4.0, 232.0, 64.0, 38.0);
pub const MINIMAP_SCALE: f32 = 25.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewTuning {
    /// Pixels a second the arrow keys move the camera.
    pub key_speed: f32,
    /// Pixels a second the pointer at an edge moves it.
    pub edge_speed: f32,
}

/// The point of the map opposite `p` through its middle: red's twin of blue's.
pub fn mirror(p: Vec2) -> Vec2 {
    vec2(WORLD_W - p.x, WORLD_H - p.y)
}

/// The camera held so the view stays on the world.
pub fn clamp_camera(camera: Vec2) -> Vec2 {
    vec2(camera.x.clamp(0.0, WORLD_W - SCREEN_W), camera.y.clamp(0.0, WORLD_H - VIEW_H))
}

/// The camera that puts `p` in the middle of the view.
pub fn centered_on(p: Vec2) -> Vec2 {
    clamp_camera(p - vec2(SCREEN_W / 2.0, VIEW_H / 2.0))
}

/// Whether a canvas pixel is in the view, above the panel.
pub fn in_view(pointer: (i32, i32)) -> bool {
    (pointer.1 as f32) < VIEW_H
}

/// The world point under a canvas pixel of the view.
pub fn to_world(camera: Vec2, pointer: (i32, i32)) -> Vec2 {
    camera + vec2(pointer.0 as f32 + 0.5, pointer.1 as f32 + 0.5)
}

/// The world point under a canvas pixel of the minimap, if it is on it.
pub fn minimap_to_world(pointer: (i32, i32)) -> Option<Vec2> {
    let p = vec2(pointer.0 as f32 + 0.5, pointer.1 as f32 + 0.5);
    MINIMAP.contains(p).then(|| (p - MINIMAP.pos()) * MINIMAP_SCALE)
}

/// The minimap pixel of a world point.
pub fn world_to_minimap(p: Vec2) -> Vec2 {
    MINIMAP.pos() + p / MINIMAP_SCALE
}

/// The camera after a step: moved by the keys and by the pointer at an edge.
pub fn step_camera(camera: Vec2, input: &Input, tuning: &ViewTuning) -> Vec2 {
    let mut way = vec2(input.axis_x() * tuning.key_speed, input.axis_y() * tuning.key_speed);
    if let Some((x, y)) = input.pointer {
        if x <= 1 {
            way.x -= tuning.edge_speed;
        }
        if x as f32 >= SCREEN_W - 2.0 {
            way.x += tuning.edge_speed;
        }
        if y <= 1 {
            way.y -= tuning.edge_speed;
        }
        if y as f32 >= SCREEN_H - 2.0 {
            way.y += tuning.edge_speed;
        }
    }
    clamp_camera(camera + way * DT)
}
