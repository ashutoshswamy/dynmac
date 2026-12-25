//! Spotify and Apple Music, through their AppleScript interfaces.

use crate::open::running;
use objc2_foundation::{NSData, NSString, NSURL};
use std::{env, fs, process, process::Command};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Source {
    #[default]
    Spotify,
    Music,
}

impl Source {
    pub fn bundle(self) -> &'static str {
        match self {
            Source::Spotify => "com.spotify.client",
            Source::Music => "com.apple.Music",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Source::Spotify => "Spotify",
            Source::Music => "Music",
        }
    }

    fn other(self) -> Self {
        match self {
            Source::Spotify => Source::Music,
            Source::Music => Source::Spotify,
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Track {
    pub source: Source,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub duration: f64,
    pub position: f64,
    /// Identifies the cover: a web address for Spotify, a track id for Music.
    pub art: String,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub enum Player {
    #[default]
    Idle,
    /// macOS Automation permission was refused.
    Denied(Source),
    Track(Track),
}

/// The state of whichever app is playing; `last` is the one shown before.
pub fn poll(last: Source) -> Player {
    let first = read(last);
    if matches!(&first, Player::Track(t) if t.playing) {
        return first;
    }
    let second = read(last.other());
    match (&first, &second) {
        (_, Player::Track(t)) if t.playing => second,
        (Player::Track(_), _) => first,
        (_, Player::Track(_)) => second,
        (Player::Denied(_), _) => first,
        _ => second,
    }
}

fn read(source: Source) -> Player {
    // Checked first because `tell` would launch the app.
    if !running(source.bundle()) {
        return Player::Idle;
    }
    // Spotify counts in milliseconds, Music in seconds.
    let (duration, art) = match source {
        Source::Spotify => ("duration of t", "artwork url of t"),
        Source::Music => ("(duration of t) * 1000 div 1", "persistent ID of t"),
    };
    let script = format!(
        r#"if player state is stopped then return ""
set t to current track
set art to ""
set len to 0
try
set art to {art}
end try
try
set len to {duration}
end try
return (player state as text) & linefeed & (name of t) & linefeed & (artist of t) & linefeed & len & linefeed & ((player position) * 1000 div 1) & linefeed & art"#
    );
    match tell(source, &script) {
        Ok(out) => parse(source, &out).map_or(Player::Idle, Player::Track),
        Err(error) if error.contains("-1743") => Player::Denied(source),
        Err(error) => {
            eprintln!("{}: {}", source.name(), error.trim());
            Player::Idle
        }
    }
}

fn parse(source: Source, out: &str) -> Option<Track> {
    let mut l = out.lines();
    Some(Track {
        source,
        playing: l.next()? == "playing",
        title: l.next()?.to_owned(),
        artist: l.next()?.to_owned(),
        duration: l.next()?.parse::<f64>().ok()? / 1000.0,
        position: l.next()?.parse::<f64>().ok()? / 1000.0,
        art: l.next().unwrap_or_default().to_owned(),
    })
}

fn tell(source: Source, body: &str) -> Result<String, String> {
    let script = format!("tell application id \"{}\"\n{body}\nend tell", source.bundle());
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    }
}

/// What the controls can ask for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Play,
    Pause,
    Next,
    Previous,
    Seek(f64),
}

pub fn send(source: Source, command: Action) {
    if !running(source.bundle()) {
        return;
    }
    let script = match command {
        Action::Play => "play".to_owned(),
        Action::Pause => "pause".to_owned(),
        Action::Next => "next track".to_owned(),
        Action::Previous => "previous track".to_owned(),
        Action::Seek(seconds) => format!("set player position to {seconds:.2}"),
    };
    if let Err(error) = tell(source, &script) {
        eprintln!("{}: {}", source.name(), error.trim());
    }
}

/// None if it could not be loaded, for example while offline.
pub fn artwork(track: &Track) -> Option<Vec<u8>> {
    match track.source {
        Source::Spotify if track.art.starts_with("https://") => {
            let url = NSURL::URLWithString(&NSString::from_str(&track.art))?;
            Some(NSData::dataWithContentsOfURL(&url)?.to_vec())
        }
        Source::Spotify => None,
        Source::Music => {
            // osascript can only print text, so the picture goes through a file.
            let file = env::temp_dir().join(format!("dynmac-{}.art", process::id()));
            let script = format!(
                r#"set d to raw data of artwork 1 of current track
set f to open for access (POSIX file "{}") with write permission
set eof f to 0
write d to f
close access f"#,
                file.display()
            );
            let bytes = tell(Source::Music, &script).ok().and_then(|_| fs::read(&file).ok());
            let _ = fs::remove_file(&file);
            bytes
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_state() {
        let t = parse(Source::Spotify, "playing\nSong\nBand\n200000\n42500\nhttps://x/y\n").unwrap();
        assert!(t.playing);
        assert_eq!((t.title.as_str(), t.duration, t.position), ("Song", 200.0, 42.5));
        assert_eq!(t.art, "https://x/y");
        assert_eq!(parse(Source::Spotify, "\n"), None);
    }
}
