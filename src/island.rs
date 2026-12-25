//! The island itself: one view that morphs between the notch and a panel.

use crate::{
    Shared,
    draw::*,
    equalizer::Equalizer,
    limits::{Limit, Limits},
    music::{Action, Player, Source, Track},
    open::{self, Place},
    settings::{self, Settings},
    usage::{Agent, Kind, State, Task, human},
};
use block2::RcBlock;
use chrono::{DateTime, Local, Utc};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send,
    rc::Retained, sel,
};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    ptr::NonNull,
    sync::{Arc, Mutex, mpsc},
    time::{Instant},
};

/// Compact width on each side of the notch. The longest count and its logo have to fit:
/// whatever reaches past it is behind the notch, which screenshots do not show.
const WING: f64 = 86.0;
const PAD: f64 = 20.0;
const ART: f64 = 76.0;
const ART_IDLE: f64 = 44.0;
const ART_COMPACT: f64 = 20.0;
const LOGO: f64 = 26.0;
const BUTTON: f64 = 32.0;
/// How far the island drops for a notice.
const NOTICE_H: f64 = 54.0;
/// Height of one task line, and how many an agent gets.
const LINE: f64 = 17.0;
const MAX_LINES: usize = 4;
const CHART_H: f64 = 82.0;

const SECONDARY: f64 = 0.62;
const TRACK: f64 = 0.2;

/// Symbol and label. The middle one also has a paused state.
const CONTROLS: [(&str, &str); 3] =
    [("backward.fill", "Previous track"), ("play.fill", "Play"), ("forward.fill", "Next track")];

/// Percentages worth a warning.
const LIMIT_STEPS: [f64; 2] = [95.0, 80.0];

struct Art {
    id: String,
    image: Option<Retained<NSImage>>,
    /// Taken from the cover, so the island is lit by whatever is playing.
    accent: Retained<NSColor>,
    /// False when the cover has no real colour and the accent is white.
    tinted: bool,
}

struct Logos {
    agents: [Option<Retained<NSImage>>; 4],
    spotify: Option<Retained<NSImage>>,
    music: Retained<NSImage>,
}

impl Logos {
    fn player(&self, source: Source) -> Option<&NSImage> {
        match source {
            Source::Spotify => self.spotify.as_deref(),
            Source::Music => Some(&self.music),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Topic {
    Done,
    Ask,
    Limit,
    Reset,
    Song,
}

struct Notice {
    topic: Topic,
    /// None for a song, which shows its cover.
    agent: Option<Kind>,
    title: String,
    detail: String,
    /// Where a click leads.
    place: Option<Place>,
    /// Set when it appears.
    until: Instant,
}

/// Something on the island that reacts to the mouse.
#[derive(Clone, Debug, PartialEq)]
enum Zone {
    Cover,
    /// The progress bar.
    Seek,
    Task(Kind, Place),
    /// A chart column, counted from the oldest day.
    Day(usize),
}

pub struct Ivars {
    shared: Arc<Mutex<Shared>>,
    commands: mpsc::Sender<(Source, Action)>,
    settings: Retained<Settings>,
    logos: Logos,
    buttons: RefCell<Vec<Retained<NSButton>>>,
    equalizer: RefCell<Option<Equalizer>>,
    art: RefCell<Art>,

    hovered: Cell<bool>,
    pointer: Cell<Option<NSPoint>>,
    /// Filled while drawing, in the view's coordinates.
    zones: RefCell<Vec<(NSRect, Zone)>>,
    /// Keeps the panel closed after a click led elsewhere, until the pointer leaves.
    dismissed: Cell<bool>,
    /// Position under the pointer while dragging the progress bar, 0 to 1.
    seeking: Cell<Option<f64>>,

    /// 0 = compact, 1 = expanded, with the spring's velocity.
    spring: Cell<(f64, f64)>,
    /// The same for the notice.
    notice_spring: Cell<(f64, f64)>,
    animating: Cell<bool>,

    /// The current notice; kept while it fades out.
    notice: RefCell<Option<Notice>>,
    queue: RefCell<VecDeque<Notice>>,
    /// Newest finish and request announced so far.
    announced: Cell<(i64, i64)>,
    /// What had been announced when the panel was last open.
    seen: Cell<(i64, i64)>,
    known_limits: RefCell<[Option<Limits>; 2]>,
    known_song: RefCell<Option<(String, String)>>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct Island;

    impl Island {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _e: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _e: &NSEvent) {
            self.set_hovered(true);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _e: &NSEvent) {
            self.set_hovered(false);
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, e: &NSEvent) {
            self.track(e);
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, e: &NSEvent) {
            self.track(e);
            if self.zone() == Some(Zone::Seek) {
                self.drag();
            }
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, e: &NSEvent) {
            self.track(e);
            if self.ivars().seeking.get().is_some() {
                self.drag();
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, e: &NSEvent) {
            self.track(e);
            self.click();
        }

        #[unsafe(method(control:))]
        fn control(&self, sender: &NSButton) {
            self.press(sender.tag() as usize);
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }
    }
);

impl Island {
    pub fn new(
        mtm: MainThreadMarker,
        shared: Arc<Mutex<Shared>>,
        commands: mpsc::Sender<(Source, Action)>,
    ) -> Retained<Self> {
        let music = NSString::from_str("/System/Applications/Music.app");
        let this = Self::alloc(mtm).set_ivars(Ivars {
            shared,
            commands,
            settings: Settings::new(mtm),
            logos: Logos {
                agents: [
                    image(include_bytes!("../assets/claude-code.svg")),
                    image(include_bytes!("../assets/codex.png")),
                    image(include_bytes!("../assets/opencode.svg")),
                    image(include_bytes!("../assets/antigravity.png")),
                ],
                spotify: image(include_bytes!("../assets/spotify.svg")),
                music: NSWorkspace::sharedWorkspace().iconForFile(&music),
            },
            buttons: Default::default(),
            equalizer: Default::default(),
            art: RefCell::new(Art {
                id: String::new(),
                image: None,
                accent: gray(1.0, 1.0),
                tinted: false,
            }),
            hovered: Cell::new(false),
            pointer: Cell::new(None),
            zones: Default::default(),
            dismissed: Cell::new(false),
            seeking: Cell::new(None),
            spring: Cell::new((0.0, 0.0)),
            notice_spring: Cell::new((0.0, 0.0)),
            animating: Cell::new(false),
            notice: Default::default(),
            queue: Default::default(),
            announced: Cell::new((0, 0)),
            seen: Cell::new((0, 0)),
            known_limits: Default::default(),
            known_song: Default::default(),
        });
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };

        let tracking = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                NSRect::ZERO,
                NSTrackingAreaOptions::MouseEnteredAndExited
                    | NSTrackingAreaOptions::MouseMoved
                    | NSTrackingAreaOptions::ActiveAlways
                    | NSTrackingAreaOptions::InVisibleRect,
                Some(&this),
                None,
            )
        };
        this.addTrackingArea(&tracking);

        for tag in 0..CONTROLS.len() {
            let button = NSButton::new(mtm);
            button.setBordered(false);
            button.setImagePosition(NSCellImagePosition::ImageOnly);
            button.setTag(tag as isize);
            button.setContentTintColor(Some(&gray(1.0, 1.0)));
            button.setHidden(true);
            unsafe {
                button.setTarget(Some(&this));
                button.setAction(Some(sel!(control:)));
            }
            this.addSubview(&button);
            this.ivars().buttons.borrow_mut().push(button);
        }

        let equalizer = Equalizer::new(mtm);
        this.addSubview(&equalizer.view);
        *this.ivars().equalizer.borrow_mut() = Some(equalizer);

        let menu = NSMenu::new(mtm);
        unsafe {
            let item = menu.addItemWithTitle_action_keyEquivalent(
                &NSString::from_str("Settings…"),
                Some(sel!(show:)),
                &NSString::new(),
            );
            item.setTarget(Some(&this.ivars().settings));
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            menu.addItemWithTitle_action_keyEquivalent(
                &NSString::from_str("Quit dynmac"),
                Some(sel!(terminate:)),
                &NSString::new(),
            );
            this.setMenu(Some(&menu));
        }
        this.setAccessibilityElement(true);
        this.setAccessibilityRole(Some(unsafe { NSAccessibilityGroupRole }));
        this
    }

