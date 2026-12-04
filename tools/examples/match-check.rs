//! A real match of Claim Jumpers by rollback over iroh, on this machine (the
//! engine's A128, A137): two shipped players, each the `play::Player` the
//! shipped game runs, go through the front on a local SpacetimeDB server, as
//! the engine's `player-check -- --direct` does with its duel toy.
//!
//! The host hosts and the guest joins; the host starts the title, and both box
//! their squads and order them about while their mice move every frame, so
//! every guess of the other's input is wrong; the two must come to one hash.
//! Then Esc on the host pauses both, the guest's Resume goes on, the guest's
//! window closes and the host pauses by itself, a new window of the guest's
//! chooses `Rejoin match N`, comes back from the host's state, and the two
//! play on to one hash again. The match's numbers, as F3 shows them, are
//! printed, and each player's `match.txt` is written to `out/match-check`.
//!
//! First `spacetime start --listen-addr 127.0.0.1:3000` and, in the engine,
//! `cargo ship hub --server http://127.0.0.1:3000`, where the matches are
//! (the engine's A140); then
//! `cargo run --release -p tools --example match-check`. Flags: `--uri URI`,
//! `--frames N` (600). Exit code 1 when the check fails.

// A check of real time over a real network: it reads the clock and sleeps.
#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use engine::prelude::*;
use play::{GivenToken, Held, Key, MatchNumbers, NoSaves, OpenLobby, Player};
use rts::{Screen, World};

/// A display frame.
const TICK: Duration = Duration::from_millis(16);

/// The most display frames a step of the check waits: 20 s.
const PATIENCE: u32 = 1250;

const OUT: &str = "out/match-check";

fn flag(args: &[String], name: &str, default: &str) -> String {
    (args.iter().position(|arg| arg == name))
        .and_then(|at| args.get(at + 1).cloned())
        .unwrap_or_else(|| default.to_string())
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0)
}

/// A shipped player of the RTS signed in with `token`, whose matches go from
/// player to player on this machine, and whose match log goes to `log`.
fn player(uri: &str, seed: u64, token: String, log: &str) -> Result<Player<World>, String> {
    let uri = uri.to_string();
    let database = net::HUB_DATABASE;
    let open: OpenLobby = Box::new(move |given: &str| {
        Box::new(net::DirectLobby::open(&uri, database, World::NAME, Some(given), net::Reach::Local, World::PLAYERS))
    });
    let mut player = Player::with_lobby(seed, false, Box::new(NoSaves), Box::new(GivenToken(token)), open)
        .map_err(|error| error.what)?;
    let path = format!("{OUT}/{log}");
    let mut file = std::fs::File::create(&path).map_err(|error| format!("{path}: {error}"))?;
    player.set_match_log(Box::new(move |line: &str| {
        use std::io::Write;
        let _ = writeln!(file, "{line}");
    }));
    Ok(player)
}

/// The rows of a front's screen, without the `>` or the spaces before each.
fn has_row(lines: &[String], label: &str) -> bool {
    (lines.iter())
        .filter(|line| line.starts_with("> ") || line.starts_with("  "))
        .any(|line| line[2..].starts_with(label))
}

fn screens(players: &[&mut Player<World>]) -> Vec<Vec<String>> {
    players.iter().map(|player| player.front_lines().unwrap_or_default()).collect()
}

/// Display frames with nothing held until `done`, or fails with `what`.
fn wait(players: &mut [&mut Player<World>], what: &str, done: impl Fn(&[Vec<String>]) -> bool) -> Result<(), String> {
    for _ in 0..PATIENCE {
        for player in players.iter_mut() {
            player.advance(Held::of(&[]), TICK);
        }
        thread::sleep(TICK);
        if done(&screens(players)) {
            return Ok(());
        }
    }
    Err(format!("{what} did not happen in 20 s; the screens are {:?}", screens(players)))
}

/// Moves the front's choice to the row that starts with `label` and presses
/// Enter on it.
fn choose(player: &mut Player<World>, label: &str) -> Result<(), String> {
    for _ in 0..12 {
        let lines = player.front_lines().ok_or("the front is gone")?;
        let rows: Vec<&String> = lines.iter().filter(|line| line.starts_with("> ") || line.starts_with("  ")).collect();
        let wanted = (rows.iter().position(|line| line[2..].starts_with(label)))
            .ok_or_else(|| format!("the front has no row `{label}`: {lines:?}"))?;
        let chosen = rows.iter().position(|line| line.starts_with("> ")).unwrap_or(0);
        let key = match wanted.cmp(&chosen) {
            std::cmp::Ordering::Equal => Key::Enter,
            std::cmp::Ordering::Greater => Key::Down,
            std::cmp::Ordering::Less => Key::Up,
        };
        player.advance(Held::of(&[key]), TICK);
        player.advance(Held::of(&[]), TICK);
        if key == Key::Enter {
            return Ok(());
        }
    }
    Err(format!("the front's choice never reached `{label}`"))
}

