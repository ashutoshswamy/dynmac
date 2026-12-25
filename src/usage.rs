//! Today's tokens and the state of every task, read from the agents' local data.

use crate::{
    databases::{Antigravity, OpenCode},
    hook::Ask,
    open::{App, Place},
};
use chrono::{DateTime, Local, NaiveDate, Utc};
use serde_json::Value;
use std::{
    collections::HashMap,
    env,
    fs::{self, File},
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

pub const DAY: Duration = Duration::from_secs(24 * 3600);
/// A task silent for this long was most likely killed.
const STALLED: Duration = Duration::from_secs(10 * 60);
/// The same for one that waits for the user, who may be away.
const ABANDONED: Duration = Duration::from_secs(2 * 3600);
/// How long a finished task stays listed, in milliseconds.
const RECENT: i64 = 30 * 60 * 1000;
/// Hooks also fire for requests that settle themselves; those are gone by then.
const ASK_DELAY: i64 = 1500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Claude,
    Codex,
    OpenCode,
    Antigravity,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Claude, Kind::Codex, Kind::OpenCode, Kind::Antigravity];

    pub fn name(self) -> &'static str {
        ["Claude Code", "Codex", "OpenCode", "Antigravity"][self as usize]
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Tokens {
    /// Uncached input + cache writes + output.
    pub used: u64,
    pub cached: u64,
}

impl std::ops::AddAssign for Tokens {
    fn add_assign(&mut self, other: Self) {
        self.used += other.used;
        self.cached += other.cached;
    }
}

pub type Daily = HashMap<NaiveDate, Tokens>;

/// Times are Unix milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Waiting { at: i64, tool: String },
    Running { since: i64 },
    Done { at: i64, took: i64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub state: State,
    pub project: String,
    pub place: Place,
}

#[derive(Clone, Debug)]
pub struct Agent {
    pub kind: Kind,
    pub tokens: Tokens,
    /// Waiting first, then running, then recently finished; newest first in each.
    pub tasks: Vec<Task>,
}

impl Agent {
    /// Tasks that are not finished.
    pub fn active(&self) -> impl Iterator<Item = &Task> {
        self.tasks.iter().filter(|t| !matches!(t.state, State::Done { .. }))
    }

    pub fn running(&self) -> bool {
        self.tasks.iter().any(|t| matches!(t.state, State::Running { .. }))
    }
}

/// The current turn of one session.
#[derive(Default)]
pub struct Session {
    pub id: String,
    pub app: App,
    /// Where the session was started.
    pub folder: Option<PathBuf>,
    /// The last project folder it moved to.
    cwd: Option<PathBuf>,
    since: Option<i64>,
    /// When the last turn finished and how long it took.
    done: Option<(i64, i64)>,
    asked: Option<Ask>,
    /// Time of the last logged message.
    last: i64,
    pub quiet: Duration,
}

impl Session {
    pub fn start(&mut self, at: i64) {
        self.since.get_or_insert(at);
    }

    pub fn finish(&mut self, at: i64) {
        if let Some(since) = self.since.take() {
            self.done = Some((at, at - since));
        }
    }

    /// Interrupted or failed: over, but not done.
    pub fn stop(&mut self) {
        self.since = None;
    }

    pub fn enter(&mut self, cwd: &str) {
        let cwd = PathBuf::from(cwd);
        let hidden = cwd.iter().any(|part| part.to_string_lossy().starts_with('.'));
        if !hidden && Some(&cwd) != env::home_dir().as_ref() {
            self.cwd = Some(cwd.clone());
        }
        self.folder.get_or_insert(cwd);
    }

    #[cfg(test)]
    pub fn turn(&self) -> (Option<i64>, Option<(i64, i64)>) {
        (self.since, self.done)
    }

    /// The folder it was started in, unless that is just the home folder.
    fn project(&self) -> String {
        let folder = match &self.folder {
            Some(f) if Some(f) == env::home_dir().as_ref() => self.cwd.as_ref().or(Some(f)),
            folder => folder.as_ref(),
        };
        let name = folder.and_then(|f| f.file_name());
        name.map_or_else(|| "unknown folder".to_owned(), |n| n.to_string_lossy().into_owned())
    }

