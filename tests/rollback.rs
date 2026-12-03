//! The game under rollback (the engine's A128), with no window and no network.
//!
//! Two clients over the engine's packet link in memory, late and lossy by a
//! seed, each moving its mouse every frame so every guess of the other's input
//! is wrong: both must settle on the world `sim` gives for the inputs they held.
//!
//! And what stepping again costs late in a busy match, which the shipped
//! player does after every late input: `cargo test --release --test rollback
//! -- --ignored --nocapture` plays every side by the computer to the end and,
//! every few frames, times a frame that goes back 8 frames and steps 9, a copy
//! of `World` a step as the engine's `RollbackLink` makes, and the hash of a
//! settled state, which the link sends once a second.

// The one place a clock is read: what the steps cost is the question here.
// The game itself reads none.
#![allow(clippy::disallowed_types)]

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use engine::prelude::*;
use net::{DirectRelay, PacketHub, Rollback, RollbackLink};
use rts::ai::Level;
use rts::modes::Mode;
use rts::{Event, Screen, Tuning, World};

/// The window the shipped player plays a rollback match with.
const WINDOW: u32 = 12;

/// What seat `seat` holds at frame `frame`: its mouse goes round a circle over
/// the view, a new pixel every frame, and now and then it drags a box and
/// gives an order.
fn held(seat: u32, frame: u64) -> Input {
    let turn = frame as f32 * 0.11 + seat as f32 * 2.0;
    let around = Vec2::from_angle(turn) * 70.0;
    let beat = (frame + u64::from(seat) * 37) % 90;
    Input {
        mouse_left: (10..16).contains(&beat),
        mouse_right: beat == 50,
        pointer: Some((240 + around.x as i32, 115 + around.y as i32)),
        ..Input::NONE
    }
}

fn tuning() -> Tuning {
    Tuning { start: "match".into(), ..Tuning::default() }
}

struct Client {
    seat: u32,
    link: RollbackLink<World, DirectRelay<net::MemoryPackets>>,
    settled: Vec<Vec<Input>>,
    again: u64,
    deepest: u64,
}

impl Client {
    fn new(hub: &PacketHub, seat: u32, tuning: &Tuning) -> Client {
        let relay = DirectRelay::new(2, seat, 7, hub.packets(seat));
        Client {
            seat,
            link: RollbackLink::new(Rollback::new(2, seat, 0, WINDOW), relay, World::new(1, tuning.clone())),
            settled: Vec::new(),
            again: 0,
            deepest: 0,
        }
    }

    fn done(&self, end: u64) -> bool {
        self.link.frame() >= end && self.settled.len() as u64 >= end
    }

    /// One display frame, as the player's window does it.
    fn tick(&mut self, end: u64) {
        let mut events = Vec::new();
        let again = self.link.poll(&mut events, &mut self.settled).unwrap();
        self.again += again;
        self.deepest = self.deepest.max(again);
        if self.link.frame() < end {
            let local = held(self.seat, self.link.frame());
            self.link.step(local, &mut events, &mut self.settled);
        }
    }
}

/// The world `sim` gives for a match's settled inputs.
fn sim(settled: &[Vec<Input>], tuning: &Tuning) -> World {
    let mut script = Script::new();
    for inputs in settled {
        script.add(inputs, 1);
    }
    let run = Run::<World>::new(1, tuning.clone(), script);
    let mut runner = run.runner();
    runner.run_to(run.end());
    runner.state().clone()
}

#[test]
fn two_clients_that_guess_wrong_every_frame_end_on_the_world_sim_gives() {
    let end = 600;
    let tuning = tuning();
    // Two to six frames late, 33 to 100 ms, and a tenth of the packets lost.
    let hub = PacketHub::new(2, 11, (2, 6), 100);
    let mut clients = [0, 1].map(|seat| Client::new(&hub, seat, &tuning));
    for _ in 0..end * 4 {
        if clients.iter().all(|client| client.done(end)) {
            break;
        }
        hub.tick();
        for client in &mut clients {
            client.tick(end);
        }
    }
    let [one, two] = &clients;
    assert!(one.done(end) && two.done(end), "the match did not end");
    assert_eq!(one.settled, two.settled);
    let state = sim(&one.settled, &tuning);
    for client in &clients {
        assert_eq!(client.link.rollback().desync(), None);
        assert!(
            *client.link.state() == state,
            "seat {} did not end on the world sim gives",
            client.seat
        );
        assert!(client.again > end, "{} stepped again", client.again);
        assert!(client.deepest >= 4 && client.deepest <= u64::from(WINDOW), "the deepest was {}", client.deepest);
    }
    // Red's computer gave way to seat 1, which played.
    assert!(state.controls[1].played);
}

