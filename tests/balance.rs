//! Balance: duels of each kind against each other at about the same money, and
//! self-play over many seeds. The tables are measurements, printed by
//! `cargo test --release --test balance -- --ignored --nocapture`; the tests
//! that are not ignored assert what the tuning is meant to hold.

mod common;

use engine::prelude::*;
use rts::ai::{self, Level};
use rts::squads::{Kind, Order, Team};
use rts::{Event, Screen, Tuning, World};

/// The money each side of a duel spends, about.
const BUDGET: u32 = 600;

/// A duel in the open of the skirmish: `budget` of `a` for blue to the west,
/// of `b` for red 160 to the east, each side sent at the nearest enemy every
/// half second until one is gone or `limit` steps. Blue's and red's worth left,
/// and what each began with.
fn duel(tuning: &Tuning, a: Kind, b: Kind, seed: u64, budget: u32) -> ([f32; 2], [f32; 2]) {
    let mut world = World::new(seed, Tuning { start: "skirmish".into(), ..tuning.clone() });
    world.squads.clear();
    let middle = vec2(568.0, 728.0);
    for (team, kind, x) in [(Team::Blue, a, -80.0), (Team::Red, b, 80.0)] {
        let cost = world.tuning.squads.of(kind).cost;
        let n = (budget as f32 / cost as f32).round().max(1.0) as usize;
        for i in 0..n {
            let y = (i as f32 - (n - 1) as f32 / 2.0) * 22.0;
            let at = world.terrain.nearest_open(middle + vec2(x, y));
            world.spawn(team, kind, at);
        }
    }
    let begun = [ai::army(&world, Team::Blue), ai::army(&world, Team::Red)];
    for n in 0..9000u32 {
        if world.squads_of(Team::Blue).next().is_none() || world.squads_of(Team::Red).next().is_none() {
            break;
        }
        if n % 30 == 0 {
            charge(&mut world);
        }
        common::step(&mut world, Input::NONE);
    }
    ([ai::army(&world, Team::Blue), ai::army(&world, Team::Red)], begun)
}

/// Each squad with no target and no order attacks the nearest enemy squad.
fn charge(world: &mut World) {
    let plan: Vec<(u32, u32)> = world
        .squads
        .iter()
        .filter(|squad| squad.target.is_none())
        .filter_map(|squad| {
            world
                .squads_of(squad.team.other())
                .map(|foe| (foe.distance_to(squad.pos), foe.id))
                .min_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)))
                .map(|(_, foe)| (squad.id, foe))
        })
        .collect();
    for (id, foe) in plan {
        if let Some(squad) = world.squads.iter_mut().find(|squad| squad.id == id)
            && squad.orders.first() != Some(&Order::Attack { squad: foe })
        {
            squad.order(Order::Attack { squad: foe }, false);
        }
    }
}

/// Blue's margin after `a` against `b`, on the mean over a few seeds: the
/// share of its worth blue has left less the share red has, 1 a win with no
/// loss, -1 a loss that cost red nothing, 0 even. Shares of what each began
/// with, so a few dollars more on one side count for little.
fn edge(tuning: &Tuning, a: Kind, b: Kind, seeds: u64) -> f32 {
    let mut sum = 0.0;
    for seed in 1..=seeds {
        let (left, begun) = duel(tuning, a, b, seed, BUDGET);
        sum += left[0].max(0.0) / begun[0] - left[1].max(0.0) / begun[1];
    }
    sum / seeds as f32
}

/// The table of margins, blue's kind a row and red's a column, and each
/// kind's mean over both sides of every pairing but its own.
fn table(tuning: &Tuning, seeds: u64) -> String {
    let mut m = [[0.0f32; 5]; 5];
    for (i, a) in Kind::ARMED.iter().enumerate() {
        for (j, b) in Kind::ARMED.iter().enumerate() {
            m[i][j] = edge(tuning, *a, *b, seeds);
        }
    }
    let mut out = format!("margin, {BUDGET} a side, {seeds} seeds: blue a row, red a column; mean\n{:>11}", "");
    for b in Kind::ARMED {
        out += &format!("{:>11}", b.name());
    }
    out += "\n";
    for (i, a) in Kind::ARMED.iter().enumerate() {
        out += &format!("{:>11}", a.name());
        for margin in m[i] {
            out += &format!("{margin:>11.2}");
        }
        let mean: f32 = (0..5).filter(|j| *j != i).map(|j| (m[i][j] - m[j][i]) / 2.0).sum::<f32>() / 4.0;
        out += &format!("{mean:>8.2}\n");
    }
    out
}

/// The tuning with the assignments of `BALANCE_SET`, `key=value` apart by
/// spaces, as `--set` takes them, to try numbers before writing them down.
#[allow(clippy::disallowed_methods)]
fn trial_tuning() -> Tuning {
    let mut tuning = Tuning::default();
    for assignment in std::env::var("BALANCE_SET").unwrap_or_default().split_whitespace() {
        tuning = set_tuning_field(&tuning, assignment).unwrap_or_else(|e| panic!("{assignment}: {e:?}"));
    }
    tuning
}