    fn state(&self, asks: &HashMap<String, Ask>, now: i64) -> Option<State> {
        let hooked = asks.get(&self.id).filter(|a| a.at > self.last && now - a.at > ASK_DELAY);
        if let Some(ask) = self.asked.as_ref().or(hooked)
            && self.quiet < ABANDONED
        {
            return Some(State::Waiting { at: ask.at, tool: ask.tool.clone() });
        }
        if let Some(since) = self.since
            && self.quiet < STALLED
        {
            return Some(State::Running { since });
        }
        let (at, took) = self.done?;
        (now - at < RECENT).then_some(State::Done { at, took })
    }
}

pub type Sessions = HashMap<PathBuf, Session>;

fn tasks(sessions: &Sessions, asks: &HashMap<String, Ask>, now: i64) -> Vec<Task> {
    let mut tasks: Vec<_> = sessions
        .values()
        .filter_map(|s| {
            Some(Task {
                state: s.state(asks, now)?,
                project: s.project(),
                place: Place { app: s.app, folder: s.folder.clone(), session: s.id.clone() },
            })
        })
        .collect();
    tasks.sort_by_key(|t| match t.state {
        State::Waiting { at, .. } => (0, -at),
        State::Running { since } => (1, -since),
        State::Done { at, .. } => (2, -at),
    });
    tasks
}

/// Follows everything written within `max_age`.
pub struct Tracker {
    max_age: Duration,
    day: NaiveDate,
    offsets: HashMap<PathBuf, u64>,
    claude: HashMap<String, (NaiveDate, Tokens)>,
    claude_sessions: Sessions,
    codex: Codex,
    opencode: OpenCode,
    antigravity: Antigravity,
}

#[derive(Default)]
struct Codex {
    daily: Daily,
    /// Last cumulative totals seen in each session file.
    totals: HashMap<PathBuf, Tokens>,
    sessions: Sessions,
}

impl Tracker {
    pub fn new(max_age: Duration) -> Self {
        Tracker {
            max_age,
            day: Local::now().date_naive(),
            offsets: Default::default(),
            claude: Default::default(),
            claude_sessions: Default::default(),
            codex: Default::default(),
            opencode: Default::default(),
            antigravity: Default::default(),
        }
    }

    /// Reads what is new. The result has one entry per `Kind`, in order.
    pub fn poll(&mut self, home: &Path, asks: &HashMap<String, Ask>) -> [Agent; 4] {
        if Local::now().date_naive() != self.day {
            // New day: forget everything and rescan.
            *self = Tracker::new(self.max_age);
        }

        let ages = self.scan(&home.join(".claude/projects"), Self::claude_line);
        set_quiet(&mut self.claude_sessions, &ages);
        let ages = self.scan(&home.join(".codex/sessions"), |t, path, line| t.codex.line(path, line));
        set_quiet(&mut self.codex.sessions, &ages);
        self.opencode.poll(home, self.max_age);
        self.antigravity.poll(home, self.max_age);

        let now = Utc::now().timestamp_millis();
        let daily = self.daily();
        let sessions = [
            &self.claude_sessions,
            &self.codex.sessions,
            &self.opencode.sessions,
            &self.antigravity.sessions,
        ];
        Kind::ALL.map(|kind| Agent {
            kind,
            tokens: daily[kind as usize].get(&self.day).copied().unwrap_or_default(),
            tasks: tasks(sessions[kind as usize], asks, now),
        })
    }

    /// Tokens per day, one entry per `Kind`.
    pub fn daily(&self) -> [Daily; 4] {
        let mut claude = Daily::new();
        for (day, tokens) in self.claude.values() {
            *claude.entry(*day).or_default() += *tokens;
        }
        [
            claude,
            self.codex.daily.clone(),
            self.opencode.daily.clone(),
            self.antigravity.daily(),
        ]
    }

