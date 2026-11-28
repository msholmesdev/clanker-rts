//! The ground: the map of rock, rail and forts, the cover on it, the claims and
//! the forts. Paths round the rocks, and the cover a man has from a shooter.
//!
//! Rocks are solid cells and never break. Fences and barrels are entities with
//! hit points, which TNT breaks (M3); they do not stop anyone walking.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::squads::Team;
use crate::view::{SCREEN_W, VIEW_H};

pub const CELL: f32 = 8.0;
/// The ground's sand, dark to light, under the map's tiles.
const SAND: [Color; 4] =
    [Color::hex(0xa27447), Color::hex(0xad7f50), Color::hex(0xb98a58), Color::hex(0xc49563)];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoverTuning {
    /// How far from a man, toward the shooter, cover counts, in pixels.
    pub reach: f32,
    /// The share of a shot's damage each kind of cover takes away.
    pub rock: f32,
    pub fence: f32,
    pub barrel: f32,
    /// The hit points of a fence and of a barrel.
    pub fence_hp: f32,
    pub barrel_hp: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverKind {
    FenceH,
    FenceV,
    Barrel,
}

impl CoverKind {
    pub fn sprite(self) -> &'static str {
        match self {
            CoverKind::FenceH => "fence_h",
            CoverKind::FenceV => "fence_v",
            CoverKind::Barrel => "barrel",
        }
    }

    /// The box that stops a shot, about its middle.
    pub fn size(self) -> (f32, f32) {
        match self {
            CoverKind::FenceH => (8.0, 6.0),
            CoverKind::FenceV => (6.0, 8.0),
            CoverKind::Barrel => (6.0, 7.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cover {
    pub id: u32,
    pub kind: CoverKind,
    /// The middle of its cell.
    pub pos: Vec2,
    /// At 0 it is broken: drawn broken, and no cover.
    pub hp: f32,
}

impl Cover {
    pub fn rect(&self) -> Rect {
        let (w, h) = self.kind.size();
        Rect::centered(self.pos, w, h)
    }

    pub fn broken(&self) -> bool {
        self.hp <= 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClaimKind {
    Gold,
    Water,
    Depot,
}

impl ClaimKind {
    pub fn sprite(self) -> &'static str {
        match self {
            ClaimKind::Gold => "gold_claim",
            ClaimKind::Water => "water_tower",
            ClaimKind::Depot => "depot",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ClaimKind::Gold => "gold claim",
            ClaimKind::Water => "water tower",
            ClaimKind::Depot => "rail depot",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Claim {
    pub id: u32,
    pub kind: ClaimKind,
    /// The middle of its 2×2 cells.
    pub pos: Vec2,
    pub owner: Option<Team>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fort {
    pub team: Team,
    /// The middle of its 6×6 cells.
    pub pos: Vec2,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Terrain {
    pub map: Map,
    pub cover: Vec<Cover>,
    pub claims: Vec<Claim>,
    pub forts: Vec<Fort>,
}

impl Terrain {
    /// The map's spawns made into cover, claims and forts, ids from `ids`.
    pub fn new(map: Map, ids: &mut Ids, tuning: &CoverTuning) -> Terrain {
        let mut cover = Vec::new();
        let mut claims = Vec::new();
        let mut forts = Vec::new();
        for spawn in map.spawns() {
            let rect = map.cell_rect(spawn.cell);
            let middle = rect.center();
            let corner = rect.pos();
            let mut add_cover = |kind: CoverKind, hp: f32| {
                cover.push(Cover { id: ids.next_id(), kind, pos: middle, hp });
            };
            match spawn.name.as_str() {
                "fence_h" => add_cover(CoverKind::FenceH, tuning.fence_hp),
                "fence_v" => add_cover(CoverKind::FenceV, tuning.fence_hp),
                "barrel" => add_cover(CoverKind::Barrel, tuning.barrel_hp),
                "gold" | "water" | "depot" => {
                    let kind = match spawn.name.as_str() {
                        "gold" => ClaimKind::Gold,
                        "water" => ClaimKind::Water,
                        _ => ClaimKind::Depot,
                    };
                    let pos = corner + vec2(CELL, CELL);
                    claims.push(Claim { id: ids.next_id(), kind, pos, owner: None });
                }
                "fort_blue" | "fort_red" => {
                    let team = if spawn.name == "fort_blue" { Team::Blue } else { Team::Red };
                    forts.push(Fort { team, pos: corner + vec2(3.0 * CELL, 3.0 * CELL) });
                }
                other => panic!("world.map: spawn `{other}` at {} is no kind the game knows", spawn.cell),
            }
        }
        Terrain { map, cover, claims, forts }
    }

    pub fn fort(&self, team: Team) -> &Fort {
        match self.forts.iter().find(|fort| fort.team == team) {
            Some(fort) => fort,
            None => panic!("the map has no fort of {team:?}"),
        }
    }

    /// Whether a point is on the map and not in rock or a fort.
    pub fn open(&self, p: Vec2) -> bool {
        match self.map.cell_at(p) {
            Some(cell) => !self.map.is_solid(cell),
            None => false,
        }
    }

    /// `p`, or the middle of the nearest open cell to it.
    pub fn nearest_open(&self, p: Vec2) -> Vec2 {
        if self.open(p) {
            return p;
        }
        for ring in 1..12_i32 {
            let mut best: Option<(f32, Vec2)> = None;
            for dy in -ring..=ring {
                for dx in -ring..=ring {
                    if dx.abs() != ring && dy.abs() != ring {
                        continue;
                    }
                    let q = p + vec2(dx as f32 * CELL, dy as f32 * CELL);
                    let Some(cell) = self.map.cell_at(q) else { continue };
                    let middle = self.map.cell_rect(cell).center();
                    if self.open(middle) {
                        let d = middle.distance(p);
                        if best.is_none_or(|(bd, _)| d < bd) {
                            best = Some((d, middle));
                        }
                    }
                }
            }
            if let Some((_, q)) = best {
                return q;
            }
        }
        p
    }

    /// Whether a body about 4 pixels wide can walk straight from `a` to `b`.
    pub fn clear_line(&self, a: Vec2, b: Vec2) -> bool {
        let d = b - a;
        let steps = (d.length() / 2.0).ceil().max(1.0) as u32;
        for i in 0..=steps {
            let p = a + d * (i as f32 / steps as f32);
            for off in [vec2(0.0, 0.0), vec2(2.0, 2.0), vec2(-2.0, 2.0), vec2(2.0, -2.0), vec2(-2.0, -2.0)] {
                if !self.open(p + off) {
                    return false;
                }
            }
        }
        true
    }

    /// The waypoints from `from` to `to` round the rocks: the last is `to`, or the
    /// open point nearest it. Empty when no way leads there.
    pub fn path(&self, from: Vec2, to: Vec2) -> Vec<Vec2> {
        let to = self.nearest_open(to);
        if self.clear_line(from, to) {
            return vec![to];
        }
        let (Some(start), Some(goal)) = (self.map.cell_at(from), self.map.cell_at(to)) else {
            return Vec::new();
        };
        let open = self.map.open_kinds();
        let field = self.map.distance_field(&[goal], &open, Neighbors::Eight);
        if field.distance(start).is_none() {
            return Vec::new();
        }
        // The cells of the way, then only the corners a straight walk cannot skip.
        let mut cells = Vec::new();
        let mut cell = start;
        while let Some(next) = field.step_from(cell) {
            cells.push(self.map.cell_rect(next).center());
            cell = next;
        }
        cells.push(to);
        let mut points = Vec::new();
        let mut anchor = from;
        let mut i = 0;
        while i < cells.len() {
            let mut j = i;
            while j + 1 < cells.len() && self.clear_line(anchor, cells[j + 1]) {
                j += 1;
            }
            points.push(cells[j]);
            anchor = cells[j];
            i = j + 1;
        }
        points
    }

    /// Moves `pos` by `delta` along x, then along y, each only if it stays open.
    pub fn slide(&self, pos: &mut Vec2, delta: Vec2) {
        let x = vec2(pos.x + delta.x, pos.y);
        if self.open(x) {
            *pos = x;
        }
        let y = vec2(pos.x, pos.y + delta.y);
        if self.open(y) {
            *pos = y;
        }
    }

    /// The share of damage cut from a shot at a man at `target` from `shooter`:
    /// the best cover on the line from him toward the shooter, within reach.
    pub fn cover(&self, target: Vec2, shooter: Vec2, tuning: &CoverTuning) -> f32 {
        let d = shooter - target;
        let length = d.length();
        if length < 4.0 {
            return 0.0;
        }
        let way = d / length;
        let mut best: f32 = 0.0;
        let mut s = 2.0;
        while s <= tuning.reach.min(length - 2.0) {
            let p = target + way * s;
            if !self.open(p) {
                best = best.max(tuning.rock);
            }
            for cover in self.cover.iter().filter(|cover| !cover.broken()) {
                if cover.rect().contains(p) {
                    let cut = match cover.kind {
                        CoverKind::FenceH | CoverKind::FenceV => tuning.fence,
                        CoverKind::Barrel => tuning.barrel,
                    };
                    best = best.max(cut);
                }
            }
            s += 2.0;
        }
        best
    }

    /// The ground, the rocks and rails, then the claims, cover and forts.
    pub fn draw(&self, d: &mut DrawList, camera: Vec2, tick: u32) {
        let view = Rect::new(camera.x.floor(), camera.y.floor(), SCREEN_W + 1.0, VIEW_H + 1.0);
        d.noise(view, &SAND, 20, 11).octaves(2);
        d.tiles(&self.map);
        for claim in &self.claims {
            draw_claim(d, claim, tick);
        }
        for cover in &self.cover {
            d.sprite(cover.kind.sprite(), cover.pos).frame(u32::from(cover.broken())).tag("cover", cover.id);
        }
        for fort in &self.forts {
            let (sprite, flip) = match fort.team {
                Team::Blue => ("fort_blue", false),
                Team::Red => ("fort_red", true),
            };
            d.rect(Rect::centered(fort.pos + vec2(2.0, 3.0), 48.0, 48.0), Color::rgba(40, 24, 16, 90));
            d.sprite(sprite, fort.pos).flip_x(flip).tag("fort", fort.team.index() as u32);
        }
    }
}

/// The unit circle in 16 steps, for the ring round a claim.
const RING: [(f32, f32); 16] = [
    (1.0, 0.0),
    (0.924, 0.383),
    (0.707, 0.707),
    (0.383, 0.924),
    (0.0, 1.0),
    (-0.383, 0.924),
    (-0.707, 0.707),
    (-0.924, 0.383),
    (-1.0, 0.0),
    (-0.924, -0.383),
    (-0.707, -0.707),
    (-0.383, -0.924),
    (0.0, -1.0),
    (0.383, -0.924),
    (0.707, -0.707),
    (0.924, -0.383),
];

/// The radius of the ring drawn round a claim.
pub const CLAIM_RING: f32 = 22.0;

fn draw_claim(d: &mut DrawList, claim: &Claim, tick: u32) {
    let color = match claim.owner {
        None => Color::rgba(244, 240, 228, 150),
        Some(team) => team.color(),
    };
    // The ring turns slowly, so it reads as a place and not a rock.
    let turn = (tick / 20) as usize % 2;
    for (i, (x, y)) in RING.iter().enumerate() {
        if i % 2 == turn {
            let p = claim.pos + vec2(x * CLAIM_RING, y * CLAIM_RING * 0.75);
            d.rect(Rect::new(p.x.floor(), p.y.floor(), 2.0, 1.0), color);
        }
    }
    d.sprite(claim.kind.sprite(), claim.pos).tag("claim", claim.id);
    let frame = match claim.owner {
        None => 0,
        Some(Team::Blue) => 1,
        Some(Team::Red) => 2,
    };
    d.sprite("flag", claim.pos + vec2(9.0, 2.0)).frame(frame).tag("claim", claim.id);
}