#[test]
fn when_red_falls_silent_blue_waits_five_seconds_then_plays_on_with_red_holding_nothing() {
    let tuning = tuning();
    let hub = PacketHub::new(2, 11, (2, 6), 0);
    let mut clients = [0, 1].map(|seat| Client::new(&hub, seat, &tuning));
    for _ in 0..300 {
        hub.tick();
        for client in &mut clients {
            client.tick(u64::MAX);
        }
    }
    // Red's link dies without a word, as a machine that sleeps.
    hub.cut_seat(1);
    let [blue, _] = &mut clients;
    let at = blue.link.frame();
    let mut waited = 0;
    for _ in 0..900 {
        hub.tick();
        let before = blue.link.frame();
        blue.tick(u64::MAX);
        if blue.link.frame() == before {
            waited += 1;
        }
    }
    let gone = blue.link.rollback().gone();
    assert_eq!(gone.len(), 1, "{gone:?}");
    assert_eq!(gone[0].0, 1);
    // It stood at its window until red had been silent for the engine's
    // `SILENT_POLLS`, five seconds, and then went on alone.
    assert!((280..=320).contains(&waited), "blue waited {waited} display frames");
    assert!(blue.link.frame() > at + 500, "blue stepped {} frames after the cut", blue.link.frame() - at);
    let world = blue.link.state();
    assert_eq!(world.screen, Screen::Play);
    // Red's computer gave way to seat 1 and does not come back: red stands.
    assert!(world.controls[1].played);
    assert!(!world.ai.sides[1].on);
    assert_eq!(blue.link.rollback().desync(), None);
}

/// The median and the worst of some times, in milliseconds.
fn spread(times: &mut [Duration]) -> (f64, f64) {
    times.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    (ms(times[times.len() / 2]), ms(times[times.len() - 1]))
}

/// How long `work` takes: once, and when that is over `slow`, the fastest of
/// five, so a frame the machine was busy in elsewhere is told from a frame
/// that costs. Both times.
fn timed(slow: Duration, mut work: impl FnMut()) -> (Duration, Duration) {
    let began = Instant::now();
    work();
    let once = began.elapsed();
    if once <= slow {
        return (once, once);
    }
    let fastest = (0..4)
        .map(|_| {
            let began = Instant::now();
            work();
            began.elapsed()
        })
        .min()
        .unwrap_or(once);
    (once, fastest.min(once))
}

/// The state `from` copied, then `steps` steps, each from a copy of the one
/// before, as the engine's `RollbackLink` steps again.
fn step_again(from: &World, steps: u32, people: bool) -> World {
    let none = [Input::NONE; 2];
    let mut events = Vec::new();
    let mut state = from.clone();
    if people {
        // Blue and red are people: their computers do not think.
        state.ai.sides[..2].iter_mut().for_each(|side| side.on = false);
    }
    for _ in 0..steps {
        let mut next = state.clone();
        next.step_players(&none, &mut events);
        state = next;
    }
    state
}

