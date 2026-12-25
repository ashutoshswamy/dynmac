//! dynmac: a Dynamic Island around the MacBook notch.

mod databases;
mod draw;
mod equalizer;
mod hook;
mod island;
mod limits;
mod music;
mod open;
mod overlay;
mod settings;
mod usage;

use chrono::{Days, Local, NaiveDate};
use island::{Island, repeat};
use limits::Limits;
use music::{Action, Player, Source};
use objc2::{MainThreadMarker, MainThreadOnly, rc::autoreleasepool};
use objc2_app_kit::*;
use objc2_foundation::NSRect;
use std::{
    env,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use usage::{Agent, DAY, Tokens, Tracker, human};

/// Tokens of one past day, one entry per `Kind`.
type Day = (NaiveDate, [u64; 4]);

#[derive(Default)]
pub struct Shared {
    player: Player,
    /// When `player` was read, to advance the position between polls.
    read_at: Option<Instant>,
    /// Set by a click on play or pause: the state asked for, and when.
    asked: Option<(bool, Instant)>,
    /// When the user last moved the position.
    sought: Option<Instant>,
    /// The cover's id and its bytes.
    art: (String, Vec<u8>),
    /// One per `Kind`, in order; empty until the first scan is done.
    agents: Vec<Agent>,
    /// Claude and Codex; None until the agent's CLI has answered.
    limits: [Option<Limits>; 2],
    /// The six days before today, oldest first; None until counted.
    history: Option<Vec<Day>>,
}

/// How long a player may keep reporting the old state after a click.
const SETTLE: Duration = Duration::from_secs(2);

impl Shared {
    /// Takes a polled state, except for what the user has just changed.
    fn update(&mut self, mut player: Player) {
        let recent = |at: Instant| at.elapsed() < SETTLE;
        let position = self.position();
        if let (Player::Track(new), Player::Track(old)) = (&mut player, &self.player)
            && new.source == old.source
        {
            if let Some((playing, at)) = self.asked
                && new.playing != playing
                && recent(at)
            {
                return;
            }
            if self.sought.is_some_and(recent) && new.title == old.title {
                new.position = position;
            }
        }
        self.player = player;
        self.read_at = Some(Instant::now());
    }
}

fn spawn_workers(shared: &Arc<Mutex<Shared>>, commands: mpsc::Receiver<(Source, Action)>) {
    let state = shared.clone();
    thread::spawn(move || {
        let mut last = Source::default();
        loop {
            // Threads without a run loop never drain autoreleased objects by themselves.
            autoreleasepool(|_| {
                let player = music::poll(last);
                let track = match &player {
                    Player::Track(t) => Some(t.clone()),
                    _ => None,
                };
                let art = track.as_ref().map(|t| t.art.clone()).unwrap_or_default();
                let stale = {
                    let mut s = state.lock().unwrap();
                    s.update(player);
                    s.art.0 != art
                };
                if let Some(track) = &track {
                    last = track.source;
                }
                if stale {
                    let bytes = track.as_ref().and_then(music::artwork);
                    // A failed download is retried on the next poll.
                    if art.is_empty() || bytes.is_some() {
                        state.lock().unwrap().art = (art, bytes.unwrap_or_default());
                    }
                }
            });
            match commands.recv_timeout(Duration::from_secs(2)) {
                Ok(first) => autoreleasepool(|_| {
                    music::send(first.0, first.1);
                    for (source, action) in commands.try_iter() {
                        music::send(source, action);
                    }
                }),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
    });

    let (finished, on_finish) = mpsc::channel();
    let state = shared.clone();
    thread::spawn(move || {
        let home = home();
        let mut tracker = Tracker::new(DAY);
        let mut running = 0;
        loop {
            let agents = tracker.poll(&home, &hook::read(&home));
            let now = agents.iter().filter(|a| a.running()).count();
            if now < running {
                let _ = finished.send(());
            }
            running = now;
            state.lock().unwrap().agents = agents.into();
            thread::sleep(Duration::from_secs(2));
        }
    });

    let state = shared.clone();
    thread::spawn(move || {
        let home = home();
        loop {
            // A failed read keeps the last known limits.
            for (i, read) in [limits::claude, limits::codex].into_iter().enumerate() {
                if let Some(limits) = read(&home) {
                    state.lock().unwrap().limits[i] = Some(limits);
                }
            }
            // Every five minutes, and right after a task used some up.
            if on_finish.recv_timeout(Duration::from_secs(300))
                == Err(mpsc::RecvTimeoutError::Disconnected)
            {
                return;
            }
        }
    });

    let state = shared.clone();
    thread::spawn(move || {
        let home = home();
        loop {
            // Past days do not change, so once a day is enough.
            let today = Local::now().date_naive();
            let days = history(&home, today);
            state.lock().unwrap().history = Some(days);
            while Local::now().date_naive() == today {
                thread::sleep(Duration::from_secs(60));
            }
        }
    });
}

fn history(home: &std::path::Path, today: NaiveDate) -> Vec<Day> {
    let mut tracker = Tracker::new(DAY * 7);
    tracker.poll(home, &Default::default());
    let daily = tracker.daily();
    (1..=6)
        .rev()
        .filter_map(|ago| today.checked_sub_days(Days::new(ago)))
        .map(|day| (day, [0, 1, 2, 3].map(|i| daily[i].get(&day).map_or(0, |t| t.used))))
        .collect()
}

fn home() -> PathBuf {
    env::home_dir().unwrap_or_default()
}

fn print() {
    let home = home();
    for agent in Tracker::new(DAY).poll(&home, &hook::read(&home)) {
        let Tokens { used, cached } = agent.tokens;
        println!("{}: {} today, {} from cache", agent.kind.name(), human(used), human(cached));
        for task in agent.tasks {
            println!("  {task:?}");
        }
    }
    for (day, tokens) in history(&home, Local::now().date_naive()) {
        println!("{day}: {}", tokens.map(human).join(", "));
    }
    println!("Claude limits: {:?}", limits::claude(&home));
    println!("Codex limits: {:?}", limits::codex(&home));
    println!("Player: {:?}", music::poll(Source::default()));
}

fn main() {
    match env::args().nth(1).as_deref() {
        Some("--hook") => return hook::record(&home()),
        Some("--print") => return print(),
        Some(option @ ("--install-hooks" | "--remove-hooks")) => {
            if let Err(error) = hook::install(&home(), option == "--install-hooks") {
                eprintln!("Could not change the hooks: {error}");
                std::process::exit(1);
            }
            return;
        }
        _ => {}
    }

    let mtm = MainThreadMarker::new().expect("main runs on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    settings::register(mtm);

    let shared = Arc::new(Mutex::new(Shared::default()));
    let (tx, rx) = mpsc::channel();
    spawn_workers(&shared, rx);

    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        NSRect::ZERO,
        NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHidesOnDeactivate(false);
    panel.setLevel(NSStatusWindowLevel + 1);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    let island = Island::new(mtm, shared, tx);
    panel.setContentView(Some(&island));
    island.refresh();
    panel.orderFrontRegardless();
    overlay::float_above_spaces(&panel);

    repeat(1.0, move || {
        island.refresh();
        true
    });
    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use music::Track;

    fn track(playing: bool, position: f64) -> Player {
        Player::Track(Track { playing, position, duration: 100.0, ..Default::default() })
    }

    #[test]
    fn stale_poll_does_not_undo_a_click() {
        let mut s = Shared { player: track(false, 0.0), ..Default::default() };
        s.asked = Some((false, Instant::now()));
        s.update(track(true, 0.0));
        assert_eq!(s.player, track(false, 0.0));

        // Once the player had time to react, it is right again.
        s.asked = Some((false, Instant::now() - SETTLE));
        s.update(track(true, 0.0));
        assert_eq!(s.player, track(true, 0.0));
    }

    #[test]
    fn stale_poll_does_not_undo_a_seek() {
        let mut s = Shared { player: track(false, 80.0), ..Default::default() };
        s.sought = Some(Instant::now());
        s.update(track(false, 5.0));
        assert_eq!(s.player, track(false, 80.0));
        s.sought = None;
        s.update(track(false, 5.0));
        assert_eq!(s.player, track(false, 5.0));
    }
}