    // Motion

    fn set_hovered(&self, hovered: bool) {
        let iv = self.ivars();
        if iv.seeking.get().is_some() {
            return; // The pointer may leave the island while it drags.
        }
        iv.hovered.set(hovered);
        if !hovered {
            iv.dismissed.set(false);
            if iv.pointer.take().is_some() {
                self.setNeedsDisplay(true);
            }
        }
        self.animate();
    }

    /// Where the panel and the notice should be.
    fn targets(&self) -> (f64, f64) {
        let iv = self.ivars();
        let notice = iv.notice.borrow();
        let notice = notice.as_ref().filter(|n| n.until > Instant::now());
        // A notice that can be clicked must not be replaced by the panel first.
        let clickable = notice.is_some_and(|n| n.place.is_some());
        let panel = iv.hovered.get() && !iv.dismissed.get() && !clickable;
        (panel as u8 as f64, (notice.is_some() && !panel) as u8 as f64)
    }

    /// Moves to the targets, unless already there or on the way.
    fn animate(&self) {
        let iv = self.ivars();
        let (panel, notice) = self.targets();
        if panel == 1.0 {
            iv.seen.set(iv.announced.get()); // The panel shows the same news.
        }
        if iv.animating.get() || (iv.spring.get().0, iv.notice_spring.get().0) == (panel, notice) {
            return;
        }
        if reduce_motion() {
            iv.spring.set((panel, 0.0));
            iv.notice_spring.set((notice, 0.0));
            self.layout_island();
            return;
        }
        iv.animating.set(true);
        let this = self.retain();
        repeat(1.0 / 60.0, move || this.step());
    }

    /// Advances both springs one frame; returns false when they have settled.
    fn step(&self) -> bool {
        let iv = self.ivars();
        let (panel, notice) = self.targets();
        let moving = advance(&iv.spring, panel) | advance(&iv.notice_spring, notice);
        iv.animating.set(moving);
        self.layout_island();
        moving
    }

    // Mouse

    fn track(&self, e: &NSEvent) {
        let before = self.highlight();
        let point = self.convertPoint_fromView(e.locationInWindow(), None);
        self.ivars().pointer.set(Some(point));
        if self.highlight() != before {
            self.setNeedsDisplay(true);
        }
    }

    fn zone(&self) -> Option<Zone> {
        let point = self.ivars().pointer.get()?;
        let zones = self.ivars().zones.borrow();
        zones.iter().find(|(r, _)| NSPointInRect(point, *r)).map(|(_, zone)| zone.clone())
    }

    /// What the pointer lights up: a zone, or one of the buttons.
    fn highlight(&self) -> (Option<Zone>, Option<usize>) {
        let iv = self.ivars();
        let buttons = iv.buttons.borrow();
        let button = iv.pointer.get().and_then(|point| {
            buttons.iter().position(|b| NSPointInRect(point, b.frame()))
        });
        (self.zone(), button)
    }

    /// Moves the position to the pointer.
    fn drag(&self) {
        let iv = self.ivars();
        let Some((_, notch)) = target_screen(self.mtm()) else { return };
        let bar = Metrics::new(notch, &iv.shared.lock().unwrap()).bar();
        if let Some(point) = iv.pointer.get() {
            let x = point.x - shoulder(1.0) - bar.origin.x;
            iv.seeking.set(Some((x / bar.size.width).clamp(0.0, 1.0)));
        }
        self.setNeedsDisplay(true);
    }