/// Every side played by the computer at `level` in `mode`, to the end or
/// `limit` frames, which makes the armies and buildings of a late match. With
/// `people`, what is timed is stepped with blue's and red's computers off, as
/// in a match of two people, where only green's and yellow's think. Every
/// `every` frames from frame 9 a rollback frame is timed:
/// the state of 8 frames back copied, then 9 steps. A time over a millisecond
/// is taken again and the fastest kept, and so is the plain step's and the
/// hash's. Prints the match and returns its worst rollback frame and hash, as
/// taken again.
fn late_frames(mode: Mode, level: Level, seed: u64, limit: u32, every: u32, people: bool) -> f64 {
    let mut tuning = Tuning { mode, ..tuning() };
    tuning.ai.blue = true;
    tuning.ai.level = level;
    tuning.ai.blue_level = level;
    let think = tuning.ai.think_every;
    let none = [Input::NONE; 2];
    let ms = Duration::from_millis(1);
    let mut world = World::new(seed, tuning);
    let mut back: VecDeque<World> = VecDeque::new();
    let mut events: Vec<Event> = Vec::new();
    // (frame, squads, buildings, a step's time once and again, a rollback frame's, whether a side thought in it)
    let mut frames = Vec::new();
    let (mut single, mut single_raw, mut hashes, mut hashes_raw) = (vec![], vec![], vec![], vec![]);
    let mut frame = 0;
    while world.screen == Screen::Play && frame < limit {
        back.push_back(world.clone());
        if back.len() > 9 {
            back.pop_front();
        }
        let before = back[back.len() - 1].clone();
        let began = Instant::now();
        world.step_players(&none, &mut events);
        let once = began.elapsed();
        events.clear();
        let again = if once > ms { timed(Duration::ZERO, || drop(step_again(&before, 1, people))).1.min(once) } else { once };
        single_raw.push(once);
        single.push(again);
        frame += 1;
        if back.len() == 9 && frame % every == 0 {
            // `back[0]` is the state 8 frames before the one stepped last.
            let mut state = None;
            let (once, again) = timed(ms, || state = Some(step_again(&back[0], 9, people)));
            assert!(
                people || state.as_ref() == Some(&world),
                "stepping again in {mode:?} at frame {frame} gave another world"
            );
            let thought = (frame - 8..=frame).any(|tick| tick % think == 0);
            frames.push((frame, world.squads.len(), world.terrain.buildings.len(), once, again, thought));
        }
        if frame % 60 == 0 {
            let (once, again) = timed(ms, || {
                std::hint::black_box(state_hash(&world));
            });
            hashes_raw.push(once);
            hashes.push(again);
        }
    }
    let busiest = frames.iter().map(|f| f.1).max().unwrap_or(0);
    let most_buildings = frames.iter().map(|f| f.2).max().unwrap_or(0);
    let pick = |late: bool, thinking: bool, again: bool| {
        let mut times: Vec<Duration> = (frames.iter())
            .filter(|f| !late || f.0 > frame / 3)
            .filter(|f| !thinking || f.5)
            .map(|f| if again { f.4 } else { f.3 })
            .collect();
        spread(&mut times)
    };
    let (step_mid, step_worst) = spread(&mut single);
    let (_, step_raw) = spread(&mut single_raw);
    let (all_mid, all_worst) = pick(false, false, true);
    let (_, all_raw) = pick(false, false, false);
    let (late_mid, late_worst) = pick(true, false, true);
    let (think_mid, think_worst) = pick(true, true, true);
    let (hash_mid, hash_worst) = spread(&mut hashes);
    let (_, hash_raw) = spread(&mut hashes_raw);
    let worst = frames.iter().max_by_key(|f| f.4).copied().unwrap_or((0, 0, 0, ms, ms, false));
    let who = if people { "blue and red people" } else { "every side the computer" };
    println!("{mode:?} {level:?} seed {seed}, {who}: {frame} frames, at most {busiest} squads and {most_buildings} buildings");
    println!("  one step {step_mid:.3} ms, at worst {step_worst:.2} ({step_raw:.2} timed once)");
    println!(
        "  rollback frame (back 8, 9 steps), median / worst: all {all_mid:.2} / {all_worst:.2} ({all_raw:.2} timed once), \n         the last two thirds {late_mid:.2} / {late_worst:.2}, those with a side's thought {think_mid:.2} / {think_worst:.2} ms"
    );
    println!(
        "  worst at frame {} with {} squads and {} buildings; the hash once a second {hash_mid:.2} / {hash_worst:.2} ({hash_raw:.2} timed once)",
        worst.0, worst.1, worst.2
    );
    all_worst + hash_worst
}

#[test]
#[ignore]
fn a_late_rollback_frame_costs_less_than_half_a_display_frame() {
    let mut worst: f64 = 0.0;
    let matches = [(Mode::Duel, 1), (Mode::Duel, 2), (Mode::Three, 4), (Mode::Allies, 2), (Mode::Free, 1), (Mode::Teams, 3)];
    for (mode, seed) in matches {
        for people in [false, true] {
            let took = late_frames(mode, Level::Hard, seed, 60 * 60 * 20, 3, people);
            if people {
                worst = worst.max(took);
            }
        }
    }
    println!("the worst rollback frame and a hash together of a match of two people, timed again: {worst:.2} ms of 16.7");
    assert!(worst < 8.0, "a late rollback frame took {worst:.2} ms");
}
