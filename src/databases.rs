//! Agents that keep their sessions in SQLite, read with the `sqlite3` that ships with macOS.

use crate::usage::{DAY, Daily, Session, Sessions, Tokens, age, day_of, num, walk};
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

fn wal(db: &Path) -> PathBuf {
    let mut wal = db.as_os_str().to_owned();
    wal.push("-wal");
    wal.into()
}

/// Last write to a database, including writes still in its log.
fn written(db: &Path) -> Option<SystemTime> {
    let modified = |p: &Path| fs::metadata(p).ok()?.modified().ok();
    modified(db).max(modified(&wal(db)))
}

fn quiet(db: &Path) -> Duration {
    let wal_age = age(&wal(db)).unwrap_or(Duration::MAX);
    age(db).unwrap_or(Duration::MAX).min(wal_age)
}

fn query(db: &Path, sql: &str) -> Option<Vec<Value>> {
    let mut uri = "file:".to_owned();
    for byte in db.to_str()?.bytes() {
        match byte {
            b'%' | b'?' | b'#' | b' ' => uri += &format!("%{byte:02X}"),
            _ => uri.push(byte as char),
        }
    }
    // Without its log, a database nobody has open cannot be read the normal way.
    uri += if wal(db).exists() { "?mode=ro" } else { "?immutable=1" };
    let out = Command::new("/usr/bin/sqlite3").args(["-readonly", "-json", &uri, sql]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    if out.stdout.iter().all(u8::is_ascii_whitespace) {
        return Some(Vec::new());
    }
    serde_json::from_slice(&out.stdout).ok()
}

#[derive(Default)]
pub struct OpenCode {
    read: Option<SystemTime>,
    pub daily: Daily,
    pub sessions: Sessions,
}

impl OpenCode {
    pub fn poll(&mut self, home: &Path, max_age: Duration) {
        let db = home.join(".local/share/opencode/opencode.db");
        let quiet = quiet(&db);
        for session in self.sessions.values_mut() {
            session.quiet = quiet;
        }
        let written = written(&db);
        if quiet > max_age || written == self.read {
            return;
        }
        let since = Utc::now().timestamp_millis() - max_age.as_millis() as i64;
        let sql = format!(
            "select m.session_id, s.directory, s.parent_id, m.data from message m \
             join session s on s.id = m.session_id \
             where m.time_created > {since} order by m.time_created, m.id"
        );
        if let Some(rows) = query(&db, &sql) {
            (self.daily, self.sessions) = opencode(&rows);
            for session in self.sessions.values_mut() {
                session.quiet = quiet;
            }
            self.read = written;
        }
    }
}

fn opencode(rows: &[Value]) -> (Daily, Sessions) {
    let (mut daily, mut sessions) = (Daily::new(), Sessions::new());
    for row in rows {
        let Some(m) = row["data"].as_str().and_then(|d| serde_json::from_str::<Value>(d).ok())
        else {
            continue;
        };
        let Some(created) = m["time"]["created"].as_i64() else { continue };
        let t = &m["tokens"];
        if let Some(day) = day_of(created) {
            *daily.entry(day).or_default() += Tokens {
                used: num(t, "input")
                    + num(t, "output")
                    + num(t, "reasoning")
                    + num(&t["cache"], "write"),
                cached: num(&t["cache"], "read"),
            };
        }
        let (Some(id), true) = (row["session_id"].as_str(), row["parent_id"].is_null()) else {
            continue;
        };
        let session = sessions.entry(id.into()).or_default();
        session.id = id.to_owned();
        if let Some(folder) = row["directory"].as_str() {
            session.enter(folder);
        }
        session.start(created);
        if m["role"] == "assistant" {
            match (m["time"]["completed"].as_i64(), m["finish"].as_str()) {
                _ if m["error"].is_object() => session.stop(),
                // More steps follow a tool call.
                (_, Some("tool-calls")) | (None, _) => {}
                (Some(at), _) => session.finish(at),
            }
        }
    }
    (daily, sessions)
}

#[derive(Default)]
pub struct Antigravity {
    read: HashMap<PathBuf, Option<SystemTime>>,
    conversations: HashMap<PathBuf, Daily>,
    pub sessions: Sessions,
}

impl Antigravity {
    pub fn daily(&self) -> Daily {
        let mut all = Daily::new();
        for (day, tokens) in self.conversations.values().flatten() {
            *all.entry(*day).or_default() += *tokens;
        }
        all
    }

    pub fn poll(&mut self, home: &Path, max_age: Duration) {
        let root = home.join(".gemini/antigravity-cli");
        let mut files = Vec::new();
        // One day more, as writes may still be in the log.
        walk(&root.join("conversations"), "db", max_age + DAY, &mut files);
        for (db, _) in files {
            // 15 is a model response; its metadata holds time and usage.
            let sql = "select hex(metadata) m from steps where step_type = 15";
            if self.changed(&db)
                && let Some(rows) = query(&db, sql)
            {
                self.conversations.insert(db.clone(), conversation(&rows));
            }
        }

        let db = root.join("conversation_summaries.db");
        let quiet = quiet(&db);
        if quiet < max_age && self.changed(&db) {
            let sql = "select conversation_id, status, last_modified_time, last_user_input_time, \
                       workspace_uris from conversation_summaries where parent_conversation_id = ''";
            if let Some(rows) = query(&db, sql) {
                self.sessions = rows.iter().filter_map(summary).collect();
            }
        }
        for session in self.sessions.values_mut() {
            session.quiet = quiet;
        }
    }

    fn changed(&mut self, db: &Path) -> bool {
        let written = written(db);
        self.read.insert(db.to_owned(), written) != Some(written)
    }
}

fn conversation(rows: &[Value]) -> Daily {
    let mut daily = Daily::new();
    for row in rows {
        let Some(bytes) = row["m"].as_str().and_then(unhex) else { continue };
        let at = field(&bytes, 1).and_then(|time| number(time, 1));
        let (Some(at), Some(usage)) = (at, field(&bytes, 9)) else { continue };
        let Some(day) = day_of(at as i64 * 1000) else { continue };
        let n = |id| number(usage, id).unwrap_or(0);
        *daily.entry(day).or_default() += Tokens { used: n(2) + n(3), cached: n(5) };
    }
    daily
}

fn summary(row: &Value) -> Option<(PathBuf, Session)> {
    let time = |key: &str| {
        let t = DateTime::parse_from_str(row[key].as_str()?, "%Y-%m-%d %H:%M:%S%.f%:z").ok()?;
        Some(t.timestamp_millis())
    };
    let id = row["conversation_id"].as_str()?;
    let mut session = Session::default();
    session.id = id.to_owned();
    let folders = serde_json::from_str::<Vec<String>>(row["workspace_uris"].as_str()?).ok()?;
    if let Some(folder) = folders.first().and_then(|f| f.strip_prefix("file://")) {
        session.enter(&folder.replace("%20", " "));
    }
    session.start(time("last_user_input_time")?);
    if row["status"] == "CASCADE_RUN_STATUS_IDLE" {
        session.finish(time("last_modified_time")?);
    }
    Some((id.into(), session))
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()).collect()
}