fn waited_match(lines: &[String]) -> Option<u64> {
    let line = lines.iter().find(|line| line.starts_with("Match "))?;
    line["Match ".len()..].split(':').next()?.parse().ok()
}

fn title(player: &Player<World>) -> Option<String> {
    player.menu_lines().map(|lines| lines[0].clone())
}

/// What seat `seat` does at display frame `tick` of a match: its mouse goes
/// round a circle over the view, a new pixel every frame; every four seconds
/// it drags a box over the view, which selects its squads by its fort, and a
/// second later right-clicks a spot to send them.
fn hand(seat: u32, tick: u32) -> (Held, (i32, i32)) {
    let beat = (tick + seat * 97) % 240;
    let turn = tick as f32 * 0.09 + seat as f32 * 2.0;
    let around = (240 + (trig::cos(turn) * 120.0) as i32, 115 + (trig::sin(turn) * 70.0) as i32);
    match beat {
        // The box: from the top left over 20 frames to the bottom right.
        0..=19 => {
            let k = beat as i32;
            (Held::of(&[Key::MouseLeft]), (8 + k * 22, 8 + k * 10))
        }
        20 => (Held::of(&[]), (450, 210)),
        // The order: the spot moves with the beat, so it is not the same.
        60..=62 => {
            let spot = [(420, 60), (380, 190), (300, 120), (150, 60)][((tick / 240 + seat) % 4) as usize];
            (if beat < 62 { Held::of(&[Key::MouseRight]) } else { Held::of(&[]) }, spot)
        }
        _ => (Held::of(&[]), around),
    }
}

/// The two, playing, until the slower is at frame `to`. Every 30 display
/// frames, as the window's F3 does, each is asked for the match's numbers,
/// which also writes its match log; the last are given. The log's `steps` is
/// the longest whole `advance` of the half second here, drawing included,
/// where the window's is its steps alone.
fn play_to(players: [&mut Player<World>; 2], to: u64, ticks: &mut u32) -> Result<[Option<MatchNumbers>; 2], String> {
    let [host, guest] = players;
    let mut longest = [Duration::ZERO; 2];
    let mut last = [None, None];
    let start = *ticks;
    while host.frame().min(guest.frame()) < to {
        if *ticks - start == 6 * PATIENCE {
            return Err(format!(
                "the players stopped at frames {} and {}: {:?} {:?}, menus {:?} and {:?}",
                host.frame(),
                guest.frame(),
                host.match_notice(),
                guest.match_notice(),
                host.menu_lines(),
                guest.menu_lines()
            ));
        }
        for (seat, player) in [&mut *host, &mut *guest].into_iter().enumerate() {
            let (held, at) = hand(seat as u32, *ticks);
            player.point(Some(at));
            let began = Instant::now();
            player.advance(held, TICK);
            longest[seat] = longest[seat].max(began.elapsed());
            if ticks.is_multiple_of(30) {
                last[seat] = player.match_numbers(longest[seat]);
                longest[seat] = Duration::ZERO;
            }
        }
        *ticks += 1;
        thread::sleep(TICK);
    }
    Ok(last)
}

/// Steps the one behind until the two show one frame, lets the last hashes
/// reach both, and gives the hash they share.
fn level(host: &mut Player<World>, guest: &mut Player<World>) -> Result<StateHash, String> {
    for _ in 0..PATIENCE {
        if host.frame() == guest.frame() {
            break;
        }
        let (behind, ahead) = if host.frame() < guest.frame() { (&mut *host, &mut *guest) } else { (&mut *guest, &mut *host) };
        behind.advance(Held::of(&[]), TICK);
        ahead.advance(Held::of(&[]), Duration::ZERO);
        thread::sleep(TICK);
    }
    for _ in 0..30 {
        host.advance(Held::of(&[]), Duration::ZERO);
        guest.advance(Held::of(&[]), Duration::ZERO);
        thread::sleep(TICK);
    }
    let hashes = (state_hash(host.state()), state_hash(guest.state()));
    if host.frame() != guest.frame() || hashes.0 != hashes.1 {
        return Err(format!(
            "the players differ: frames {} and {}, hashes {} and {}",
            host.frame(),
            guest.frame(),
            hashes.0,
            hashes.1
        ));
    }
    if let Some(notice) = host.match_notice().or(guest.match_notice()) {
        return Err(format!("a player says: {notice}"));
    }
    Ok(hashes.0)
}