    fn click(&self) {
        let iv = self.ivars();
        if let Some(fraction) = iv.seeking.take() {
            let mut shared = iv.shared.lock().unwrap();
            if let Player::Track(track) = &mut shared.player {
                track.position = fraction * track.duration;
                let _ = iv.commands.send((track.source, Action::Seek(track.position)));
                shared.read_at = Some(Instant::now());
                shared.sought = Some(Instant::now());
            }
            return;
        }

        if iv.spring.get().0 < 0.5 {
            let place = match &mut *iv.notice.borrow_mut() {
                Some(n) if n.until > Instant::now() => {
                    n.until = Instant::now();
                    n.agent.zip(n.place.clone())
                }
                _ => None,
            };
            if let Some((agent, place)) = place {
                self.go(agent, place);
            }
            return;
        }
        match self.zone() {
            Some(Zone::Task(agent, place)) => self.go(agent, place),
            Some(Zone::Cover) => {
                let source = iv.shared.lock().unwrap().source();
                open::app(source.bundle());
            }
            _ => {}
        }
    }

    fn go(&self, agent: Kind, place: Place) {
        let iv = self.ivars();
        iv.dismissed.set(true);
        iv.seen.set(iv.announced.get());
        open::place(place, agent == Kind::Claude);
        self.animate();
    }

    fn press(&self, i: usize) {
        let iv = self.ivars();
        {
            let mut shared = iv.shared.lock().unwrap();
            let position = shared.position();
            let Player::Track(track) = &mut shared.player else { return };
            let source = track.source;
            let action = match i {
                0 => Action::Previous,
                2 => Action::Next,
                _ => {
                    // Answer the click now; a later poll confirms it.
                    track.position = position;
                    track.playing = !track.playing;
                    let playing = track.playing;
                    shared.read_at = Some(Instant::now());
                    shared.asked = Some((playing, Instant::now()));
                    // Name the state instead of toggling, so the player cannot end up opposite.
                    if playing { Action::Play } else { Action::Pause }
                }
            };
            let _ = iv.commands.send((source, action));
        }
        self.refresh();
    }

    // Notices

    fn announce(&self) {
        let iv = self.ivars();
        let shared = iv.shared.lock().unwrap();
        self.announce_tasks(&shared);
        self.announce_limits(&shared);
        self.announce_song(&shared);
    }

    fn announce_tasks(&self, shared: &Shared) {
        let iv = self.ivars();
        let now = Utc::now().timestamp_millis();
        let (done, asked) = iv.announced.get();
        let (mut newest_done, mut newest_asked) = (done, asked);
        for agent in shared.agents.iter().filter(|a| settings::shows(a.kind)) {
            for task in &agent.tasks {
                let (topic, title, detail) = match &task.state {
                    // The age check skips what happened before dynmac started.
                    State::Done { at, took } if *at > done && now - at < 60_000 => {
                        newest_done = newest_done.max(*at);
                        let detail = format!("Took {} in {}", span(*took), task.project);
                        (Topic::Done, format!("{} is done", agent.kind.name()), detail)
                    }
                    State::Waiting { at, .. } if *at > asked => {
                        newest_asked = newest_asked.max(*at);
                        (Topic::Ask, format!("{} needs you", agent.kind.name()), status(task))
                    }
                    _ => continue,
                };
                self.post(Notice {
                    topic,
                    agent: Some(agent.kind),
                    title,
                    detail,
                    place: Some(task.place.clone()),
                    until: Instant::now(),
                });
            }
        }
        iv.announced.set((newest_done, newest_asked));
    }

    fn announce_limits(&self, shared: &Shared) {
        let mut known = self.ivars().known_limits.borrow_mut();
        for (i, new) in shared.limits.iter().enumerate() {
            let old = known[i].clone();
            known[i] = new.clone();
            let (Some(old), Some(new)) = (old, new) else { continue };
            let kind = Kind::ALL[i];
            if !settings::shows(kind) {
                continue;
            }
            let windows =
                [("session", &old.session, &new.session), ("weekly", &old.week, &new.week)];
            for (name, old, new) in windows {
                let (Some(old), Some(new)) = (old, new) else { continue };
                let Some(topic) = limit_change(old.percent, new.percent) else { continue };
                let (title, detail) = if topic == Topic::Reset {
                    (format!("{} {name} limit reset", kind.name()), "You can go on".to_owned())
                } else {
                    let title = format!("{} {name} limit {:.0}% used", kind.name(), new.percent);
                    let resets = new.resets_at.map(reset_time).unwrap_or_default();
                    (title, capitalized(&resets))
                };
                self.post(Notice {
                    topic,
                    agent: Some(kind),
                    title,
                    detail,
                    place: None,
                    until: Instant::now(),
                });
            }
        }
    }

    fn announce_song(&self, shared: &Shared) {
        let Some(track) = shared.track().filter(|t| t.playing) else { return };
        let song = (track.title.clone(), track.artist.clone());
        let old = self.ivars().known_song.replace(Some(song.clone()));
        // Not the song that was already on when dynmac started.
        if old.is_some_and(|old| old != song) {
            self.post(Notice {
                topic: Topic::Song,
                agent: None,
                title: song.0,
                detail: song.1,
                place: None,
                until: Instant::now(),
            });
        }
    }

    /// Plays the notice's sound and queues it, as far as the settings allow.
    fn post(&self, notice: Notice) {
        let iv = self.ivars();
        let setting = match notice.topic {
            Topic::Done => settings::ALERT_DONE,
            Topic::Ask => settings::ALERT_ASK,
            Topic::Limit | Topic::Reset => settings::ALERT_LIMITS,
            Topic::Song => settings::ALERT_SONG,
        };
        match notice.topic {
            Topic::Done => settings::play(settings::SOUND_DONE),
            Topic::Ask => settings::play(settings::SOUND_ASK),
            _ => {}
        }
        // The open panel already shows it.
        if !settings::on(setting) || iv.spring.get().0 > 0.5 {
            return;
        }
        let mut queue = iv.queue.borrow_mut();
        if notice.topic == Topic::Song {
            // Never worth waiting for: only the latest one, and only if nothing else is on.
            queue.retain(|n| n.topic != Topic::Song);
            if !queue.is_empty() {
                return;
            }
        }
        queue.push_back(notice);
    }

