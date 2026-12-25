//! Learns when an agent asks for permission. The logs do not show that, so Claude Code
//! and Codex run `dynmac --hook` at that moment, which leaves a note for the app.

use chrono::Utc;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env, fs, io,
    path::{Path, PathBuf},
};

const EVENT: &str = "PermissionRequest";
const KEEP: i64 = 24 * 3600 * 1000;

/// A request for the user, made at a Unix time in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub at: i64,
    pub tool: String,
}

fn notes(home: &Path) -> PathBuf {
    home.join("Library/Application Support/dynmac/waiting")
}

/// Runs inside the agent: must stay silent and never fail, or it would affect the request.
/// Only the tool's name is kept, not what it was asked to do.
pub fn record(home: &Path) {
    let Ok(event) = serde_json::from_reader::<_, Value>(io::stdin()) else { return };
    let (Some(session), Some(tool)) = (event["session_id"].as_str(), event["tool_name"].as_str())
    else {
        return;
    };
    // The id becomes a file name.
    if !session.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let note = json!({"at": Utc::now().timestamp_millis(), "tool": tool});
    let _ = fs::create_dir_all(notes(home));
    let _ = fs::write(notes(home).join(format!("{session}.json")), note.to_string());
}

/// The last request of every session.
pub fn read(home: &Path) -> HashMap<String, Ask> {
    let now = Utc::now().timestamp_millis();
    let mut asks = HashMap::new();
    for entry in fs::read_dir(notes(home)).into_iter().flatten().flatten() {
        let path = entry.path();
        let note = fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        let Some(note) = note else { continue };
        let (Some(at), Some(tool)) = (note["at"].as_i64(), note["tool"].as_str()) else { continue };
        if now - at > KEEP {
            let _ = fs::remove_file(&path);
        } else if let Some(session) = path.file_stem() {
            let ask = Ask { at, tool: tool.to_owned() };
            asks.insert(session.to_string_lossy().into_owned(), ask);
        }
    }
    asks
}

/// Adds or removes the hook in both agents' settings, keeping a copy of each file.
pub fn install(home: &Path, add: bool) -> io::Result<()> {
    let exe = env::current_exe()?;
    // Does nothing once the app has been moved or deleted.
    let exe = exe.display();
    let command = format!("[ ! -x '{exe}' ] || '{exe}' --hook");
    for file in [".claude/settings.json", ".codex/hooks.json"] {
        let path = home.join(file);
        if !path.parent().is_some_and(Path::is_dir) {
            continue;
        }
        let old = fs::read_to_string(&path).unwrap_or_else(|_| "{}".to_owned());
        let mut settings = serde_json::from_str::<Value>(&old)?;
        if !edit(&mut settings, add.then_some(command.as_str())) {
            println!("Skipped {}: unexpected format", path.display());
            continue;
        }
        let new = serde_json::to_string_pretty(&settings)? + "\n";
        if new != old {
            if path.exists() {
                fs::copy(&path, path.with_extension("json.before-dynmac"))?;
            }
            fs::write(&path, new)?;
        }
        println!("Updated {}", path.display());
    }
    Ok(())
}

/// Replaces our own entry and touches no other. False if the file is not as expected.
fn edit(settings: &mut Value, command: Option<&str>) -> bool {
    let Some(root) = settings.as_object_mut() else { return false };
    let Some(hooks) = root.entry("hooks").or_insert_with(|| json!({})).as_object_mut() else {
        return false;
    };
    let Some(groups) = hooks.entry(EVENT).or_insert_with(|| json!([])).as_array_mut() else {
        return false;
    };
    groups.retain(|group| {
        !group["hooks"].as_array().into_iter().flatten().any(|h| {
            h["command"].as_str().is_some_and(|c| c.contains("dynmac") && c.ends_with(" --hook"))
        })
    });
    if let Some(command) = command {
        groups.push(json!({"hooks": [{"type": "command", "command": command, "timeout": 5}]}));
    }
    if groups.is_empty() {
        hooks.shift_remove(EVENT);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_is_repeatable_and_leaves_others_alone() {
        let other = json!({"hooks": [{"type": "command", "command": "other --hook"}]});
        let original = json!({"model": "x", "hooks": {"PermissionRequest": [other], "Stop": []}});
        let mut s = original.clone();
        assert!(edit(&mut s, Some("'/a/dynmac' --hook")));
        assert!(edit(&mut s, Some("'/b/dynmac' --hook")));
        let groups = s["hooks"][EVENT].as_array().unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[1]["hooks"][0]["command"], "'/b/dynmac' --hook");
        assert!(edit(&mut s, None));
        assert_eq!(s, original);
        assert!(!edit(&mut json!([]), None));
    }
}