/// Display frames with `keys` held until `done`, or fails with `what`.
fn hold_until(
    host: &mut Player<World>,
    guest: &mut Player<World>,
    keys: [&[Key]; 2],
    what: &str,
    done: impl Fn(&Player<World>, &Player<World>) -> bool,
) -> Result<(), String> {
    for _ in 0..PATIENCE {
        if done(host, guest) {
            return Ok(());
        }
        host.advance(Held::of(keys[0]), TICK);
        guest.advance(Held::of(keys[1]), TICK);
        thread::sleep(TICK);
    }
    Err(format!(
        "{what} did not happen in 20 s: frames {} and {}, menus {:?} and {:?}, {:?} {:?}",
        host.frame(),
        guest.frame(),
        host.menu_lines(),
        guest.menu_lines(),
        host.match_notice(),
        guest.match_notice()
    ))
}

/// Moves a paused menu's choice to `Resume`, by the arrows, and presses Enter.
fn resume(player: &mut Player<World>) -> Result<(), String> {
    player.point(None);
    for _ in 0..12 {
        let lines = player.menu_lines().ok_or("no menu is open")?;
        let rows: Vec<&String> = lines.iter().filter(|line| line.starts_with("> ") || line.starts_with("  ")).collect();
        let chosen = rows.iter().position(|line| line.starts_with("> ")).unwrap_or(0);
        let wanted = rows.iter().position(|line| line[2..].starts_with("Resume")).ok_or("the menu has no Resume")?;
        let key = match wanted.cmp(&chosen) {
            std::cmp::Ordering::Equal => Key::Enter,
            std::cmp::Ordering::Greater => Key::Down,
            std::cmp::Ordering::Less => Key::Up,
        };
        player.advance(Held::of(&[key]), TICK);
        player.advance(Held::of(&[]), TICK);
        if key == Key::Enter {
            return Ok(());
        }
    }
    Err("the menu's choice never reached Resume".to_string())
}