    /// Brings up the next notice once the current one is over.
    fn next_notice(&self) {
        let iv = self.ivars();
        let mut current = iv.notice.borrow_mut();
        let mut queue = iv.queue.borrow_mut();
        let over = current
            .as_ref()
            .is_none_or(|n| n.until <= Instant::now() || n.topic == Topic::Song);
        if over && let Some(mut next) = queue.pop_front() {
            next.until = Instant::now() + settings::alert_time();
            *current = Some(next);
        }
    }

    /// Once a second: new data, display changes, and a missed mouseExited.
    pub fn refresh(&self) {
        if let Some(window) = self.window() {
            let inside = NSMouseInRect(NSEvent::mouseLocation(), window.frame(), false);
            self.set_hovered(inside);
        }
        self.announce();
        self.next_notice();
        self.animate();
        let iv = self.ivars();
        let (playing, label) = {
            let shared = iv.shared.lock().unwrap();
            let mut art = iv.art.borrow_mut();
            if art.id != shared.art.0 {
                let data = NSData::with_bytes(&shared.art.1);
                let color = accent(&data);
                *art = Art {
                    id: shared.art.0.clone(),
                    image: NSImage::initWithData(NSImage::alloc(), &data),
                    tinted: color.is_some(),
                    accent: color.unwrap_or_else(|| gray(1.0, 1.0)),
                };
            }
            (shared.track().is_some_and(|t| t.playing), spoken(&shared))
        };
        self.setAccessibilityLabel(Some(&NSString::from_str(&label)));

        for (i, button) in iv.buttons.borrow().iter().enumerate() {
            let (symbol, label) = match (i, playing) {
                (1, true) => ("pause.fill", "Pause"),
                _ => CONTROLS[i],
            };
            button.setImage(symbol_image(symbol, label, if i == 1 { 20.0 } else { 15.0 }).as_deref());
            button.setToolTip(Some(&NSString::from_str(label)));
        }
        if let Some(equalizer) = &*iv.equalizer.borrow() {
            equalizer.update(playing, &iv.art.borrow().accent);
        }
        self.layout_island();
    }

    /// Sizes the window to the island, so everything outside it stays clickable.
    fn layout_island(&self) {
        let Some(window) = self.window() else { return };
        let Some((screen, notch)) = target_screen(self.mtm()) else { return };
        let iv = self.ivars();
        let t = iv.spring.get().0;
        let (m, has_track) = {
            let shared = iv.shared.lock().unwrap();
            (Metrics::new(notch, &shared), shared.track().is_some())
        };

        let ear = shoulder(t);
        let n = iv.notice_spring.get().0;
        let compact_w = notch.width + 2.0 * WING + 16.0 * n;
        let w = (lerp(compact_w, m.width, t) + 2.0 * ear).round();
        let h = lerp(notch.height + NOTICE_H * n, m.height, t).max(notch.height).round();
        let x = (screen.origin.x + (screen.size.width - w) / 2.0).round();
        let y = screen.origin.y + screen.size.height - h;
        window.setFrame_display(rect(x, y, w, h), false);
        // A shadow only once it floats above other windows.
        window.setHasShadow(t > 0.05 || n > 0.05);
        window.invalidateShadow();

        let full = reveal(t);
        for (i, button) in iv.buttons.borrow().iter().enumerate() {
            button.setHidden(full == 0.0 || !has_track);
            button.setAlphaValue(full);
            button.setFrame(m.button(i, ear, full));
        }
        if let Some(equalizer) = &*iv.equalizer.borrow() {
            let alpha = compactness(t);
            equalizer.view.setHidden(alpha == 0.0 || !has_track);
            equalizer.view.setAlphaValue(alpha);
            let y = (notch.height - Equalizer::H) / 2.0;
            equalizer.view.setFrame(rect(ear + 40.0, y, Equalizer::W, Equalizer::H));
        }
        self.setNeedsDisplay(true);
    }

    // Drawing

    fn draw(&self) {
        let Some((_, notch)) = target_screen(self.mtm()) else { return };
        let NSSize { width, height: h } = self.bounds().size;
        let iv = self.ivars();
        let t = iv.spring.get().0;
        let shared = iv.shared.lock().unwrap();
        let art = iv.art.borrow();
        let track = shared.track();
        let m = Metrics::new(notch, &shared);
        let ear = shoulder(t);
        let w = width - 2.0 * ear;
        let n = iv.notice_spring.get().0;
        let (compact, full) = (compactness(t), reveal(t));
        iv.zones.borrow_mut().clear();

        // Pure black on purpose: it has to disappear into the notch.
        let shape = island_path(width, h, ear, lerp(lerp(10.0, 22.0, n), 28.0, t).max(0.0));
        gray(0.0, 1.0).setFill();
        shape.fill();
        NSGraphicsContext::saveGraphicsState_class();
        shape.addClip();
        if full > 0.0 && track.is_some() {
            // Colour carries the wash; a colourless one would only look grey.
            let strength = if art.tinted { 0.20 } else { 0.09 };
            let glow = art.accent.colorWithAlphaComponent(strength * full);
            let clear = art.accent.colorWithAlphaComponent(0.0);
            if let Some(gradient) =
                NSGradient::initWithStartingColor_endingColor(NSGradient::alloc(), &clear, &glow)
            {
                gradient.drawInRect_angle(rect(0.0, notch.height, width, h - notch.height), 90.0);
            }
        }

        // The cover travels between both states instead of cross-fading.
        let side = lerp(ART_COMPACT, m.art, t);
        let at = rect(
            ear + lerp(12.0, PAD, t),
            lerp((notch.height - ART_COMPACT) / 2.0, m.top, t),
            side,
            side,
        );
        if let Some(track) = track {
            let alpha = if track.playing { 1.0 } else { 1.0 - 0.5 * compact };
            let logo = iv.logos.player(track.source);
            draw_art(art.image.as_deref(), logo, at, side * 0.16 + 1.8, alpha);
        } else if let Some(logo) = iv.logos.player(shared.source()) {
            draw_image(logo, at, 1.0);
        }

        if compact > 0.0 {
            self.draw_count(&shared, rect(ear + w - WING, 0.0, WING - 13.0, notch.height), compact);
        }
        let news = reveal(n) * compact;
        if news > 0.0 && let Some(notice) = &*iv.notice.borrow() {
            let y = notch.height + 8.0 + rise(news);
            self.draw_notice(notice, art.image.as_deref(), rect(ear + PAD, y, w - 2.0 * PAD, 36.0), news);
        }
        if full > 0.0 {
            let slide = NSAffineTransform::transform();
            slide.translateXBy_yBy(ear, rise(full));
            slide.concat();
            // Only a panel at rest reacts, so positions need no correction for the slide.
            let panel = Panel {
                island: self,
                shared: &shared,
                m: &m,
                ear,
                alpha: full,
                pointer: iv.pointer.get().filter(|_| full == 1.0).map(|p| NSPoint::new(p.x - ear, p.y)),
            };
            panel.zone(rect(PAD, m.top, m.art, m.art), Zone::Cover);
            panel.player(&art.accent);
            for (agent, y) in shared.visible().zip(&m.rows) {
                panel.agent(agent, *y);
            }
            if let Some(y) = m.chart {
                panel.chart(y);
            }
        }
        NSGraphicsContext::restoreGraphicsState_class();
    }