    /// Feeds newly appended lines to `parse`; returns how long each file has been quiet.
    fn scan(
        &mut self,
        root: &Path,
        parse: impl Fn(&mut Self, &Path, &str),
    ) -> HashMap<PathBuf, Duration> {
        let mut files = Vec::new();
        walk(root, "jsonl", self.max_age, &mut files);
        for (path, _) in &files {
            let mut offset = self.offsets.get(path).copied().unwrap_or(0);
            let Ok(file) = File::open(path) else { continue };
            if file.metadata().is_ok_and(|m| m.len() <= offset) {
                continue;
            }
            let mut reader = BufReader::new(file);
            if reader.seek(SeekFrom::Start(offset)).is_err() {
                continue;
            }
            let mut buf = Vec::new();
            while reader.read_until(b'\n', &mut buf).is_ok_and(|n| n > 0) {
                if buf.last() != Some(&b'\n') {
                    break; // Half-written line: retry on the next poll.
                }
                offset += buf.len() as u64;
                parse(self, path, &String::from_utf8_lossy(&buf));
                buf.clear();
            }
            self.offsets.insert(path.clone(), offset);
        }
        files.into_iter().collect()
    }

    fn claude_line(&mut self, path: &Path, line: &str) {
        if !line.contains(r#""type":"assistant""#) && !line.contains(r#""type":"user""#) {
            return;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else { return };
        let subagent = v["isSidechain"] == true || path.iter().any(|p| p == "subagents");
        if !subagent && (v["type"] == "assistant" || v["type"] == "user") {
            claude_turn(session(&mut self.claude_sessions, path), &v);
        }

        if v["type"] != "assistant" {
            return;
        }
        let Some(day) = millis(&v["timestamp"]).and_then(day_of) else { return };
        let (Some(id), u) = (v["message"]["id"].as_str(), &v["message"]["usage"]) else { return };
        let tokens = Tokens {
            used: num(u, "input_tokens")
                + num(u, "cache_creation_input_tokens")
                + num(u, "output_tokens"),
            cached: num(u, "cache_read_input_tokens"),
        };
        // A message is logged once per content block; the last entry is the most complete.
        self.claude.insert(id.to_owned(), (day, tokens));
    }
}

/// The entry for a log file. Both agents end the file name with the session id.
fn session<'a>(sessions: &'a mut Sessions, path: &Path) -> &'a mut Session {
    sessions.entry(path.to_owned()).or_insert_with(|| {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let id = stem.get(stem.len().saturating_sub(36)..).unwrap_or_default().to_owned();
        Session { id, ..Default::default() }
    })
}

fn claude_turn(session: &mut Session, v: &Value) {
    let Some(at) = millis(&v["timestamp"]) else { return };
    session.last = session.last.max(at);
    session.asked = None;
    if let Some(cwd) = v["cwd"].as_str() {
        session.enter(cwd);
    }
    match v["entrypoint"].as_str() {
        Some("claude-vscode") => session.app = App::VsCode,
        Some("claude-desktop") => session.app = App::ClaudeDesktop,
        _ => {}
    }

    let content = &v["message"]["content"];
    let blocks = || content.as_array().into_iter().flatten();
    if v["type"] == "assistant" {
        match v["message"]["stop_reason"].as_str() {
            _ if v["isApiErrorMessage"] == true => session.stop(),
            Some("end_turn" | "stop_sequence") => session.finish(at),
            Some("max_tokens" | "refusal") => session.stop(),
            _ => session.start(at),
        }
        // These two always wait for the user, so they need no hook.
        session.asked = blocks()
            .filter_map(|b| b["name"].as_str())
            .find(|name| ["AskUserQuestion", "ExitPlanMode"].contains(name))
            .map(|tool| Ask { at, tool: tool.to_owned() });
        return;
    }
    match content.as_str().or_else(|| blocks().find_map(|b| b["text"].as_str())) {
        Some(t) if t.starts_with("[Request interrupted") => session.stop(),
        // Text in tags is injected, for example the output of a local command.
        Some(t) if !t.starts_with('<') && v["isMeta"] != true => session.start(at),
        _ => {}
    }
}

