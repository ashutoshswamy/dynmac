//! Preferences, and the window to change them.

use crate::usage::Kind;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained, runtime::AnyObject, sel,
};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use std::{cell::RefCell, time::Duration};

const SOUNDS: [&str; 15] = [
    "None", "Basso", "Blow", "Bottle", "Frog", "Funk", "Glass", "Hero", "Morse", "Ping", "Pop",
    "Purr", "Sosumi", "Submarine", "Tink",
];
const SECONDS: [isize; 5] = [3, 6, 10, 15, 30];

pub const SOUND_DONE: &str = "soundDone";
pub const SOUND_ASK: &str = "soundAsk";
pub const ALERT_DONE: &str = "alertDone";
pub const ALERT_ASK: &str = "alertAsk";
pub const ALERT_LIMITS: &str = "alertLimits";
pub const ALERT_SONG: &str = "alertSong";
pub const CHART: &str = "chart";
const ALERT_SECONDS: &str = "alertSeconds";
const WIDTH: &str = "panelWidth";
const AGENTS: [&str; 4] = ["showClaude", "showCodex", "showOpenCode", "showAntigravity"];

fn defaults() -> Retained<NSUserDefaults> {
    NSUserDefaults::standardUserDefaults()
}

/// Call once, before anything reads a setting.
pub fn register(mtm: MainThreadMarker) {
    let on = NSNumber::new_bool(true);
    let mut values: Vec<(&str, Retained<AnyObject>)> = [
        ALERT_DONE, ALERT_ASK, ALERT_LIMITS, ALERT_SONG, CHART,
    ]
    .into_iter()
    .chain(AGENTS)
    .map(|key| (key, on.clone().into()))
    .collect();
    values.push((SOUND_DONE, NSString::from_str("Glass").into()));
    values.push((SOUND_ASK, NSString::from_str("Ping").into()));
    values.push((ALERT_SECONDS, NSNumber::new_isize(6).into()));
    values.push((WIDTH, NSNumber::new_f64(372.0).into()));

    let keys: Vec<_> = values.iter().map(|(key, _)| NSString::from_str(key)).collect();
    let keys: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
    let objects: Vec<&AnyObject> = values.iter().map(|(_, value)| &**value).collect();
    let values = NSDictionary::from_slices(&keys, &objects);
    unsafe { defaults().registerDefaults(&values) };
    // The window's changes wait for its Save button.
    let controller = NSUserDefaultsController::sharedUserDefaultsController(mtm);
    unsafe { controller.setInitialValues(Some(&values)) };
    controller.setAppliesImmediately(false);
}

pub fn on(key: &str) -> bool {
    defaults().boolForKey(&NSString::from_str(key))
}

pub fn shows(kind: Kind) -> bool {
    on(AGENTS[kind as usize])
}

pub fn alert_time() -> Duration {
    let seconds = defaults().integerForKey(&NSString::from_str(ALERT_SECONDS));
    Duration::from_secs(seconds.clamp(1, 60) as u64)
}

pub fn panel_width() -> f64 {
    defaults().doubleForKey(&NSString::from_str(WIDTH)).clamp(352.0, 480.0).round()
}

/// Plays the sound chosen for `key`, if any.
pub fn play(key: &str) {
    if let Some(name) = defaults().stringForKey(&NSString::from_str(key))
        && let Some(sound) = NSSound::soundNamed(&name)
    {
        sound.stop(); // Otherwise a sound still playing ignores `play`.
        sound.play();
    }
}

pub struct Ivars {
    window: RefCell<Option<Retained<NSWindow>>>,
    login: RefCell<Option<Retained<NSButton>>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct Settings;

    impl Settings {
        #[unsafe(method(show:))]
        fn show(&self, _sender: Option<&AnyObject>) {
            self.open();
        }