    /// Tokens of all agents, and beside them who is working or needs attention.
    fn draw_count(&self, shared: &Shared, r: NSRect, alpha: f64) {
        let iv = self.ivars();
        let total = shared.visible().map(|a| a.tokens.used).sum();
        let area = rect(r.origin.x, (r.size.height - 15.0) / 2.0, r.size.width, 16.0);
        let white = gray(1.0, alpha);
        let width = text(&human(total), area, 12.0, true, &white, NSTextAlignment::Right);
        let icon = rect(r.origin.x + r.size.width - width - 20.0, area.origin.y, 15.0, 15.0);

        let (seen_done, seen_asked) = iv.seen.get();
        let asks = shared.visible().flat_map(|a| &a.tasks).any(
            |t| matches!(t.state, State::Waiting { at, .. } if at > seen_asked),
        );
        if asks {
            draw_alert(icon, alpha);
        } else if let Some(agent) = shared.visible().find(|a| a.running()) {
            if let Some(logo) = &iv.logos.agents[agent.kind as usize] {
                draw_image(logo, icon, alpha);
            }
        } else if iv.announced.get().0 > seen_done {
            draw_check(icon, alpha);
        }
    }

    fn draw_notice(&self, notice: &Notice, cover: Option<&NSImage>, r: NSRect, alpha: f64) {
        let NSPoint { x, y } = r.origin;
        let icon = rect(x, y + 3.0, 28.0, 28.0);
        match notice.agent {
            Some(kind) => {
                if let Some(logo) = &self.ivars().logos.agents[kind as usize] {
                    draw_image(logo, icon, alpha);
                }
            }
            None => draw_art(cover, None, icon, 6.0, alpha),
        }
        let badge = rect(x + r.size.width - 22.0, y + 6.0, 22.0, 22.0);
        match notice.topic {
            Topic::Done | Topic::Reset => draw_check(badge, alpha),
            Topic::Ask | Topic::Limit => draw_alert(badge, alpha),
            Topic::Song => {}
        }
        let w = r.size.width - 38.0 - if notice.topic == Topic::Song { 0.0 } else { 30.0 };
        let (white, secondary) = (gray(1.0, alpha), gray(SECONDARY, alpha));
        text(&notice.title, rect(x + 38.0, y, w, 18.0), 14.0, true, &white, NSTextAlignment::Left);
        let detail = rect(x + 38.0, y + 18.0, w, 16.0);
        text(&notice.detail, detail, 12.0, false, &secondary, NSTextAlignment::Left);
    }
}

/// Draws the open panel. The origin is the panel's top left corner, inside the shoulder.
struct Panel<'a> {
    island: &'a Island,
    shared: &'a Shared,
    m: &'a Metrics,
    ear: f64,
    alpha: f64,
    pointer: Option<NSPoint>,
}