impl Codex {
    fn line(&mut self, path: &Path, line: &str) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { return };
        let Some(at) = millis(&v["timestamp"]) else { return };
        let p = &v["payload"];
        let session = session(&mut self.sessions, path);
        if v["type"] == "session_meta" {
            if let Some(cwd) = p["cwd"].as_str() {
                session.enter(cwd);
            }
            session.app = match (p["originator"].as_str(), p["source"].as_str()) {
                (Some(o), _) if o.to_lowercase().contains("desktop") => App::CodexDesktop,
                (_, Some("vscode")) => App::VsCode,
                _ => App::Terminal,
            };
            return;
        }
        if v["type"] == "response_item" {
            session.last = session.last.max(at);
            session.asked = (p["name"] == "request_user_input")
                .then(|| Ask { at, tool: "AskUserQuestion".to_owned() });
            return;
        }
        match p["type"].as_str() {
            Some("task_started") => session.start(at),
            Some("task_complete") => session.finish(at),
            Some("turn_aborted") => session.stop(),
            _ => {}
        }

        let total = &p["info"]["total_token_usage"];
        if total.is_object() {
            let cached = num(total, "cached_input_tokens");
            let now = Tokens {
                used: num(total, "input_tokens").saturating_sub(cached) + num(total, "output_tokens"),
                cached,
            };
            // Totals are cumulative and get repeated, so count only the increase.
            let prev = self.totals.insert(path.to_owned(), now).unwrap_or_default();
            if let Some(day) = day_of(at) {
                *self.daily.entry(day).or_default() += Tokens {
                    used: now.used.saturating_sub(prev.used),
                    cached: now.cached.saturating_sub(prev.cached),
                };
            }
        }
    }
}

fn set_quiet(sessions: &mut Sessions, ages: &HashMap<PathBuf, Duration>) {
    for (path, session) in sessions {
        session.quiet = ages.get(path).copied().unwrap_or(Duration::MAX);
    }
}

fn millis(timestamp: &Value) -> Option<i64> {
    Some(DateTime::parse_from_rfc3339(timestamp.as_str()?).ok()?.timestamp_millis())
}

pub fn day_of(millis: i64) -> Option<NaiveDate> {
    Some(DateTime::from_timestamp_millis(millis)?.with_timezone(&Local).date_naive())
}

pub fn num(v: &Value, key: &str) -> u64 {
    v[key].as_u64().unwrap_or(0)
}

/// Time since the file was last written.
pub fn age(path: &Path) -> Option<Duration> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    Some(SystemTime::now().duration_since(modified).unwrap_or_default())
}

pub fn walk(dir: &Path, extension: &str, max_age: Duration, out: &mut Vec<(PathBuf, Duration)>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            walk(&path, extension, max_age, out);
        } else if path.extension().is_some_and(|e| e == extension)
            && let Some(age) = age(&path)
            && age < max_age
        {
            out.push((path, age));
        }
    }
}

