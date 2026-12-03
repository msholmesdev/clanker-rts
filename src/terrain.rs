//! The ground: the map of rock, rail and forts, the cover on it, the claims and
//! the forts. Paths round the rocks, and the cover a man has from a shooter.
//!
//! Rocks are solid cells and never break. Fences and barrels are entities with
//! hit points, which TNT breaks (`tnt`); they do not stop anyone walking. A
//! barricade's pieces, which a side builds (`works`), are cover as they are.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::buildings::{self, Building, LOT, Stage};
use crate::kinds::TEAMS;
use crate::modes::Mode;
use crate::squads::Team;
use crate::view::WORLD_W;

pub const CELL: f32 = 8.0;
/// Where a building's shadow, its silhouette, is drawn from the building: to the
/// bottom right, the light from the top left, the way the mesas' shadows fall.
/// Added after any flip, so red's flipped buildings cast theirs the same way.
pub const SHADOW_AT: Vec2 = vec2(6.0, 5.0);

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
    /// A barricade's piece: the share it cuts, and its hit points.
    pub barricade: f32,
    pub barricade_hp: f32,
}

impl CoverTuning {
    /// The hit points of a whole piece of `kind`.
    pub fn hp(&self, kind: CoverKind) -> f32 {
        match kind {
            CoverKind::FenceH | CoverKind::FenceV => self.fence_hp,
            CoverKind::Barrel => self.barrel_hp,
            CoverKind::BarricadeH | CoverKind::BarricadeV => self.barricade_hp,
        }
    }