impl Panel<'_> {
    /// Makes an area react to the mouse; returns whether the pointer is on it.
    fn zone(&self, r: NSRect, zone: Zone) -> bool {
        let global = rect(r.origin.x + self.ear, r.origin.y, r.size.width, r.size.height);
        self.island.ivars().zones.borrow_mut().push((global, zone));
        self.pointed(r)
    }

    fn pointed(&self, r: NSRect) -> bool {
        self.pointer.is_some_and(|p| NSPointInRect(p, r))
    }

    fn player(&self, accent: &NSColor) {
        let (iv, m, alpha) = (self.island.ivars(), self.m, self.alpha);
        let right = m.width - PAD;
        let x = PAD + m.art + 14.0;
        let w = right - x;
        let source = self.shared.source().name();
        let (title, detail) = match &self.shared.player {
            Player::Track(track) => (track.title.clone(), track.artist.clone()),
            Player::Idle => ("Nothing playing".into(), "Play something in Spotify or Music".into()),
            Player::Denied(_) => (
                format!("{source} access is off"),
                "Turn it on in Privacy & Security, Automation".into(),
            ),
        };
        let y = m.top + if self.shared.track().is_some() { 0.0 } else { 3.0 };
        let (white, secondary) = (gray(1.0, alpha), gray(SECONDARY, alpha));
        text(&title, rect(x, y, w, 20.0), 15.0, true, &white, NSTextAlignment::Left);
        text(&detail, rect(x, y + 20.0, w, 17.0), 12.0, false, &secondary, NSTextAlignment::Left);

        let Some(track) = self.shared.track() else { return };
        for i in 0..CONTROLS.len() {
            let button = m.button(i, 0.0, 1.0);
            if self.pointed(button) {
                gray(1.0, 0.14 * alpha).setFill();
                pill(button);
            }
        }
        let y = m.button(0, 0.0, 1.0).origin.y;
        if let Some(logo) = iv.logos.player(track.source) {
            draw_image(logo, rect(right - 18.0, y + (BUTTON - 18.0) / 2.0, 18.0, 18.0), alpha);
        }

        let bar = m.bar();
        let seeking = iv.seeking.get();
        let position = seeking.map_or_else(|| self.shared.position(), |f| f * track.duration);
        let y = bar.origin.y - 5.0;
        text(&clock(position), rect(PAD, y, 38.0, 14.0), 11.0, false, &secondary, NSTextAlignment::Left);
        let end = rect(right - 38.0, y, 38.0, 14.0);
        text(&clock(track.duration), end, 11.0, false, &secondary, NSTextAlignment::Right);
        if track.duration <= 0.0 {
            return; // A live stream has no position to show.
        }
        let pointed = self.zone(NSInsetRect(bar, 0.0, -8.0), Zone::Seek);
        // Grows under the pointer, to say it can be dragged.
        let bar = if pointed || seeking.is_some() { NSInsetRect(bar, 0.0, -1.5) } else { bar };
        gray(1.0, TRACK * alpha).setFill();
        pill(bar);
        accent.colorWithAlphaComponent(alpha).setFill();
        let done = (bar.size.width * position / track.duration).max(bar.size.height);
        pill(rect(bar.origin.x, bar.origin.y, done, bar.size.height));
    }

    /// Logo, name and tasks on the left, today's tokens on the right, limits below.
    fn agent(&self, agent: &Agent, y: f64) {
        let alpha = self.alpha;
        let (white, secondary) = (gray(1.0, alpha), gray(SECONDARY, alpha));
        if let Some(logo) = &self.island.ivars().logos.agents[agent.kind as usize] {
            draw_image(logo, rect(PAD, y + 3.0, LOGO, LOGO), alpha);
        }
        let x = PAD + LOGO + 10.0;
        let right = self.m.width - PAD;
        let w = right - 84.0 - x;
        text(agent.kind.name(), rect(x, y, w, 17.0), 13.0, true, &white, NSTextAlignment::Left);

        let used = agent.tokens.used;
        let value = if used == 0 { &secondary } else { &white };
        let area = rect(right - 80.0, y - 1.0, 80.0, 19.0);
        text(&human(used), area, 15.0, true, value, NSTextAlignment::Right);
        let unit = rect(right - 80.0, y + 17.0, 80.0, 15.0);
        text("tokens today", unit, 11.0, false, &secondary, NSTextAlignment::Right);

        let mut tasks: Vec<&Task> = agent.active().collect();
        if tasks.is_empty() {
            tasks.extend(agent.tasks.first());
        }
        let hidden = tasks.len().saturating_sub(MAX_LINES);
        if hidden > 0 {
            tasks.truncate(MAX_LINES - 1); // The last line counts the rest.
        }
        for (i, task) in tasks.iter().enumerate() {
            // Lines below the first have the whole width.
            let w = if i == 0 { w } else { right - x };
            self.task(agent.kind, task, rect(x, y + LINE * (i + 1) as f64, w, 15.0));
        }
        let note = if hidden > 0 {
            format!("and {} more", hidden + 1)
        } else if !tasks.is_empty() {
            String::new()
        } else if used > 0 {
            "Idle".to_owned()
        } else {
            "No activity today".to_owned()
        };
        let area = rect(x, y + LINE * (tasks.len() + 1) as f64, w, 15.0);
        text(&note, area, 11.0, false, &secondary, NSTextAlignment::Left);

        if let Some(limits) = self.shared.limits.get(agent.kind as usize) {
            let limits = limits.clone().unwrap_or_default();
            let y = y + LINE * lines(agent) as f64 + 21.0;
            let w = (right - PAD - 18.0) / 2.0;
            draw_limit("Session", limits.session.as_ref(), rect(PAD, y, w, 20.0), alpha);
            draw_limit("Week", limits.week.as_ref(), rect(PAD + w + 18.0, y, w, 20.0), alpha);
        }
    }

    fn task(&self, kind: Kind, task: &Task, r: NSRect) {
        let NSPoint { x, y } = r.origin;
        let indent = match task.state {
            State::Waiting { .. } => {
                draw_alert(rect(x, y + 2.0, 11.0, 11.0), self.alpha);
                15.0
            }
            State::Running { .. } => {
                green(self.alpha).setFill();
                pill(rect(x + 1.0, y + 4.0, 7.0, 7.0));
                13.0
            }
            State::Done { .. } => {
                draw_check(rect(x, y + 2.0, 11.0, 11.0), self.alpha);
                15.0
            }
        };
        let pointed = self.zone(r, Zone::Task(kind, task.place.clone()));
        let color = gray(if pointed { 1.0 } else { SECONDARY }, self.alpha);
        let area = rect(x + indent, y, r.size.width - indent, r.size.height);
        text(&status(task), area, 11.0, false, &color, NSTextAlignment::Left);
    }

    /// Tokens per day, today last. Names the day under the pointer, else the sum.
    fn chart(&self, y: f64) {
        const PLOT: f64 = 36.0;
        const BAR: f64 = 22.0;
        let (m, alpha) = (self.m, self.alpha);
        let (white, secondary) = (gray(1.0, alpha), gray(SECONDARY, alpha));
        let w = m.width - 2.0 * PAD;
        text("Last 7 days", rect(PAD, y, 120.0, 15.0), 11.0, false, &secondary, NSTextAlignment::Left);
        let head = rect(PAD + 100.0, y, w - 100.0, 15.0);
        let Some(days) = self.shared.week() else {
            text("counting", head, 11.0, false, &secondary, NSTextAlignment::Right);
            return;
        };

        let most = days.iter().map(|d| d.1).max().unwrap_or(0).max(1);
        // The outer bars line up with the edges of the panel.
        let step = (w - BAR) / (days.len() - 1) as f64;
        let base = y + 19.0 + PLOT;
        let mut pointed = None;
        for (i, (day, used)) in days.iter().enumerate() {
            let x = PAD + i as f64 * step;
            let slot = rect(x - (step - BAR) / 2.0, y + 15.0, step, PLOT + 20.0);
            if self.zone(slot, Zone::Day(i)) {
                pointed = Some(i);
            }
            let strong = pointed.map_or(i == days.len() - 1, |p| p == i);
            gray(1.0, alpha * if strong { 1.0 } else { 0.38 }).setFill();
            // An empty day still gets a mark, so it does not look missing.
            let height = (PLOT * *used as f64 / most as f64).max(1.0);
            column(rect(x, base - height, BAR, height));
            let color = if strong { &white } else { &secondary };
            let area = rect(x - 10.0, base + 3.0, BAR + 20.0, 14.0);
            text(&day.format("%a").to_string(), area, 11.0, false, color, NSTextAlignment::Center);
        }
        let summary = match pointed {
            Some(i) => format!("{} tokens on {}", human(days[i].1), days[i].0.format("%A")),
            None => format!("{} tokens", human(days.iter().map(|d| d.1).sum())),
        };
        text(&summary, head, 11.0, true, &white, NSTextAlignment::Right);
    }
}