/// Blue's margin with `a` against `b`, less its margin with `b` against `a`,
/// halved: `a`'s edge with the sides' odds taken out.
fn both_ways(tuning: &Tuning, a: Kind, b: Kind, seeds: u64) -> f32 {
    (edge(tuning, a, b, seeds) - edge(tuning, b, a, seeds)) / 2.0
}

#[test]
fn every_kind_beats_one_kind_and_loses_to_another_at_the_same_money() {
    let tuning = Tuning::default();
    // Each kind and its prey, so each kind is also a counter.
    let pairs = [
        (Kind::Pistolero, Kind::Dynamiter),
        (Kind::Rifleman, Kind::Dynamiter),
        (Kind::Dynamiter, Kind::Gatling),
        (Kind::Gunner, Kind::Pistolero),
        (Kind::Gatling, Kind::Rifleman),
    ];
    for (a, b) in pairs {
        let margin = both_ways(&tuning, a, b, 2);
        assert!(margin > 0.1, "{a:?} against {b:?} at {BUDGET} a side: margin {margin:.2}");
    }
}

#[test]
#[ignore]
fn duel_table() {
    print!("{}", table(&trial_tuning(), 6));
}

/// What a self-play match came to.
struct Outcome {
    winner: Option<Team>,
    frames: u32,
    /// By team: squads raised, squads lost, claims taken, buildings begun
    /// and burnt, the money spent on buildings, claims' upgrades begun, and
    /// shops' upgrades bought.
    raised: [usize; 2],
    lost: [usize; 2],
    taken: [usize; 2],
    built: [usize; 2],
    burnt: [usize; 2],
    spent: [u32; 2],
    upgrades: [usize; 2],
    bought: [usize; 2],
}

fn self_play(seed: u64, tuning: &Tuning, limit: u32) -> Outcome {
    let mut tuning = Tuning { start: "match".into(), ..tuning.clone() };
    tuning.ai.blue = true;
    let mut world = World::new(seed, tuning);
    let mut out = Outcome {
        winner: None,
        frames: 0,
        raised: [0; 2],
        lost: [0; 2],
        taken: [0; 2],
        built: [0; 2],
        burnt: [0; 2],
        spent: [0; 2],
        upgrades: [0; 2],
        bought: [0; 2],
    };
    while world.screen == Screen::Play && out.frames < limit {
        for event in common::step(&mut world, Input::NONE) {
            match event {
                Event::Recruited { team, .. } => out.raised[team.index()] += 1,
                Event::SquadLost { team, .. } => out.lost[team.index()] += 1,
                Event::ClaimTaken { team, .. } => out.taken[team.index()] += 1,
                Event::BuildStarted { team, kind, .. } => {
                    out.built[team.index()] += 1;
                    out.upgrades[team.index()] += usize::from(kind.on_claim());
                    out.spent[team.index()] += world.tuning.buildings.cost(kind);
                }
                Event::BuildingLost { team, .. } => out.burnt[team.index()] += 1,
                Event::Bought { team, .. } => out.bought[team.index()] += 1,
                _ => {}
            }
        }
        out.frames += 1;
    }
    out.winner = match world.screen {
        Screen::Won => Some(Team::Blue),
        Screen::Lost => Some(Team::Red),
        _ => None,
    };
    out
}

