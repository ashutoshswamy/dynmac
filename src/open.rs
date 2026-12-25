//! Brings the user to a session, in the app it runs in.

use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSString;
use std::{path::PathBuf, process::Command, thread, time::Duration};

const VSCODE: &str = "com.microsoft.VSCode";
const TERMINALS: [&str; 7] = [
    "com.googlecode.iterm2",
    "com.mitchellh.ghostty",
    "dev.warp.Warp-Stable",
    "net.kovidgoyal.kitty",
    "com.github.wez.wezterm",
    "org.alacritty",
    "com.apple.Terminal",
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum App {
    #[default]
    Terminal,
    VsCode,
    ClaudeDesktop,
    CodexDesktop,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub app: App,
    pub folder: Option<PathBuf>,
    pub session: String,
}

pub fn running(bundle: &str) -> bool {
    let id = NSString::from_str(bundle);
    !NSRunningApplication::runningApplicationsWithBundleIdentifier(&id).is_empty()
}

pub fn app(bundle: &str) {
    launch(&["-b", bundle]);
}

pub fn place(place: Place, claude: bool) {
    thread::spawn(move || match place.app {
        App::ClaudeDesktop => app("com.anthropic.claudefordesktop"),
        App::CodexDesktop => app("com.openai.codex"),
        App::Terminal => match TERMINALS.into_iter().find(|t| running(t)) {
            // Terminals offer no common way to pick a tab, so this stops at the app.
            Some(terminal) => app(terminal),
            None => folder(&place),
        },
        App::VsCode => {
            folder(&place);
            // The id goes into a URL, so let nothing but an id through.
            if claude && place.session.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
                // The extension opens the chat in the front window; let that window arrive.
                thread::sleep(Duration::from_millis(700));
                launch(&[&format!("vscode://anthropic.claude-code/open?session={}", place.session)]);
            }
        }
    });
}

fn folder(place: &Place) {
    match place.folder.as_ref().filter(|f| f.is_dir()) {
        Some(folder) => launch(&["-b", VSCODE, &folder.to_string_lossy()]),
        None => app(VSCODE),
    }
}

fn launch(args: &[&str]) {
    let _ = Command::new("/usr/bin/open").args(args).status();
}