/// Vertical positions of the open panel.
struct Metrics {
    width: f64,
    art: f64,
    top: f64,
    progress: f64,
    /// Top of each visible agent.
    rows: Vec<f64>,
    chart: Option<f64>,
    height: f64,
}

impl Metrics {
    fn new(notch: NSSize, shared: &Shared) -> Self {
        let has_track = shared.track().is_some();
        let art = if has_track { ART } else { ART_IDLE };
        let top = notch.height + 10.0;
        let progress = top + art + 15.0;
        let mut y = if has_track { progress + 5.0 + 20.0 } else { top + art + 18.0 };
        let mut rows = Vec::new();
        for agent in shared.visible() {
            rows.push(y);
            let limits = if shared.limits.get(agent.kind as usize).is_some() { 21.0 } else { 0.0 };
            y += LINE * (lines(agent) + 1) as f64 + limits + 26.0;
        }
        let chart = (settings::on(settings::CHART) && !rows.is_empty()).then_some(y);
        if chart.is_some() {
            y += CHART_H;
        }
        let width = settings::panel_width();
        Metrics { width, art, top, progress, rows, chart, height: y }
    }

    fn button(&self, i: usize, ear: f64, full: f64) -> NSRect {
        // Outdented so the first glyph, not its hit area, lines up with the title.
        let x = ear + PAD + self.art + 14.0 - 7.0 + i as f64 * (BUTTON + 6.0);
        rect(x, self.top + self.art - BUTTON + 3.0 + rise(full), BUTTON, BUTTON)
    }

    fn bar(&self) -> NSRect {
        rect(PAD + 42.0, self.progress, self.width - 2.0 * PAD - 84.0, 5.0)
    }
}

/// How many task lines an agent takes; one is always there.
fn lines(agent: &Agent) -> usize {
    agent.active().count().clamp(1, MAX_LINES)
}

/// "Session 5%", when it resets, and a bar.
fn draw_limit(name: &str, limit: Option<&Limit>, r: NSRect, alpha: f64) {
    let NSPoint { x, y } = r.origin;
    let w = r.size.width;
    let (label, resets) = match limit {
        Some(l) => (format!("{name} {:.0}%", l.percent), l.resets_at.map(reset_time)),
        None => (name.to_owned(), Some("no data yet".to_owned())),
    };
    text(&label, rect(x, y, 78.0, 14.0), 11.0, false, &gray(0.9, alpha), NSTextAlignment::Left);
    if let Some(resets) = resets {
        let area = rect(x + 72.0, y, w - 72.0, 14.0);
        text(&resets, area, 11.0, false, &gray(SECONDARY, alpha), NSTextAlignment::Right);
    }
    gray(1.0, TRACK * alpha).setFill();
    pill(rect(x, y + 17.0, w, 4.0));
    let percent = limit.map_or(0.0, |l| l.percent.clamp(0.0, 100.0));
    if percent > 0.0 {
        let color = match percent {
            95.0.. => NSColor::systemRedColor().colorWithAlphaComponent(alpha),
            80.0.. => NSColor::systemOrangeColor().colorWithAlphaComponent(alpha),
            _ => gray(1.0, alpha),
        };
        color.setFill();
        pill(rect(x, y + 17.0, (w * percent / 100.0).max(4.0), 4.0));
    }
}

/// The time if it is within a day, else the weekday.
fn reset_time(at: i64) -> String {
    if at - Utc::now().timestamp() < 24 * 3600 {
        let date = NSDate::dateWithTimeIntervalSince1970(at as f64);
        let time = NSDateFormatter::localizedStringFromDate_dateStyle_timeStyle(
            &date,
            NSDateFormatterStyle::NoStyle,
            NSDateFormatterStyle::ShortStyle,
        );
        return format!("resets {time}");
    }
    let day = DateTime::from_timestamp(at, 0).unwrap_or_default().with_timezone(&Local);
    format!("resets {}", day.format("%a"))
}

/// What a step from one reading to the next is worth telling.
fn limit_change(old: f64, new: f64) -> Option<Topic> {
    if LIMIT_STEPS.iter().any(|step| old < *step && new >= *step) {
        return Some(Topic::Limit);
    }
    // Usage only ever falls when a window starts over. Nobody waits for one that was half full.
    (old >= LIMIT_STEPS[1] && new < old / 2.0).then_some(Topic::Reset)
}

fn capitalized(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

fn status(task: &Task) -> String {
    let now = Utc::now().timestamp_millis();
    let project = &task.project;
    match &task.state {
        State::Waiting { tool, .. } => match tool.as_str() {
            "AskUserQuestion" => format!("Has a question in {project}"),
            "ExitPlanMode" => format!("Has a plan to approve in {project}"),
            // Tools of MCP servers are called mcp__server__tool.
            _ => format!("Asked to use {} in {project}", tool.rsplit("__").next().unwrap_or(tool)),
        },
        State::Running { since } => format!("Working for {} in {project}", span(now - since)),
        State::Done { at, .. } => format!("Done {} ago in {project}", span(now - at)),
    }
}

/// 42s, 7m, 1h 05m
fn span(millis: i64) -> String {
    let s = millis.max(0) / 1000;
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m", s / 60),
        _ => format!("{}h {:02}m", s / 3600, s / 60 % 60),
    }
}