        #[unsafe(method(save:))]
        fn save(&self, _sender: Option<&AnyObject>) {
            let mtm = self.mtm();
            unsafe { NSUserDefaultsController::sharedUserDefaultsController(mtm).save(None) };
            if let Some(login) = &*self.ivars().login.borrow()
                && let Err(error) = set_login(login.state())
            {
                login.setState(login_state());
                NSAlert::alertWithError(&error, mtm).runModal();
                return;
            }
            if let Some(window) = &*self.ivars().window.borrow() {
                window.close();
            }
        }

        /// Shows the defaults; like any change, they count once saved.
        #[unsafe(method(reset:))]
        fn reset(&self, _sender: Option<&AnyObject>) {
            let controller = NSUserDefaultsController::sharedUserDefaultsController(self.mtm());
            unsafe { controller.revertToInitialValues(None) };
            if let Some(login) = &*self.ivars().login.borrow() {
                login.setState(NSControlStateValueOff);
            }
        }

        #[unsafe(method(preview:))]
        fn preview(&self, sender: &NSPopUpButton) {
            let name = sender.titleOfSelectedItem();
            if let Some(sound) = name.and_then(|n| NSSound::soundNamed(&n)) {
                sound.stop();
                sound.play();
            }
        }
    }
);

fn login_state() -> NSControlStateValue {
    if unsafe { SMAppService::mainAppService().status() } == SMAppServiceStatus::Enabled {
        NSControlStateValueOn
    } else {
        NSControlStateValueOff
    }
}

fn set_login(state: NSControlStateValue) -> Result<(), Retained<NSError>> {
    if state == login_state() {
        return Ok(());
    }
    let service = unsafe { SMAppService::mainAppService() };
    if state == NSControlStateValueOn {
        unsafe { service.registerAndReturnError() }
    } else {
        unsafe { service.unregisterAndReturnError() }
    }
}

