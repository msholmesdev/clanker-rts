//! The ground: the map of rock, rail and forts, the cover on it, the claims and
//! the forts. Paths round the rocks, and the cover a man has from a shooter.
//!
//! Rocks are solid cells and never break. Fences and barrels are entities with
//! hit points, which TNT breaks (`tnt`); they do not stop anyone walking.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::buildings::{self, Building, BuildingsTuning, LOT, Stage};
use crate::squads::Team;
use crate::view::{SCREEN_W, VIEW_H, WORLD_W};

pub const CELL: f32 = 8.0;
/// The ground's sand, dark to light, under the map's tiles.
const SAND: [Color; 6] = [
    Color::hex(0x9e7046),
    Color::hex(0xa77a4c),
    Color::hex(0xb08352),
    Color::hex(0xb98b58),
    Color::hex(0xc2945f),
    Color::hex(0xca9d66),
];
/// Wide patches over the sand, multiplied: redder hardpan and paler drifts.
const PATCHES: [Color; 5] = [
    Color::rgb(222, 196, 184),
    Color::rgb(238, 222, 212),
    Color::WHITE,
    Color::WHITE,
    Color::rgb(255, 250, 236),
];
/// What a shadow multiplies the ground by: darker, toward purple.
pub const SHADOW: Color = Color::rgb(168, 140, 156);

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

    /// How far `p` is from its box.
    pub fn distance_to(&self, p: Vec2) -> f32 {
        let r = self.rect();
        vec2(p.x.clamp(r.x, r.right()), p.y.clamp(r.y, r.bottom())).distance(p)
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

    /// Where its flag's foot goes, from the claim's middle: on its building,
    /// as `scripts/make_buildings.py` says.
    pub fn flag(self) -> Vec2 {
        match self {
            ClaimKind::Gold => vec2(7.0, -31.0),
            ClaimKind::Water => vec2(1.0, -49.0),
            ClaimKind::Depot => vec2(-12.0, -32.0),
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
    /// The side taking it, and the steps it has held it alone toward taking it.
    pub taker: Option<Team>,
    pub progress: u32,
    /// Steps its holder has held it since it took it.
    #[serde(default)]
    pub held: u32,
}

/// The side of a fort, in pixels: its 6×6 cells.
pub const FORT_SIZE: f32 = 48.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fort {
    pub team: Team,
    /// The middle of its 6×6 cells.
    pub pos: Vec2,
    /// At 0 it has fallen, and the match is over.
    pub hp: f32,
}

impl Fort {
    /// Its walls.
    pub fn rect(&self) -> Rect {
        Rect::centered(self.pos, FORT_SIZE, FORT_SIZE)
    }

    /// The point of its walls nearest `p`.
    pub fn nearest(&self, p: Vec2) -> Vec2 {
        let r = self.rect();
        vec2(p.x.clamp(r.x, r.right()), p.y.clamp(r.y, r.bottom()))
    }

    /// How far `p` is from its walls.
    pub fn distance_to(&self, p: Vec2) -> f32 {
        self.nearest(p).distance(p)
    }

    /// `damage` off its hit points, held at 0. Whether this was the blow that
    /// felled it.
    pub fn hurt(&mut self, damage: f32) -> bool {
        if self.hp <= 0.0 {
            return false;
        }
        self.hp = (self.hp - damage).max(0.0);
        self.hp <= 0.0
    }

    /// Where a squad from `p` goes to besiege it: a little out from the wall
    /// nearest `p`.
    pub fn approach(&self, p: Vec2) -> Vec2 {
        let wall = self.nearest(p);
        let out = (wall - self.pos).normalized();
        wall + out * 12.0
    }

    /// The way out of its gate: right for blue's, left for red's, whose fort is
    /// blue's turned about the map's middle.
    pub fn out(&self) -> Vec2 {
        match self.team {
            Team::Blue => vec2(1.0, 0.0),
            Team::Red => vec2(-1.0, 0.0),
        }
    }

    /// The open ground just outside its gate.
    pub fn gate(&self) -> Vec2 {
        self.pos + self.out() * (FORT_SIZE / 2.0 + 14.0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Terrain {
    pub map: Map,
    pub cover: Vec<Cover>,
    pub claims: Vec<Claim>,
    pub forts: Vec<Fort>,
    /// The lots by the forts and what stands on them, by id.
    #[serde(default)]
    pub buildings: Vec<Building>,
}

impl Terrain {
    /// The map's spawns made into cover, claims, forts and the forts' lots, then
    /// the claims' lots, ids from `ids`. A fort's lot is its side's by the half
    /// of the map it is on; a claim's lot is the one nearest it, but the middle
    /// claim has none.
    pub fn new(map: Map, ids: &mut Ids, tuning: &CoverTuning, fort_hp: f32) -> Terrain {
        let mut cover = Vec::new();
        let mut claims = Vec::new();
        let mut forts = Vec::new();
        let mut buildings = Vec::new();
        let mut upgrades = Vec::new();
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
                    claims.push(Claim { id: ids.next_id(), kind, pos, owner: None, taker: None, progress: 0, held: 0 });
                }
                "fort_blue" | "fort_red" => {
                    let team = if spawn.name == "fort_blue" { Team::Blue } else { Team::Red };
                    forts.push(Fort { team, pos: corner + vec2(3.0 * CELL, 3.0 * CELL), hp: fort_hp });
                }
                name if buildings::Kind::from_spawn(name).is_some() => {
                    let kind = buildings::Kind::from_spawn(name).unwrap_or(buildings::Kind::Saloon);
                    let pos = corner + vec2(LOT / 2.0, LOT / 2.0);
                    let team = if pos.x < WORLD_W / 2.0 { Team::Blue } else { Team::Red };
                    buildings.push(Building { id: ids.next_id(), team, kind, pos, hp: 0.0, stage: Stage::Lot, claim: None });
                }
                "upgrade" => upgrades.push(corner + vec2(LOT / 2.0, LOT / 2.0)),
                other => panic!("world.map: spawn `{other}` at {} is no kind the game knows", spawn.cell),
            }
        }
        // Each claim's lot is the one nearest it, if one is by it.
        for claim in &claims {
            let nearest = upgrades.iter().copied().min_by(|a, b| a.distance(claim.pos).total_cmp(&b.distance(claim.pos)));
            let Some(pos) = nearest.filter(|pos| pos.distance(claim.pos) < 2.0 * LOT) else { continue };
            let (team, kind) = (Team::Blue, buildings::Kind::Mill);
            buildings.push(Building { id: ids.next_id(), team, kind, pos, hp: 0.0, stage: Stage::Lot, claim: Some(claim.id) });
        }
        Terrain { map, cover, claims, forts, buildings }
    }

    pub fn fort(&self, team: Team) -> &Fort {
        match self.forts.iter().find(|fort| fort.team == team) {
            Some(fort) => fort,
            None => panic!("the map has no fort of {team:?}"),
        }
    }

    /// Whether a point is on the map and not in rock, a fort, a lot or anything
    /// else solid.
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

    /// The ground, the rocks and rails, then the cover, and the forts and their
    /// buildings from the back, each fort drawn by what is left of its
    /// `fort_hp`. The claims are `economy`'s.
    pub fn draw(&self, d: &mut DrawList, camera: Vec2, tick: u32, fort_hp: f32, tuning: &BuildingsTuning) {
        let view = Rect::new(camera.x.floor(), camera.y.floor(), SCREEN_W + 1.0, VIEW_H + 1.0);
        d.noise(view, &SAND, 24, 11).octaves(3);
        d.noise(view, &PATCHES, 96, 12).octaves(2).blend(Blend::Multiply);
        d.tiles(&self.map);
        self.draw_shadows(d, view);
        for cover in &self.cover {
            d.sprite(cover.kind.sprite(), cover.pos).frame(u32::from(cover.broken())).tag("cover", cover.id);
        }
        // By the foot of each, so what is nearer the bottom is in front.
        let mut stand: Vec<(f32, Option<&Fort>, Option<&Building>)> =
            self.forts.iter().map(|fort| (fort.rect().bottom(), Some(fort), None)).collect();
        stand.extend(self.buildings.iter().map(|building| (building.rect().bottom(), None, Some(building))));
        stand.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, fort, building) in stand {
            if let Some(fort) = fort {
                draw_fort(d, fort, tick, fort_hp);
            }
            if let Some(building) = building {
                buildings::draw(d, building, tick, tuning);
            }
        }
    }
}

impl Terrain {
    /// The shadows the mesas cast, the light from the top left: on a grid of
    /// half cells, each half cell of open ground below or to the right of rock
    /// or a cliff face's foot is darkened, a run of them at a time.
    fn draw_shadows(&self, d: &mut DrawList, view: Rect) {
        const HALF: f32 = CELL / 2.0;
        let rock = |c: i64, r: i64| {
            c >= 0 && r >= 0 && self.map.kind(Cell { col: c as u32, row: r as u32 }) == Some("rock")
        };
        // Rock, or the foot of a cliff face hanging into the cell below.
        let high = |x: i64, y: i64| {
            let (c, r) = (x.div_euclid(2), y.div_euclid(2));
            rock(c, r) || (y.rem_euclid(2) == 0 && rock(c, r - 1))
        };
        let x0 = (view.x / HALF).floor() as i64;
        let y0 = (view.y / HALF).floor() as i64;
        let (nx, ny) = ((view.w / HALF).ceil() as i64 + 1, (view.h / HALF).ceil() as i64 + 1);
        for y in y0..y0 + ny {
            let mut run: Option<i64> = None;
            for x in x0..=x0 + nx {
                let dark = x < x0 + nx && !high(x, y) && (high(x - 1, y - 1) || high(x, y - 1) || high(x - 1, y));
                match (dark, run) {
                    (true, None) => run = Some(x),
                    (false, Some(start)) => {
                        let rect = Rect::new(start as f32 * HALF, y as f32 * HALF, (x - start) as f32 * HALF, HALF);
                        d.rect(rect, SHADOW).blend(Blend::Multiply).tag("shadow", 0);
                        run = None;
                    }
                    _ => {}
                }
            }
        }
    }
}

/// The frame of a fort with `hp` of `full` left: 0 whole, 1 and 2 broken, 3
/// fallen.
pub fn fort_frame(hp: f32, full: f32) -> u32 {
    if hp <= 0.0 {
        3
    } else if hp > full * 2.0 / 3.0 {
        0
    } else if hp > full / 3.0 {
        1
    } else {
        2
    }
}

/// A flame at `at`, the `i`th of its place, flickering, `low` pixels shorter.
fn flame(d: &mut DrawList, at: Vec2, tick: u32, i: usize, low: f32, id: u32) {
    let flicker = ((tick / 5) as usize + i) % 3;
    let tall = [4.0, 5.0, 3.0][flicker] - low;
    d.rect(Rect::new(at.x.floor() - 1.0, at.y.floor() - tall, 3.0, tall), Color::hex(0xd03828)).tag("fire", id);
    d.rect(Rect::new(at.x.floor(), at.y.floor() - tall + 1.0, 1.0, tall - 1.0), Color::hex(0xffa040)).tag("fire", id);
}

/// A flame at `at`, the `i`th of its place.
pub fn draw_flame(d: &mut DrawList, at: Vec2, tick: u32, i: usize, id: u32) {
    flame(d, at, tick, i, 0.0, id);
}

/// Smoke rising from `at`, the `i`th of its place: a puff at a time, or from
/// a ruin three, higher and slower.
pub fn draw_smoke(d: &mut DrawList, at: Vec2, tick: u32, i: usize, ruin: bool, id: u32) {
    let (life, puffs) = if ruin { (180, 3) } else { (90, 1) };
    for puff in 0..puffs {
        let rise = ((tick + i as u32 * 23 + puff * life / puffs) % life) as f32;
        let t = rise / life as f32;
        let smoke = at + vec2(rise * 0.12, -4.0 - rise * 0.3);
        let alpha = (150.0 * (1.0 - t)) as u8;
        d.circle(smoke, 2.0 + 4.0 * t, Color::rgba(60, 56, 64, alpha)).tag("smoke", id);
    }
}

/// Where a fort burns, from its middle, in its own frame (blue's way round).
const FIRES: [(f32, f32); 5] = [(-19.0, -20.0), (6.0, -6.0), (19.0, 18.0), (-8.0, 4.0), (-19.0, 17.0)];

fn draw_fort(d: &mut DrawList, fort: &Fort, tick: u32, full: f32) {
    let (sprite, flip) = match fort.team {
        Team::Blue => ("fort_blue", false),
        Team::Red => ("fort_red", true),
    };
    let frame = fort_frame(fort.hp, full);
    let id = fort.team.index() as u32;
    // Its shadow, to the right and below, the light from the top left.
    let side = if flip { -1.0 } else { 1.0 };
    d.rect(Rect::centered(fort.pos + vec2(5.0 * side, 6.0), FORT_SIZE + 12.0, FORT_SIZE + 12.0), SHADOW)
        .blend(Blend::Multiply)
        .tag("shadow", id);
    d.sprite(sprite, fort.pos).frame(frame).flip_x(flip).tag("fort", id);
    // Fires, more as it breaks, flickering, and their smoke rising; the ruin
    // smoulders, a few embers under smoke from every spot, higher and slower.
    let fires = [0, 2, 4, 3][frame as usize];
    let smokes = [0, 2, 4, 5][frame as usize];
    for (i, (x, y)) in FIRES.iter().take(smokes).enumerate() {
        let x = if flip { -x } else { *x };
        let at = fort.pos + vec2(x, *y);
        if i < fires {
            let low = if frame == 3 { 2.0 } else { 0.0 };
            flame(d, at, tick, i, low, id);
        }
        draw_smoke(d, at, tick, i, frame == 3, id);
    }
    // Its hit points, once it is hurt.
    if fort.hp > 0.0 && fort.hp < full {
        let x = (fort.pos.x - 20.0).floor();
        let y = (fort.pos.y - FORT_SIZE / 2.0 - 5.0).floor();
        let w = (40.0 * fort.hp / full).ceil().max(1.0);
        d.rect(Rect::new(x - 1.0, y - 1.0, 42.0, 4.0), Color::hex(0x1a1c2c)).tag("fort_bar", id);
        d.rect(Rect::new(x, y, w, 2.0), fort.team.color()).tag("fort_bar", id);
    }
}