#[test]
#[ignore]
fn self_play_table() {
    let tuning = trial_tuning();
    let mut wins = [0; 2];
    let mut frames = Vec::new();
    // `BALANCE_SEEDS=N` plays seeds 1 to N; 20 by default.
    #[allow(clippy::disallowed_methods)]
    let seeds: u64 = std::env::var("BALANCE_SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(20);
    for seed in 1..=seeds {
        let o = self_play(seed, &tuning, 40_000);
        if let Some(team) = o.winner {
            wins[team.index()] += 1;
            frames.push(o.frames);
        }
        println!(
            "seed {seed:>2}: {:>5} frames, winner {:<4}  raised {:>2}/{:<2} lost {:>2}/{:<2} claims {:>2}/{:<2} built {}/{} burnt {}/{} on buildings ${}/${} upgrades {}/{} shop {}/{}",
            o.frames,
            o.winner.map_or("none", |t| if t == Team::Blue { "blue" } else { "red" }),
            o.raised[0],
            o.raised[1],
            o.lost[0],
            o.lost[1],
            o.taken[0],
            o.taken[1],
            o.built[0],
            o.built[1],
            o.burnt[0],
            o.burnt[1],
            o.spent[0],
            o.spent[1],
            o.upgrades[0],
            o.upgrades[1],
            o.bought[0],
            o.bought[1],
        );
    }
    frames.sort_unstable();
    let median = frames.get(frames.len() / 2).copied().unwrap_or(0);
    println!("blue {} red {}, median {median} frames", wins[0], wins[1]);
}


/// `a` against `b` over the seeds 1 to `seeds`, each seed played twice, `a`
/// as blue and then as red, so the map's lean to blue counts for neither:
/// `a`'s wins, `b`'s, and the matches with no winner in 40000 frames. A seed
/// a thread: the matches do not touch each other.
#[allow(clippy::disallowed_methods, clippy::disallowed_types)]
fn versus(tuning: &Tuning, a: Level, b: Level, seeds: u64) -> [u32; 3] {
    let play = |seed: u64| {
        let mut score = [0; 3];
        for (blue, red) in [(a, b), (b, a)] {
            let mut tuning = tuning.clone();
            tuning.ai.blue_level = blue;
            tuning.ai.level = red;
            // With `a` against itself, blue's wins, then red's.
            let slot = match self_play(seed, &tuning, 40_000).winner {
                None => 2,
                Some(team) if a == b => team.index(),
                Some(team) => usize::from((if team == Team::Blue { blue } else { red }) != a),
            };
            score[slot] += 1;
        }
        score
    };
    let mut total = [0; 3];
    std::thread::scope(|scope| {
        let games: Vec<_> = (1..=seeds).map(|seed| scope.spawn(move || play(seed))).collect();
        for game in games {
            let score = game.join().expect("a match panicked");
            for (sum, n) in total.iter_mut().zip(score) {
                *sum += n;
            }
        }
    });
    total
}

/// The pairs of `BALANCE_LEVELS`, as `hard:normal normal:easy`, or every pair.
#[allow(clippy::disallowed_methods)]
fn level_pairs() -> Vec<(Level, Level)> {
    let level = |name: &str| match name {
        "easy" => Level::Easy,
        "normal" => Level::Normal,
        "hard" => Level::Hard,
        other => panic!("no level `{other}`"),
    };
    match std::env::var("BALANCE_LEVELS") {
        Ok(pairs) => pairs
            .split_whitespace()
            .map(|pair| pair.split_once(':').map_or_else(|| panic!("`{pair}` is not a:b"), |(a, b)| (level(a), level(b))))
            .collect(),
        Err(_) => vec![(Level::Hard, Level::Normal), (Level::Normal, Level::Easy), (Level::Hard, Level::Easy)],
    }
}

/// Each level against the next: `BALANCE_SEEDS=N` seeds, each twice, a side each.
#[test]
#[ignore]
fn levels_table() {
    let tuning = trial_tuning();
    #[allow(clippy::disallowed_methods)]
    let seeds: u64 = std::env::var("BALANCE_SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(20);
    for (a, b) in level_pairs() {
        let [won, lost, none] = versus(&tuning, a, b, seeds);
        println!("{a:?} against {b:?}, {} matches: {won} to {lost}, {none} with no winner", 2 * seeds);
    }
}

/// A self-play match every ten seconds: `BALANCE_SEED=N`, the levels the
/// tuning's. Each side's army's worth, its squads by job (claim, defend,
/// muster, attack, none), its claims, its money and its fort.
#[test]
#[ignore]
fn match_log() {
    #[allow(clippy::disallowed_methods)]
    let seed: u64 = std::env::var("BALANCE_SEED").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    let mut tuning = Tuning { start: "match".into(), ..trial_tuning() };
    tuning.ai.blue = true;
    let mut world = World::new(seed, tuning);
    let mut lost = [0; 2];
    for frame in 0..40_000u32 {
        if world.screen != Screen::Play {
            println!("frame {frame}: {:?}", world.screen);
            break;
        }
        for event in common::step(&mut world, Input::NONE) {
            if let Event::SquadLost { team, .. } = event {
                lost[team.index()] += 1;
            }
        }
        if frame % 600 != 0 {
            continue;
        }
        let mut line = format!("{:>3}s", frame / 60);
        for team in [Team::Blue, Team::Red] {
            let side = world.ai.side(team);
            let count = |f: fn(&ai::Job) -> bool| side.duties.iter().filter(|duty| f(&duty.job)).count();
            let squads = world.squads_of(team).count();
            let jobs = [
                count(|job| matches!(job, ai::Job::Claim { .. })),
                count(|job| matches!(job, ai::Job::Defend { .. })),
                count(|job| matches!(job, ai::Job::Muster)),
                count(|job| matches!(job, ai::Job::Attack)),
            ];
            let kinds: String = Kind::ARMED
                .iter()
                .map(|kind| world.squads_of(team).filter(|squad| squad.kind == *kind).count().to_string())
                .collect::<Vec<_>>()
                .join("/");
            line += &format!(
                " | {:>5.0} {kinds} c{} d{} m{} a{} -{} claims {} ${:<4} fort {:>3.0} lost {:>2}",
                ai::army(&world, team),
                jobs[0],
                jobs[1],
                jobs[2],
                jobs[3],
                squads - jobs.iter().sum::<usize>(),
                world.terrain.claims.iter().filter(|claim| claim.owner == Some(team)).count(),
                world.economy.money(team),
                world.terrain.fort(team).hp,
                lost[team.index()],
            );
        }
        println!("{line}");
    }
}