impl Settings {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars { window: Default::default(), login: Default::default() });
        unsafe { msg_send![super(this), init] }
    }

    fn open(&self) {
        let mtm = self.mtm();
        let open = self.ivars().window.borrow().clone().filter(|w| w.isVisible());
        let window = open.unwrap_or_else(|| {
            // Changes that were never saved are dropped.
            unsafe { NSUserDefaultsController::sharedUserDefaultsController(mtm).revert(None) };
            let window = self.build(mtm);
            window.center();
            self.ivars().window.replace(Some(window.clone()));
            window
        });
        NSApplication::sharedApplication(mtm).activate();
        window.makeKeyAndOrderFront(None);
        window.orderFrontRegardless();
    }

    pub fn build(&self, mtm: MainThreadMarker) -> Retained<NSWindow> {
        const LABELS: f64 = 130.0;
        const CONTROLS: f64 = 230.0;
        /// Room for the buttons at the bottom.
        const FOOTER: f64 = 48.0;
        let grid = NSGridView::gridViewWithNumberOfColumns_rows(2, 0, mtm);
        grid.setColumnSpacing(10.0);
        grid.setRowSpacing(8.0);
        let row = |label: &str, control: &NSView, gap: bool| {
            let label = NSTextField::labelWithString(&NSString::from_str(label), mtm);
            let row = grid.addRowWithViews(&NSArray::from_slice(&[&**label as &NSView, control]));
            row.setRowAlignment(NSGridRowAlignment::FirstBaseline);
            if gap {
                row.setTopPadding(12.0);
            }
        };

        let login = self.checkbox("Start at login", mtm);
        login.setState(login_state());
        row("General:", &login, false);
        self.ivars().login.replace(Some(login));

        for (i, kind) in Kind::ALL.into_iter().enumerate() {
            let show = self.checkbox(kind.name(), mtm);
            bind(&show, "value", AGENTS[i], mtm);
            row(if i == 0 { "Show:" } else { "" }, &show, i == 0);
        }
        let chart = self.checkbox("Tokens of the last 7 days", mtm);
        bind(&chart, "value", CHART, mtm);
        row("", &chart, false);
        let width = NSSlider::new(mtm);
        width.setMinValue(352.0);
        width.setMaxValue(480.0);
        bind(&width, "value", WIDTH, mtm);
        size(&width, CONTROLS);
        row("Panel width:", &width, false);

        let alerts = [
            (ALERT_DONE, "A task is done"),
            (ALERT_ASK, "An agent needs you"),
            (ALERT_LIMITS, "A limit is near or has reset"),
            (ALERT_SONG, "A new song starts"),
        ];
        for (i, (key, title)) in alerts.into_iter().enumerate() {
            let alert = self.checkbox(title, mtm);
            bind(&alert, "value", key, mtm);
            row(if i == 0 { "Drop down when:" } else { "" }, &alert, i == 0);
        }
        let seconds = NSPopUpButton::new(mtm);
        for s in SECONDS {
            seconds.addItemWithTitle(&NSString::from_str(&format!("{s} seconds")));
            if let Some(item) = seconds.lastItem() {
                item.setTag(s);
            }
        }
        bind(&seconds, "selectedTag", ALERT_SECONDS, mtm);
        row("Stay open for:", &seconds, false);

        for (i, (key, label)) in
            [(SOUND_DONE, "Sound when done:"), (SOUND_ASK, "When needed:")].into_iter().enumerate()
        {
            let sound = NSPopUpButton::new(mtm);
            for name in SOUNDS {
                sound.addItemWithTitle(&NSString::from_str(name));
            }
            bind(&sound, "selectedValue", key, mtm);
            unsafe {
                sound.setTarget(Some(self));
                sound.setAction(Some(sel!(preview:)));
            }
            row(label, &sound, i == 0);
        }

        let labels = grid.columnAtIndex(0);
        labels.setXPlacement(NSGridCellPlacement::Trailing);
        labels.setWidth(LABELS);
        grid.columnAtIndex(1).setWidth(CONTROLS);

        let fit = grid.fittingSize();
        let margin = 24.0;
        let content = NSSize::new(fit.width + 2.0 * margin, fit.height + 2.0 * margin + FOOTER);
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::ZERO, content),
                NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str("dynmac Settings"));
        let view = NSView::new(mtm);
        view.addSubview(&grid);
        window.setContentView(Some(&view));
        grid.setFrame(NSRect::new(NSPoint::new(margin, margin + FOOTER), fit));

        let button = |title: &str, action| {
            let title = NSString::from_str(title);
            let button =
                unsafe { NSButton::buttonWithTitle_target_action(&title, Some(self), Some(action), mtm) };
            view.addSubview(&button);
            button
        };
        let reset = button("Reset to Defaults", sel!(reset:));
        reset.setFrameOrigin(NSPoint::new(margin, margin));
        let save = button("Save", sel!(save:));
        save.setKeyEquivalent(&NSString::from_str("\r"));
        let size = NSSize::new(80.0, save.frame().size.height);
        save.setFrame(NSRect::new(NSPoint::new(content.width - margin - size.width, margin), size));
        window
    }

    fn checkbox(&self, title: &str, mtm: MainThreadMarker) -> Retained<NSButton> {
        let title = NSString::from_str(title);
        unsafe { NSButton::checkboxWithTitle_target_action(&title, None, None, mtm) }
    }
}

fn size(view: &NSView, width: f64) {
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    view.widthAnchor().constraintEqualToConstant(width).setActive(true);
}

/// Ties a control to a preference in both directions.
fn bind(control: &NSView, property: &str, key: &str, mtm: MainThreadMarker) {
    let controller = NSUserDefaultsController::sharedUserDefaultsController(mtm);
    let path = NSString::from_str(&format!("values.{key}"));
    let property = NSString::from_str(property);
    let options: Option<&AnyObject> = None;
    let _: () = unsafe {
        msg_send![control, bind: &*property, toObject: &*controller, withKeyPath: &*path, options: options]
    };
}