/// 950, 12.3K, 4.5M
pub fn human(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..999_950 => format!("{:.1}K", n as f64 / 1e3),
        999_950..999_950_000 => format!("{:.1}M", n as f64 / 1e6),
        _ => format!("{:.1}B", n as f64 / 1e9),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(seconds: i64) -> String {
        DateTime::from_timestamp(seconds, 0).unwrap().to_rfc3339()
    }

    #[test]
    fn claude_dedupes_messages_and_splits_days() {
        let line = |id: &str, day: i64, out: u64| {
            json!({"type": "assistant", "timestamp": at(day * 86400), "message": {"id": id, "usage": {
                "input_tokens": 1, "cache_creation_input_tokens": 10,
                "cache_read_input_tokens": 100, "output_tokens": out,
            }}})
            .to_string()
        };
        let mut t = Tracker::new(DAY);
        t.claude_line(Path::new("x"), &line("a", 10, 5));
        t.claude_line(Path::new("x"), &line("a", 10, 9));
        t.claude_line(Path::new("x"), &line("b", 12, 5));
        let daily = &t.daily()[0];
        assert_eq!(daily[&day_of(10 * 86_400_000).unwrap()], Tokens { used: 20, cached: 100 });
        assert_eq!(daily[&day_of(12 * 86_400_000).unwrap()], Tokens { used: 16, cached: 100 });
    }

    #[test]
    fn codex_counts_only_the_increase() {
        let line = |day: i64, input: u64| {
            json!({"timestamp": at(day * 86400), "type": "event_msg", "payload": {
                "type": "token_count", "info": {"total_token_usage": {
                    "input_tokens": input, "cached_input_tokens": 10, "output_tokens": 5,
                }},
            }})
            .to_string()
        };
        let (mut c, p) = (Codex::default(), Path::new("x"));
        c.line(p, &line(10, 100));
        c.line(p, &line(12, 150));
        c.line(p, &line(12, 150));
        assert_eq!(c.daily[&day_of(12 * 86_400_000).unwrap()], Tokens { used: 50, cached: 0 });
    }

    #[test]
    fn claude_turns() {
        let mut s = Session::default();
        let mut feed = |sec: i64, kind: &str, message: Value| {
            let v = json!({"type": kind, "timestamp": at(sec), "cwd": "/a/dynmac", "message": message});
            claude_turn(&mut s, &v);
            (s.since, s.done, s.asked.is_some())
        };
        let end = || json!({"stop_reason": "end_turn"});
        assert_eq!(feed(1, "user", json!({"content": "<local-command-stdout>"})), (None, None, false));
        assert_eq!(feed(2, "user", json!({"content": "fix it"})), (Some(2000), None, false));
        let ask = json!({"stop_reason": "tool_use", "content": [{"type": "tool_use", "name": "AskUserQuestion"}]});
        assert_eq!(feed(3, "assistant", ask), (Some(2000), None, true));
        let answer = json!({"content": [{"type": "tool_result"}]});
        assert_eq!(feed(4, "user", answer), (Some(2000), None, false));
        assert_eq!(feed(9, "assistant", end()), (None, Some((9000, 7000)), false));
        // The same message's next block must not count as another task.
        assert_eq!(feed(10, "assistant", end()), (None, Some((9000, 7000)), false));
        feed(11, "user", json!({"content": "more"}));
        let interrupted = json!({"content": [{"type": "text", "text": "[Request interrupted by user]"}]});
        assert_eq!(feed(12, "user", interrupted), (None, Some((9000, 7000)), false));
        assert_eq!(s.project(), "dynmac");
    }

    #[test]
    fn hook_requests_end_with_the_next_message() {
        let mut s = Session { id: "s".into(), since: Some(1), last: 5, ..Default::default() };
        let asks = HashMap::from([("s".to_owned(), Ask { at: 10, tool: "Bash".into() })]);
        assert_eq!(s.state(&asks, 100), Some(State::Running { since: 1 }));
        let waiting = State::Waiting { at: 10, tool: "Bash".into() };
        assert_eq!(s.state(&asks, 10 + ASK_DELAY + 1), Some(waiting));
        s.last = 20;
        assert_eq!(s.state(&asks, 10_000), Some(State::Running { since: 1 }));
    }

    #[test]
    fn lists_all_tasks_in_order_and_drops_stalled_ones() {
        let mut sessions = Sessions::new();
        sessions.insert("a".into(), Session { done: Some((5, 1)), ..Default::default() });
        sessions.insert("b".into(), Session { since: Some(2), ..Default::default() });
        sessions.insert("c".into(), Session { since: Some(3), ..Default::default() });
        let states = |s: &Sessions, now| -> Vec<State> {
            tasks(s, &HashMap::new(), now).into_iter().map(|t| t.state).collect()
        };
        let (b, c) = (State::Running { since: 2 }, State::Running { since: 3 });
        let done = State::Done { at: 5, took: 1 };
        assert_eq!(states(&sessions, 10), [c.clone(), b, done.clone()]);
        sessions.get_mut(Path::new("b")).unwrap().quiet = STALLED;
        assert_eq!(states(&sessions, 10), [c.clone(), done]);
        assert_eq!(states(&sessions, 10 + RECENT), [c]);
    }

    #[test]
    fn human_units() {
        assert_eq!(human(999), "999");
        assert_eq!(human(12_340), "12.3K");
        assert_eq!(human(999_960), "1.0M");
    }
}