enum Wire<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

/// The first field with this id in a protobuf message.
fn find(mut b: &[u8], id: u64) -> Option<Wire<'_>> {
    fn varint(b: &mut &[u8]) -> Option<u64> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = b.split_first()?;
            *b = rest;
            value |= u64::from(byte & 127) << shift;
            if byte < 128 {
                return Some(value);
            }
        }
        None
    }
    while !b.is_empty() {
        let key = varint(&mut b)?;
        let value = match key & 7 {
            0 => Wire::Number(varint(&mut b)?),
            wire => {
                let len = match wire {
                    1 => 8,
                    2 => usize::try_from(varint(&mut b)?).ok()?,
                    5 => 4,
                    _ => return None,
                };
                let (bytes, rest) = b.split_at_checked(len)?;
                b = rest;
                Wire::Bytes(bytes)
            }
        };
        if key >> 3 == id {
            return Some(value);
        }
    }
    None
}

fn field(b: &[u8], id: u64) -> Option<&[u8]> {
    match find(b, id)? {
        Wire::Bytes(bytes) => Some(bytes),
        Wire::Number(_) => None,
    }
}

fn number(b: &[u8], id: u64) -> Option<u64> {
    match find(b, id)? {
        Wire::Number(n) => Some(n),
        Wire::Bytes(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn opencode_tokens_and_turns() {
        let row = |data: Value| json!({"session_id": "s", "directory": "/a/b", "parent_id": null, "data": data.to_string()});
        let step = |finish: &str, done: i64| {
            row(json!({"role": "assistant", "finish": finish, "time": {"created": 2000, "completed": done},
                "tokens": {"input": 1, "output": 2, "reasoning": 3, "cache": {"read": 50, "write": 4}}}))
        };
        let user = row(json!({"role": "user", "time": {"created": 1000}}));
        let (daily, sessions) = opencode(&[user, step("tool-calls", 3000), step("stop", 9000)]);
        assert_eq!(daily[&day_of(2000).unwrap()], Tokens { used: 20, cached: 100 });
        let mut expected = Session::default();
        expected.start(1000);
        expected.finish(9000);
        assert_eq!(sessions[Path::new("s")].turn(), expected.turn());
    }

    #[test]
    fn antigravity_usage_is_decoded() {
        // {1: {1: 86400}, 9: {2: 300, 3: 7, 5: 1000}}
        let daily = conversation(&[json!({"m": "0A040880A3054A0810AC02180728E807"})]);
        assert_eq!(daily[&day_of(86_400_000).unwrap()], Tokens { used: 307, cached: 1000 });
        assert!(conversation(&[json!({"m": "0AFF"})]).is_empty());
    }
}
