//! Plan limits, asked from each agent's own CLI so dynmac never touches credentials.

use chrono::DateTime;
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Clone, Debug, PartialEq)]
pub struct Limit {
    pub percent: f64,
    /// Unix time. None while the window has not started.
    pub resets_at: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limits {
    pub session: Option<Limit>,
    pub week: Option<Limit>,
}

/// `/usage` runs locally and spends no tokens. It refreshes the numbers Claude Code
/// keeps in `~/.claude.json`, which are easier to rely on than its printed text.
pub fn claude(home: &Path) -> Option<Limits> {
    let mut command = cli(home, "claude");
    command.args(["-p", "/usage", "--no-session-persistence", "--strict-mcp-config"]);
    command.args(["--setting-sources", ""]); // No hooks or plugins.
    run(command, "", |_| false)?;
    parse_claude(&serde_json::from_slice(&fs::read(home.join(".claude.json")).ok()?).ok()?)
}

fn parse_claude(config: &Value) -> Option<Limits> {
    let usage = config["cachedUsageUtilization"]["utilization"].as_object()?;
    let limit = |key: &str| {
        let l = usage.get(key)?;
        let resets_at = l["resets_at"].as_str().and_then(|t| DateTime::parse_from_rfc3339(t).ok());
        Some(Limit {
            percent: l["utilization"].as_f64()?,
            resets_at: resets_at.map(|t| t.timestamp()),
        })
    };
    Some(Limits { session: limit("five_hour"), week: limit("seven_day") })
}

pub fn codex(home: &Path) -> Option<Limits> {
    let mut command = cli(home, "codex");
    command.arg("app-server");
    let requests = concat!(
        r#"{"id":1,"method":"initialize","params":{"clientInfo":{"name":"dynmac","version":"0.1.0"}}}"#,
        "\n",
        r#"{"method":"initialized"}"#,
        "\n",
        r#"{"id":2,"method":"account/rateLimits/read"}"#,
        "\n"
    );
    let answer = run(command, requests, |line| line.starts_with(r#"{"id":2,"#))?;
    parse_codex(&serde_json::from_str(answer.lines().last()?).ok()?)
}

fn parse_codex(answer: &Value) -> Option<Limits> {
    let limits = answer["result"]["rateLimits"].as_object()?;
    let mut out = Limits::default();
    for l in ["primary", "secondary"].iter().filter_map(|k| limits.get(*k)) {
        let Some(percent) = l["usedPercent"].as_f64() else { continue };
        let limit = Some(Limit { percent, resets_at: l["resetsAt"].as_i64() });
        // Plans differ in which windows they have, so go by length.
        if l["windowDurationMins"].as_u64().unwrap_or(0) > 24 * 60 {
            out.week = limit;
        } else {
            out.session = limit;
        }
    }
    Some(out)
}

fn cli(home: &Path, name: &str) -> Command {
    // Apps opened from Finder do not get the shell's PATH.
    let path = format!(
        "{}/.local/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin",
        home.display()
    );
    let mut command = Command::new("/usr/bin/env");
    command.arg(name).env("PATH", path).current_dir(home);
    command
}

/// Runs until `done` accepts a line or output ends; None on failure or timeout.
fn run(mut command: Command, input: &str, done: fn(&str) -> bool) -> Option<String> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                return;
            }
        }
    });

    let sent = stdin.write_all(input.as_bytes()).is_ok();
    // Codex stops when stdin closes, so keep it open while waiting for an answer.
    let _open = if input.is_empty() { None } else { Some(stdin) };
    let deadline = Instant::now() + TIMEOUT;
    let mut out = String::new();
    let mut finished = false;
    while sent {
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(line) => {
                out += &line;
                out.push('\n');
                if done(&line) {
                    finished = true;
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                finished = child.wait().is_ok_and(|s| s.success());
                break;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    finished.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn claude_limits() {
        let l = parse_claude(&json!({"cachedUsageUtilization": {"utilization": {
            "five_hour": {"utilization": 0, "resets_at": null},
            "seven_day": {"utilization": 49, "resets_at": "1970-01-01T00:01:00+00:00"},
        }}}))
        .unwrap();
        assert_eq!(l.session, Some(Limit { percent: 0.0, resets_at: None }));
        assert_eq!(l.week, Some(Limit { percent: 49.0, resets_at: Some(60) }));
        assert_eq!(parse_claude(&json!({})), None);
    }

    #[test]
    fn codex_limits_go_by_window_length() {
        let l = parse_codex(&json!({"id": 2, "result": {"rateLimits": {
            "primary": {"usedPercent": 12, "windowDurationMins": 10080, "resetsAt": 5},
            "secondary": null,
        }}}))
        .unwrap();
        assert_eq!(l.session, None);
        assert_eq!(l.week, Some(Limit { percent: 12.0, resets_at: Some(5) }));
    }
}