    /// The share of a shot's damage a piece of `kind` cuts.
    pub fn cut(&self, kind: CoverKind) -> f32 {
        match kind {
            CoverKind::FenceH | CoverKind::FenceV => self.fence,
            CoverKind::Barrel => self.barrel,
            CoverKind::BarricadeH | CoverKind::BarricadeV => self.barricade,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverKind {
    FenceH,
    FenceV,
    Barrel,
    /// A piece of a barricade a side built (`works`), running east and west,
    /// or north and south. Broken, it is taken away.
    BarricadeH,
    BarricadeV,
}

impl CoverKind {
    pub fn sprite(self) -> &'static str {
        match self {
            CoverKind::FenceH => "fence_h",
            CoverKind::FenceV => "fence_v",
            CoverKind::Barrel => "barrel",
            CoverKind::BarricadeH => "barricade_h",
            CoverKind::BarricadeV => "barricade_v",
        }
    }

    /// Whether a side built it: a barricade's piece, not the map's.
    pub fn barricade(self) -> bool {
        matches!(self, CoverKind::BarricadeH | CoverKind::BarricadeV)
    }

    /// The box that stops a shot, about its middle.
    pub fn size(self) -> (f32, f32) {
        match self {
            CoverKind::FenceH => (8.0, 6.0),
            CoverKind::FenceV => (6.0, 8.0),
            CoverKind::Barrel => (6.0, 7.0),
            CoverKind::BarricadeH => (8.0, 6.0),
            CoverKind::BarricadeV => (6.0, 8.0),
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

    /// Its building's shadow, drawn under it with `Blend::Darker`.
    pub fn shadow(self) -> &'static str {
        match self {
            ClaimKind::Gold => "gold_claim_shadow",
            ClaimKind::Water => "water_tower_shadow",
            ClaimKind::Depot => "depot_shadow",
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

impl Claim {
    /// Whether it is the middle claim, its own twin, which both sides fight
    /// for. Its mine's solid cells have their twins in front of it, under its
    /// tailings (`TAILINGS`), so it is as hard to come at from either side.
    pub fn middle(&self) -> bool {
        crate::view::mirror(self.pos) == self.pos
    }
}

/// The middle claim's heap of tailings, drawn on its claim's middle.
pub const TAILINGS: &str = "tailings";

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

    /// The way out of its gate: toward the middle, right for a fort on the
    /// west half and left for one on the east, whose fort is the west's turned
    /// about the map's middle.
    pub fn out(&self) -> Vec2 {
        if self.pos.x < WORLD_W / 2.0 { vec2(1.0, 0.0) } else { vec2(-1.0, 0.0) }
    }

    /// Whether it is drawn flipped, its gate on its left: on the east half.
    pub fn flipped(&self) -> bool {
        self.out().x < 0.0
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
    /// Each side's alliance, by `Team::index`, from the match's `Mode`: sides
    /// of the same number are friends, the rest foes.
    #[serde(default = "lone")]
    pub alliances: [u8; TEAMS],
}

/// Every side alone.
fn lone() -> [u8; TEAMS] {
    [0, 1, 2, 3]
}

impl Terrain {
    /// The map's spawns made into cover, claims, forts and the forts' lots, then
    /// the claims' lots, ids from `ids`. `fort_N` is the side `mode` gives its
    /// Nth fort. A fort's lot is the side's of the fort nearest it; a claim's
    /// lot is the one nearest it, and the middle claim of Twin Mesas has two,
    /// one on each half, the nearer fort's side's.
    pub fn new(map: Map, ids: &mut Ids, tuning: &CoverTuning, fort_hp: f32, mode: Mode) -> Terrain {
        let mut cover = Vec::new();
        let mut claims = Vec::new();
        let mut forts = Vec::new();
        let mut buildings = Vec::new();
        let mut upgrades = Vec::new();
        let mut lots = Vec::new();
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
                name if name.starts_with("fort_") => {
                    let slot = name["fort_".len()..].parse::<usize>().ok().and_then(|n| n.checked_sub(1));
                    let Some(&team) = slot.and_then(|slot| mode.slots().get(slot)) else {
                        panic!("{}: fort `{name}` at {} has no side in {mode:?}", mode.map(), spawn.cell);
                    };
                    forts.push(Fort { team, pos: corner + vec2(3.0 * CELL, 3.0 * CELL), hp: fort_hp });
                }
                name if buildings::Kind::from_spawn(name).is_some() => {
                    let kind = buildings::Kind::from_spawn(name).unwrap_or(buildings::Kind::Saloon);
                    let pos = corner + vec2(LOT / 2.0, LOT / 2.0);
                    lots.push((kind, pos));
                }
                "upgrade" => upgrades.push(corner + vec2(LOT / 2.0, LOT / 2.0)),
                other => panic!("world.map: spawn `{other}` at {} is no kind the game knows", spawn.cell),
            }
        }
        let nearest = |p: Vec2| {
            let fort = forts.iter().min_by(|a: &&Fort, b: &&Fort| {
                a.pos.distance(p).total_cmp(&b.pos.distance(p)).then(a.team.cmp(&b.team))
            });
            fort.map_or(Team::Blue, |fort| fort.team)
        };
        for (kind, pos) in lots {
            let team = nearest(pos);
            buildings.push(Building {
                id: ids.next_id(),
                team,
                kind,
                pos,
                hp: 0.0,
                stage: Stage::Lot,
                claim: None,
                bought: Vec::new(),
                ammo: 0,
                reload: 0,
            });
        }
        // Each claim's lot is the one nearest it, if one is by it; the middle
        // claim has one on each side's half, that side's.
        for claim in &claims {
            let mut by: Vec<Vec2> = upgrades.iter().copied().filter(|pos| pos.distance(claim.pos) < 2.0 * LOT).collect();
            by.sort_by(|a, b| a.distance(claim.pos).total_cmp(&b.distance(claim.pos)).then(a.x.total_cmp(&b.x)));
            if !claim.middle() {
                by.truncate(1);
            }
            for pos in by {
                let team = nearest(pos);
                let kind = buildings::Kind::Mill;
                buildings.push(Building {
                    id: ids.next_id(),
                    team,
                    kind,
                    pos,
                    hp: 0.0,
                    stage: Stage::Lot,
                    claim: Some(claim.id),
                    bought: Vec::new(),
                    ammo: 0,
                    reload: 0,
                });
            }
        }
        Terrain { map, cover, claims, forts, buildings, alliances: mode.alliances() }
    }

    /// Whether `a` and `b` fight each other: not the same side, nor allies.
    pub fn foes(&self, a: Team, b: Team) -> bool {
        self.alliances[a.index()] != self.alliances[b.index()]
    }

    /// The alliance of `team`.
    pub fn alliance(&self, team: Team) -> u8 {
        self.alliances[team.index()]
    }

    /// The sides of the match, those with a fort, by `Team::index`.
    pub fn teams(&self) -> Vec<Team> {
        Team::ALL.into_iter().filter(|team| self.forts.iter().any(|fort| fort.team == *team)).collect()
    }

    /// Whether `team`'s fort stands: a side whose fort has fallen is out.
    pub fn stands(&self, team: Team) -> bool {
        self.forts.iter().any(|fort| fort.team == team && fort.hp > 0.0)
    }

    /// The forts of `team`'s foes still standing.
    pub fn foe_forts(&self, team: Team) -> impl Iterator<Item = &Fort> {
        self.forts.iter().filter(move |fort| fort.hp > 0.0 && self.foes(fort.team, team))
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
        let Some(way) = self.way(start, goal) else {
            return Vec::new();
        };
        // The cells of the way, then only the corners a straight walk cannot skip.
        let mut cells: Vec<Vec2> = way.iter().map(|cell| self.map.cell_rect(*cell).center()).collect();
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

    /// The cells from `start` to `goal`, `start` left out: the walk down the
    /// engine's distance field from `goal` (`Map::distance_field` with the open
    /// kinds and `Neighbors::Eight`, then `DistanceField::step_from` from
    /// `start`), cell for cell, without a field over the whole map. None where
    /// the field gives `start` no distance.
    ///
    /// An A* search from `goal` toward `start`, by the steps of the field, with
    /// the Chebyshev distance to `start` as its guess, which never says more
    /// than the steps left and changes by at most one a step. It goes on until
    /// every cell whose steps from `goal` and guess come to no more than
    /// `start`'s steps is settled, which holds every cell of every shortest way
    /// and so every cell the walk asks about; a cell not settled is not one
    /// step nearer. A path across the map settles a fifth of the cells.
    pub fn way(&self, start: Cell, goal: Cell) -> Option<Vec<Cell>> {
        let (width, height) = (self.map.width() as i64, self.map.height() as i64);
        let on = |col: i64, row: i64| (0..width).contains(&col) && (0..height).contains(&row);
        let index = |col: i64, row: i64| (row * width + col) as usize;
        let open = |col: i64, row: i64| on(col, row) && !self.map.is_solid(Cell::new(col as u32, row as u32));
        if !on(i64::from(start.col), i64::from(start.row)) || !on(i64::from(goal.col), i64::from(goal.row)) {
            return None;
        }
        // The field's steps from a cell, in its order: the sides up, left,
        // right, down, then the corners up-left, up-right, down-left,
        // down-right, a corner only with both cells beside it open.
        const STEPS: [(i64, i64); 8] = [(0, -1), (-1, 0), (1, 0), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        let steps = |col: i64, row: i64| {
            STEPS.into_iter().map(move |(dc, dr)| (col + dc, row + dr, dc, dr)).filter(move |&(c, r, dc, dr)| {
                on(c, r) && (dc == 0 || dr == 0 || open(col + dc, row) && open(col, row + dr))
            })
        };
        let guess = |col: i64, row: i64| {
            (col - i64::from(start.col)).abs().max((row - i64::from(start.row)).abs()) as usize
        };
        let cells = (width * height) as usize;
        let mut steps_to = vec![u32::MAX; cells];
        let mut settled = vec![false; cells];
        // Cells by their steps and guess together, each a bucket.
        let mut buckets: Vec<Vec<(i64, i64)>> = Vec::new();
        let (gc, gr) = (i64::from(goal.col), i64::from(goal.row));
        steps_to[index(gc, gr)] = 0;
        buckets.resize(guess(gc, gr) + 1, Vec::new());
        buckets[guess(gc, gr)].push((gc, gr));
        let mut bound: Option<usize> = None;
        let mut f = 0;
        while f < buckets.len() && bound.is_none_or(|bound| f <= bound) {
            while let Some((col, row)) = buckets[f].pop() {
                let at = index(col, row);
                let g = steps_to[at];
                if settled[at] || g as usize + guess(col, row) != f {
                    continue;
                }
                settled[at] = true;
                if (col, row) == (i64::from(start.col), i64::from(start.row)) {
                    bound = Some(f);
                }
                for (c, r, _, _) in steps(col, row) {
                    let next = index(c, r);
                    if open(c, r) && g + 1 < steps_to[next] {
                        steps_to[next] = g + 1;
                        let nf = (g + 1) as usize + guess(c, r);
                        if buckets.len() <= nf {
                            buckets.resize(nf + 1, Vec::new());
                        }
                        buckets[nf].push((c, r));
                    }
                }
            }
            f += 1;
        }
        bound?;
        let mut way = Vec::new();
        let (mut col, mut row) = (i64::from(start.col), i64::from(start.row));
        let mut left = steps_to[index(col, row)];
        while left > 0 {
            let (c, r, _, _) = steps(col, row)
                .find(|&(c, r, _, _)| settled[index(c, r)] && steps_to[index(c, r)] == left - 1)
                .expect("a settled cell one step nearer, on a shortest way");
            way.push(Cell::new(c as u32, r as u32));
            (col, row, left) = (c, r, left - 1);
        }
        Some(way)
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
                    best = best.max(tuning.cut(cover.kind));
                }
            }
            s += 2.0;
        }
        best
    }

    /// The ground of the map's `ground` lines, with the mesas' faces and
    /// shadows, its rails, trees and scatter, then the cover, the shadows of the
    /// forts, buildings and claims, and the forts and their buildings from the
    /// back, each fort drawn by what is left of its `fort_hp`. The claims are
    /// `economy`'s.
    pub fn draw(&self, d: &mut DrawList, tick: u32, fort_hp: f32, tuning: &crate::Tuning) {
        d.tiles(&self.map);
        for cover in &self.cover {
            d.sprite(cover.kind.sprite(), cover.pos).frame(u32::from(cover.broken())).tag("cover", cover.id);
        }
        // Every shadow in one run of `Blend::Darker` (the engine's rule 25): each
        // darkens the ground one step of its ramp, and two that overlap darken it
        // once.
        for fort in &self.forts {
            d.sprite("fort_shadow", fort.pos + SHADOW_AT)
                .frame(fort_frame(fort.hp, fort_hp))
                .flip_x(fort.flipped())
                .blend(Blend::Darker)
                .tag("shadow", fort.team.index() as u32);
        }
        for building in &self.buildings {
            buildings::draw_shadow(d, building);
        }
        for claim in &self.claims {
            d.sprite(claim.kind.shadow(), claim.pos + SHADOW_AT).blend(Blend::Darker).tag("shadow", claim.id);
            if claim.middle() {
                d.sprite("tailings_shadow", claim.pos + SHADOW_AT).blend(Blend::Darker).tag("shadow", claim.id);
            }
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

/// An offset from fort `a` turned for fort `b`, its twin: across when their
/// gates face apart, and up and down when they are on different halves of the
/// map, top and bottom. In a duel it is the point twin, both turned.
pub fn twin_offset(a: &Fort, b: &Fort, offset: Vec2) -> Vec2 {
    let low = |fort: &Fort| fort.pos.y < crate::view::WORLD_H / 2.0;
    let y = if low(a) == low(b) { 1.0 } else { -1.0 };
    vec2(offset.x * a.out().x * b.out().x, offset.y * y)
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
    const SPRITES: [&str; TEAMS] = ["fort_blue", "fort_red", "fort_green", "fort_yellow"];
    let (sprite, flip) = (SPRITES[fort.team.index()], fort.flipped());
    let frame = fort_frame(fort.hp, full);
    let id = fort.team.index() as u32;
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