fn print_numbers(name: &str, numbers: &Option<MatchNumbers>) {
    match numbers {
        Some(numbers) => println!(
            "numbers {name}: {} | the whole match: {} display frames, {} stepped again, deepest {}, waited {}, drift {}",
            numbers.lines().join(" | "),
            numbers.whole.shown,
            numbers.whole.again,
            numbers.whole.deepest,
            numbers.whole.waited,
            numbers.whole.drift
        ),
        None => println!("numbers {name}: none"),
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let uri = flag(&args, "--uri", "http://127.0.0.1:3000");
    let end: u64 = flag(&args, "--frames", "600").parse().map_err(|_| "--frames takes a whole number")?;
    std::fs::create_dir_all(OUT).map_err(|error| error.to_string())?;
    let issuer = net::TestIssuer::start()?;
    let pid = std::process::id();
    let guest_token = issuer.token(&format!("rts-guest-{pid}"), now());
    let mut host = player(&uri, 5, issuer.token(&format!("rts-host-{pid}"), now()), "match-host.txt")?;
    let mut guest = player(&uri, 6, guest_token.clone(), "match-guest.txt")?;
    wait(&mut [&mut host, &mut guest], "connecting", |screens| {
        screens.iter().all(|lines| has_row(lines, "Host a match"))
    })?;

    choose(&mut host, "Host a match")?;
    wait(&mut [&mut host], "the host's seat", |screens| waited_match(&screens[0]).is_some())?;
    let id = waited_match(&host.front_lines().unwrap_or_default()).ok_or("no match")?;
    let join = format!("Join match {id} ");
    wait(&mut [&mut host, &mut guest], "the match in the guest's list", |screens| {
        screens[1].iter().any(|line| line.contains(&join))
    })?;
    choose(&mut guest, &join)?;
    // The match has four seats: the host waits for more until it starts with
    // the two (the engine's A134), and the two seats past them are away.
    wait(&mut [&mut host, &mut guest], "the guest seated", |screens| has_row(&screens[0], "Start with 2 players"))?;
    choose(&mut host, "Start with 2 players")?;
    wait(&mut [&mut host, &mut guest], "the match beginning", |screens| screens.iter().all(Vec::is_empty))?;
    if (host.match_seat(), guest.match_seat()) != (Some(0), Some(1)) {
        return Err(format!("the seats are {:?} and {:?}", host.match_seat(), guest.match_seat()));
    }
    println!("front   match {id}: hosted, joined, and the two connected over iroh");

    // The host starts the title, by Enter held a few frames.
    hold_until(&mut host, &mut guest, [&[Key::Enter], &[]], "the title starting the match", |host, guest| {
        host.state().screen == Screen::Play && guest.state().screen == Screen::Play
    })?;
    let mut ticks = 0;
    let began = Instant::now();
    let numbers = play_to([&mut host, &mut guest], end, &mut ticks)?;
    let took = began.elapsed();
    let hash = level(&mut host, &mut guest)?;
    let world = host.state();
    let moved = world.controls.iter().map(|control| control.played).collect::<Vec<_>>();
    println!(
        "ok      match {id}: {} frames in {:.1} s ({ticks} display frames), both at hash {hash}; {} squads; seats played {moved:?}; red's computer {}",
        host.frame(),
        took.as_secs_f64(),
        world.squads.len(),
        if world.ai.sides[1].on { "on" } else { "off" }
    );
    print_numbers("host", &numbers[0]);
    print_numbers("guest", &numbers[1]);
    if (numbers.iter().flatten()).all(|numbers| numbers.whole.again == 0) {
        return Err("nothing was stepped again: no guess was wrong".to_string());
    }

    // Esc on the host pauses both at one frame; the guest's Resume goes on.
    host.advance(Held::of(&[Key::Escape]), TICK);
    hold_until(&mut host, &mut guest, [&[], &[]], "the pause", |host, guest| {
        title(guest).as_deref() == Some("Paused by player 1") && host.frame() == guest.frame()
    })?;
    let stood = host.frame();
    for _ in 0..30 {
        host.advance(Held::of(&[]), TICK);
        guest.advance(Held::of(&[]), TICK);
        thread::sleep(TICK);
    }
    if (host.frame(), guest.frame()) != (stood, stood) {
        return Err(format!("a paused match went on: {stood} then {} and {}", host.frame(), guest.frame()));
    }
    // The menu follows the mouse, so the pointer leaves it before Resume.
    host.point(None);
    resume(&mut guest)?;
    hold_until(&mut host, &mut guest, [&[], &[]], "the go-on", |host, guest| {
        host.frame() > stood + 60 && guest.frame() > stood + 60 && title(host).is_none() && title(guest).is_none()
    })?;
    println!("pause   the host paused at frame {stood} with Esc, both stood there half a second, and the guest's Resume went on");

    // The guest's window closes: the host pauses by itself.
    let left_at = guest.frame();
    drop(guest);
    let left = "Player 2 left the match";
    for _ in 0..PATIENCE {
        if title(&host).as_deref() == Some(left) {
            break;
        }
        host.advance(Held::of(&[]), TICK);
        thread::sleep(TICK);
    }
    if title(&host).as_deref() != Some(left) {
        return Err(format!("the host did not pause when the guest left: {:?} {:?}", title(&host), host.match_notice()));
    }
    let stands = host.frame();
    println!("leave   the guest's window closed at frame {left_at}, and the host paused by itself at {stands}: `{left}`");

    // A new window of the guest's, the same sign-in, comes back from its front.
    let mut guest = player(&uri, 6, guest_token, "match-guest-back.txt")?;
    let rejoin = format!("Rejoin match {id}");
    for _ in 0..PATIENCE {
        if has_row(&guest.front_lines().unwrap_or_default(), &rejoin) {
            break;
        }
        host.advance(Held::of(&[]), TICK);
        guest.advance(Held::of(&[]), TICK);
        thread::sleep(TICK);
    }
    choose(&mut guest, &rejoin)?;
    hold_until(&mut host, &mut guest, [&[], &[]], "the guest coming back", |host, guest| {
        guest.front_lines().is_none()
            && guest.match_notice().as_deref() != Some("Coming back to the match")
            && guest.frame() == host.frame()
    })?;
    if host.frame() != stands {
        return Err(format!("the host went on while paused: {stands} then {}", host.frame()));
    }
    if state_hash(host.state()) != state_hash(guest.state()) {
        return Err("the guest came back to another state than the host's".to_string());
    }
    println!("back    the guest chose `{rejoin}` and came back at frame {}, on the host's state", guest.frame());
    // Resume from any window goes on for both: the one whose menu is open.
    guest.point(None);
    host.point(None);
    resume(if guest.menu_lines().is_some() { &mut guest } else { &mut host })?;
    hold_until(&mut host, &mut guest, [&[], &[]], "the go-on after the guest came back", |host, guest| {
        title(host).is_none() && title(guest).is_none() && host.frame() > stands
    })?;
    let numbers = play_to([&mut host, &mut guest], stands + 300, &mut ticks)?;
    let hash = level(&mut host, &mut guest)?;
    println!("ok      after it the two played to frame {}, both at hash {hash}", host.frame());
    print_numbers("host", &numbers[0]);
    print_numbers("guest", &numbers[1]);
    println!("logs    {OUT}/match-host.txt, match-guest.txt, match-guest-back.txt");
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(1)
        }
    }
}