/// What VoiceOver reads for the whole island.
fn spoken(shared: &Shared) -> String {
    let mut s = match &shared.player {
        Player::Track(t) => {
            format!("{} {} by {}.", if t.playing { "Playing" } else { "Paused" }, t.title, t.artist)
        }
        Player::Idle => "Nothing playing.".to_owned(),
        Player::Denied(source) => format!("{} access is off.", source.name()),
    };
    for a in shared.visible() {
        s += &format!(" {}: {} tokens today.", a.kind.name(), human(a.tokens.used));
        for task in &a.tasks {
            s += &format!(" {}.", status(task));
        }
        let Some(Some(limits)) = shared.limits.get(a.kind as usize) else { continue };
        for (name, limit) in [("Session", &limits.session), ("Week", &limits.week)] {
            if let Some(l) = limit {
                s += &format!(" {name} limit {:.0}% used.", l.percent);
            }
        }
    }
    if settings::on(settings::CHART) {
        for (day, used) in shared.week().into_iter().flatten() {
            s += &format!(" {}: {} tokens.", day.format("%A"), human(used));
        }
    }
    s
}

impl Shared {
    fn track(&self) -> Option<&Track> {
        match &self.player {
            Player::Track(track) => Some(track),
            _ => None,
        }
    }

    fn source(&self) -> Source {
        match &self.player {
            Player::Track(track) => track.source,
            Player::Denied(source) => *source,
            Player::Idle => Source::Spotify,
        }
    }

    /// Playback position now, advanced from the last poll.
    pub fn position(&self) -> f64 {
        let Some(track) = self.track() else { return 0.0 };
        let since = self.read_at.filter(|_| track.playing);
        let position = track.position + since.map_or(0.0, |i| i.elapsed().as_secs_f64());
        if track.duration > 0.0 { position.min(track.duration) } else { position }
    }

    /// Agents to show: those switched on, and the less common ones only when used.
    fn visible(&self) -> impl Iterator<Item = &Agent> {
        self.agents.iter().filter(|a| {
            let common = matches!(a.kind, Kind::Claude | Kind::Codex);
            settings::shows(a.kind) && (common || a.tokens.used > 0 || !a.tasks.is_empty())
        })
    }

    /// Tokens of the last seven days, today last.
    fn week(&self) -> Option<Vec<(chrono::NaiveDate, u64)>> {
        let sum = |tokens: &[u64; 4]| {
            Kind::ALL.into_iter().filter(|k| settings::shows(*k)).map(|k| tokens[k as usize]).sum()
        };
        let mut days: Vec<_> =
            self.history.as_ref()?.iter().map(|(day, tokens)| (*day, sum(tokens))).collect();
        let today = self.agents.iter().filter(|a| settings::shows(a.kind)).map(|a| a.tokens.used);
        days.push((Local::now().date_naive(), today.sum()));
        Some(days)
    }
}

/// Moves a spring one frame; returns whether it is still moving.
fn advance(spring: &Cell<(f64, f64)>, target: f64) -> bool {
    let (mut x, mut v) = spring.get();
    // Opens with a trace of overshoot, closes without one.
    let damping = if target == 1.0 { 29.0 } else { 38.0 };
    let dt = 1.0 / 60.0;
    v += ((target - x) * 340.0 - v * damping) * dt;
    x += v * dt;
    let settled = (target - x).abs() < 0.002 && v.abs() < 0.02;
    spring.set(if settled { (target, 0.0) } else { (x, v) });
    !settled
}

fn shoulder(t: f64) -> f64 {
    lerp(6.0, 12.0, t).round()
}

/// Opacity of the compact content: gone in the first third of the motion.
fn compactness(t: f64) -> f64 {
    (1.0 - t * 3.0).clamp(0.0, 1.0)
}

/// Opacity of the expanded content: arrives in the second half.
fn reveal(t: f64) -> f64 {
    ((t - 0.45) / 0.55).clamp(0.0, 1.0)
}

/// Expanded content settles upwards into place.
fn rise(full: f64) -> f64 {
    (1.0 - full) * -8.0
}

fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

pub fn reduce_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// The screen with a notch, else the main one, and the size of the notch.
fn target_screen(mtm: MainThreadMarker) -> Option<(NSRect, NSSize)> {
    let screens = NSScreen::screens(mtm);
    if let Some(s) = screens.iter().find(|s| s.safeAreaInsets().top > 0.0) {
        let sides = s.auxiliaryTopLeftArea().size.width + s.auxiliaryTopRightArea().size.width;
        let notch = NSSize::new(s.frame().size.width - sides, s.safeAreaInsets().top);
        return Some((s.frame(), notch));
    }
    Some((screens.firstObject()?.frame(), NSSize::new(20.0, 28.0)))
}

/// Runs `f` on the main run loop until it returns false.
pub fn repeat(interval: f64, f: impl Fn() -> bool + 'static) {
    let block = RcBlock::new(move |timer: NonNull<NSTimer>| {
        if !f() {
            unsafe { timer.as_ref() }.invalidate();
        }
    });
    unsafe {
        let timer = NSTimer::timerWithTimeInterval_repeats_block(interval, true, &block);
        // Common modes: keep running while the context menu is open.
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_changes_are_told_once() {
        assert!(limit_change(79.0, 80.0) == Some(Topic::Limit));
        assert!(limit_change(80.0, 94.0).is_none());
        assert!(limit_change(70.0, 96.0) == Some(Topic::Limit));
        assert!(limit_change(96.0, 0.0) == Some(Topic::Reset));
        assert!(limit_change(40.0, 0.0).is_none());
    }

    #[test]
    fn longest_count_stays_beside_the_notch() {
        let room = rect(0.0, 0.0, 500.0, 16.0);
        let width = text("888.8M", room, 12.0, true, &gray(1.0, 1.0), NSTextAlignment::Right);
        assert!(width > 30.0 && 13.0 + width + 20.0 + 4.0 <= WING, "{width}");
    }
}
