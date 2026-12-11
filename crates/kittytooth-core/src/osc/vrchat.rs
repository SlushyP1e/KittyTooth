//! VRChat's local OSC files: the per-avatar parameter config and the output log.
//!
//! VRChat writes a JSON config for every published avatar the local player wears:
//! `…\LocalLow\VRChat\VRChat\OSC\{userId}\Avatars\{avatarId}.json`. It lists the avatar's
//! parameters, which input addresses drive them and their types, so the current avatar can be
//! read without asking VRChat's OSCQuery server. The config also carries the avatar's name.
//!
//! The output log reports avatar switches (`[Behaviour] Switching … to avatar <name>` for both
//! the local player and others). Tailing it catches the local player's switches even when
//! OSCQuery is off or mDNS is blocked; the local display name comes from
//! `[Behaviour] Initialized PlayerAPI "…" is local` and the avatar name is matched against the
//! configs above. Neither file is guaranteed to exist (Build & Test avatars get no config), so
//! every read is best-effort and OSCQuery remains the fallback.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::mpsc;

use crate::config::ValueKind;
use crate::error::{KtError, KtResult};
use crate::osc::oscquery::AvatarInfo;
use crate::osc::AVATAR_PREFIX;

/// How often the log is checked for new avatar-switch lines.
const LOG_POLL: Duration = Duration::from_millis(500);

/// An avatar config as read from VRChat's `Avatars/{id}.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AvatarConfig {
    pub id: Option<String>,
    pub name: Option<String>,
    /// Writable parameters (`input.address` under `/avatar/parameters/`) and their types.
    pub params: BTreeMap<String, ValueKind>,
}

impl AvatarConfig {
    pub fn into_info(self) -> AvatarInfo {
        AvatarInfo {
            id: self.id,
            params: self.params,
        }
    }
}

/// A change noticed in VRChat's files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VrchatEvent {
    /// The log says the local player switched to this avatar.
    AvatarSwitch(String),
}

/// VRChat's data folder (`…\LocalLow\VRChat\VRChat`), where both the log and OSC configs live.
pub fn data_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let profile = std::env::var_os("USERPROFILE").map(PathBuf::from).or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .and_then(|p| p.parent().map(Path::to_path_buf))
        })?;
        let dir = profile
            .join("AppData")
            .join("LocalLow")
            .join("VRChat")
            .join("VRChat");
        dir.is_dir().then_some(dir)
    }
    #[cfg(not(windows))]
    {
        let home = std::env::var_os("HOME").map(PathBuf::from)?;
        [
            home.join(".steam/steam/steamapps/compatdata/438100/pfx/drive_c/users/steamuser/AppData/LocalLow/VRChat/VRChat"),
            home.join(".local/share/Steam/steamapps/compatdata/438100/pfx/drive_c/users/steamuser/AppData/LocalLow/VRChat/VRChat"),
        ]
        .into_iter()
        .find(|p| p.is_dir())
    }
}

fn kind_of(s: &str) -> Option<ValueKind> {
    match s.to_ascii_lowercase().as_str() {
        "int" | "integer" => Some(ValueKind::Int),
        "float" | "double" => Some(ValueKind::Float),
        "bool" | "boolean" => Some(ValueKind::Bool),
        _ => None,
    }
}

fn nonempty(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Parses a VRChat per-avatar OSC config. Only writable parameters are kept: an entry with no
/// `input.address` (VRChat's read-only built-ins such as `VelocityX`) cannot be driven by OSC.
pub fn parse_avatar_config(body: &[u8]) -> KtResult<AvatarConfig> {
    let v: Value =
        serde_json::from_slice(body).map_err(|e| KtError::Parse(format!("VRChat avatar config: {e}")))?;
    let id = nonempty(v.get("id"));
    let name = nonempty(v.get("name"));
    let list = v
        .get("parameters")
        .and_then(Value::as_array)
        .or_else(|| v.as_array())
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut params = BTreeMap::new();
    for entry in list {
        let Some(input) = entry.get("input") else {
            continue;
        };
        let Some(address) = nonempty(input.get("address")) else {
            continue;
        };
        if !address.starts_with(AVATAR_PREFIX) {
            continue;
        }
        let kind = nonempty(input.get("type")).and_then(|t| kind_of(&t)).or_else(|| {
            entry
                .get("output")
                .and_then(|o| nonempty(o.get("type")))
                .and_then(|t| kind_of(&t))
        });
        if let Some(kind) = kind {
            params.insert(address, kind);
        }
    }
    Ok(AvatarConfig { id, name, params })
}

/// Reads `{data_dir}/OSC/*/Avatars/{id}.json` from whichever VRChat account folder has it.
pub fn read_avatar_config(data_dir: &Path, id: &str) -> Option<AvatarConfig> {
    if id.is_empty() || id.contains(['/', '\\']) {
        return None;
    }
    for avatars in avatar_dirs(data_dir) {
        let path = avatars.join(format!("{id}.json"));
        if let Ok(body) = std::fs::read(&path) {
            if let Ok(mut cfg) = parse_avatar_config(&body) {
                if cfg.id.is_none() {
                    cfg.id = Some(id.to_string());
                }
                return Some(cfg);
            }
        }
    }
    None
}

/// Finds the newest config whose embedded `name` matches (VRChat's log reports names, not ids).
pub fn read_avatar_config_by_name(data_dir: &Path, name: &str) -> Option<AvatarConfig> {
    let want = name.trim();
    if want.is_empty() {
        return None;
    }
    let mut best: Option<(std::time::SystemTime, AvatarConfig)> = None;
    for avatars in avatar_dirs(data_dir) {
        let Ok(entries) = std::fs::read_dir(&avatars) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(body) = std::fs::read(&path) else {
                continue;
            };
            let Ok(mut cfg) = parse_avatar_config(&body) else {
                continue;
            };
            if cfg.name.as_deref() != Some(want) {
                continue;
            }
            if cfg.id.is_none() {
                cfg.id = path.file_stem().and_then(|s| s.to_str()).map(str::to_string);
            }
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            if best.as_ref().is_none_or(|(t, _)| modified >= *t) {
                best = Some((modified, cfg));
            }
        }
    }
    best.map(|(_, cfg)| cfg)
}

fn avatar_dirs(data_dir: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let Ok(entries) = std::fs::read_dir(data_dir.join("OSC")) else {
        return dirs;
    };
    for entry in entries.flatten() {
        let avatars = entry.path().join("Avatars");
        if avatars.is_dir() {
            dirs.push(avatars);
        }
    }
    dirs
}

/// The newest `output_log_*.txt` in VRChat's data folder.
pub fn latest_log(data_dir: &Path) -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in std::fs::read_dir(data_dir).ok()?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("output_log_") || !name.ends_with(".txt") {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|m| m.modified()) else {
            continue;
        };
        if best.as_ref().is_none_or(|(t, _)| modified > *t) {
            best = Some((modified, entry.path()));
        }
    }
    best.map(|(_, p)| p)
}

/// Extracts the display name of the player who switched and the avatar name from a VRChat log
/// line, e.g. `2023.11.05 14:45:57 Log - [Behaviour] Switching K.MOG to avatar MoeSera`.
/// The same line is written for other players, so the display name is needed to tell them apart.
pub fn switch_from_line(line: &str) -> Option<(Option<String>, String)> {
    if !line.contains("[Behaviour]") {
        return None;
    }
    const MARK: &str = " to avatar ";
    if let Some(pos) = line.rfind(MARK) {
        let avatar = line[pos + MARK.len()..].trim();
        if avatar.is_empty() {
            return None;
        }
        let before = &line[..pos];
        let display = before
            .rfind("Switching ")
            .map(|i| before[i + "Switching ".len()..].trim())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        return Some((display, avatar.to_string()));
    }
    // Older logs say "Switching to avatar <name>" without the player name.
    const OLD: &str = "Switching to avatar ";
    let pos = line.find(OLD)?;
    let avatar = line[pos + OLD.len()..].trim();
    (!avatar.is_empty()).then(|| (None, avatar.to_string()))
}

/// The avatar name from a VRChat log line, ignoring who switched.
pub fn avatar_name_from_line(line: &str) -> Option<String> {
    switch_from_line(line).map(|(_, avatar)| avatar)
}

/// The local player's display name from `[Behaviour] Initialized PlayerAPI "Name" is local`.
pub fn local_name_from_line(line: &str) -> Option<String> {
    let rest = line.split_once("Initialized PlayerAPI \"")?.1;
    let (name, tail) = rest.split_once('"')?;
    let local = tail.trim_start().starts_with("is local");
    (local && !name.is_empty()).then(|| name.to_string())
}

/// Whether a log switch is the local player's. Without a known local name (rare) it is assumed
/// to be, so the log still works as a source.
fn is_local(local: Option<&str>, display: Option<&str>) -> bool {
    match display {
        None => true,
        Some(d) => local.is_none_or(|l| l == d),
    }
}

/// Scans the newest log for the local player's name and the last avatar it switched to, so the
/// avatar already worn when KittyTooth starts is known even if VRChat's `/avatar/change` message
/// was missed. The last switch can be hours old, so the whole log is read, line by line.
fn startup_state(data_dir: &Path) -> (Option<String>, Option<String>) {
    use std::io::BufRead;
    let Some(path) = latest_log(data_dir) else {
        return (None, None);
    };
    let Ok(file) = std::fs::File::open(path) else {
        return (None, None);
    };
    let mut local = None;
    let mut switch = None;
    let mut reader = std::io::BufReader::new(file);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let line = String::from_utf8_lossy(&buf);
        let line = line.trim_end();
        if let Some(name) = local_name_from_line(line) {
            local = Some(name);
        } else if let Some((display, avatar)) = switch_from_line(line) {
            if is_local(local.as_deref(), display.as_deref()) {
                switch = Some(avatar);
            }
        }
    }
    (local, switch)
}

/// The avatar the local player last switched to in the newest log, for reading it on demand or
/// at startup when `/avatar/change` was missed.
pub fn last_local_avatar(data_dir: &Path) -> Option<String> {
    startup_state(data_dir).1
}

/// Tails the newest VRChat log, reporting the local player's avatar switches. It first reports
/// the last avatar seen in the existing log, then only new lines, so a restart doesn't replay
/// the whole history. Lines for other players' avatar changes are ignored. Dropping the task
/// stops the watcher.
pub fn spawn_watcher(data_dir: PathBuf, tx: mpsc::Sender<VrchatEvent>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let (mut local, switch) = startup_state(&data_dir);
        if let Some(name) = switch {
            if tx.send(VrchatEvent::AvatarSwitch(name)).await.is_err() {
                return;
            }
        }
        // Skip the log that was just scanned; a log VRChat starts later is read from the
        // beginning, since a world join and avatar switch can land before the next poll.
        let mut current = latest_log(&data_dir);
        let mut offset = current
            .as_ref()
            .and_then(|p| std::fs::metadata(p).ok())
            .map(|m| m.len())
            .unwrap_or(0);
        let mut partial = String::new();
        loop {
            let newest = latest_log(&data_dir);
            if newest != current {
                offset = 0;
                partial.clear();
                current = newest;
            }
            if let Some(path) = &current {
                if let Ok(mut file) = tokio::fs::File::open(path).await {
                    let len = file.metadata().await.map(|m| m.len()).unwrap_or(0);
                    if len < offset {
                        // Truncated/replaced: read it from the start.
                        offset = 0;
                        partial.clear();
                    }
                    if len > offset && file.seek(std::io::SeekFrom::Start(offset)).await.is_ok() {
                        let mut buf = Vec::new();
                        if file.read_to_end(&mut buf).await.is_ok() {
                            offset = len;
                            partial.push_str(&String::from_utf8_lossy(&buf));
                            while let Some(i) = partial.find('\n') {
                                let line = partial[..i].trim_end_matches('\r').to_string();
                                partial.drain(..=i);
                                if let Some(name) = local_name_from_line(&line) {
                                    local = Some(name);
                                } else if let Some((display, avatar)) = switch_from_line(&line) {
                                    if is_local(local.as_deref(), display.as_deref()) {
                                        tracing::info!(avatar = %avatar, "VRChat log avatar switch");
                                        if tx.send(VrchatEvent::AvatarSwitch(avatar)).await.is_err() {
                                            return;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            tokio::time::sleep(LOG_POLL).await;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#"{
        "id": "avtr_1234",
        "name": "Test Avatar",
        "parameters": [
            {"name":"KittyTooth/HR","input":{"address":"/avatar/parameters/KittyTooth/HR","type":"Int"},"output":{"address":"/avatar/parameters/KittyTooth/HR","type":"Int"}},
            {"name":"KittyTooth/Normalized","input":{"address":"/avatar/parameters/KittyTooth/Normalized","type":"Float"}},
            {"name":"KittyTooth/Connected","input":{"address":"/avatar/parameters/KittyTooth/Connected","type":"Bool"}},
            {"name":"VelocityX","output":{"address":"/avatar/parameters/VelocityX","type":"Float"}},
            {"name":"OutputOnly","input":{"address":"/avatar/parameters/OutputOnly","type":"Int"},"output":{"address":"/other/place","type":"Int"}},
            {"name":"Remapped","input":{"address":"/custom/remapped","type":"Int"}},
            {"name":"NoType","input":{"address":"/avatar/parameters/NoType"}}
        ]
    }"#;

    #[test]
    fn parses_the_avatar_config() {
        let c = parse_avatar_config(CONFIG.as_bytes()).unwrap();
        assert_eq!(c.id.as_deref(), Some("avtr_1234"));
        assert_eq!(c.name.as_deref(), Some("Test Avatar"));
        assert_eq!(
            c.params.get("/avatar/parameters/KittyTooth/HR"),
            Some(&ValueKind::Int)
        );
        assert_eq!(
            c.params.get("/avatar/parameters/KittyTooth/Normalized"),
            Some(&ValueKind::Float)
        );
        assert_eq!(
            c.params.get("/avatar/parameters/KittyTooth/Connected"),
            Some(&ValueKind::Bool)
        );
        assert_eq!(c.params.len(), 4, "input under /avatar/parameters only");
        assert!(!c.params.contains_key("/avatar/parameters/VelocityX"));
        assert!(!c.params.contains_key("/custom/remapped"));
        assert!(!c.params.contains_key("/avatar/parameters/NoType"));
        assert!(parse_avatar_config(b"<html>").is_err());
    }

    #[test]
    fn reads_configs_by_id_and_name() {
        let dir = std::env::temp_dir().join(format!("kt-vrchat-{}", uuid::Uuid::new_v4()));
        let avatars = dir.join("OSC").join("usr_test").join("Avatars");
        std::fs::create_dir_all(&avatars).unwrap();
        std::fs::write(avatars.join("avtr_1234.json"), CONFIG).unwrap();
        std::fs::write(
            avatars.join("avtr_other.json"),
            CONFIG
                .replace("avtr_1234", "avtr_other")
                .replace("Test Avatar", "Other"),
        )
        .unwrap();

        let by_id = read_avatar_config(&dir, "avtr_1234").unwrap();
        assert_eq!(by_id.name.as_deref(), Some("Test Avatar"));
        assert_eq!(by_id.params.len(), 4);

        let by_name = read_avatar_config_by_name(&dir, "Other").unwrap();
        assert_eq!(by_name.id.as_deref(), Some("avtr_other"));
        assert!(read_avatar_config_by_name(&dir, "Missing").is_none());
        assert!(read_avatar_config(&dir, "../evil").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn recognises_avatar_switch_lines() {
        assert_eq!(
            avatar_name_from_line(
                "2023.11.05 14:45:57 Log        -  [Behaviour] Switching K.MOG to avatar MoeSera"
            )
            .as_deref(),
            Some("MoeSera")
        );
        assert_eq!(
            avatar_name_from_line("[Behaviour] Switching to avatar Old Style").as_deref(),
            Some("Old Style")
        );
        assert_eq!(avatar_name_from_line("[Behaviour] Entering Room: World"), None);
        assert_eq!(avatar_name_from_line("world text to avatar not vrchat"), None);
    }

    #[tokio::test]
    async fn tails_the_log_for_avatar_switches() {
        let dir = std::env::temp_dir().join(format!("kt-vrchat-log-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("output_log_test.txt");
        std::fs::write(&log, "old line\n").unwrap();
        let (tx, mut rx) = mpsc::channel(4);
        let task = spawn_watcher(dir.clone(), tx);
        // Give the watcher a poll to lock onto the existing file.
        tokio::time::sleep(Duration::from_millis(100)).await;
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
        writeln!(
            f,
            "2026.01.01 00:00:00 Log        -  [Behaviour] Switching Me to avatar Test Avatar"
        )
        .unwrap();
        let ev = tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .unwrap();
        assert_eq!(ev, Some(VrchatEvent::AvatarSwitch("Test Avatar".into())));
        task.abort();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn reads_a_log_started_after_the_watcher() {
        let dir = std::env::temp_dir().join(format!("kt-vrchat-new-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, mut rx) = mpsc::channel(4);
        let task = spawn_watcher(dir.clone(), tx);
        tokio::time::sleep(Duration::from_millis(100)).await;
        std::fs::write(
            dir.join("output_log_new.txt"),
            "2026.01.01 00:00:00 Log - [Behaviour] Initialized PlayerAPI \"Me\" is local\n\
             2026.01.01 00:00:01 Log - [Behaviour] Switching Friend to avatar Theirs\n\
             2026.01.01 00:00:02 Log - [Behaviour] Switching Me to avatar Fresh\n",
        )
        .unwrap();
        let ev = tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .unwrap();
        assert_eq!(ev, Some(VrchatEvent::AvatarSwitch("Fresh".into())));
        task.abort();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn finds_the_avatar_already_worn_at_startup() {
        let dir = std::env::temp_dir().join(format!("kt-vrchat-tail-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("output_log_test.txt"),
            "2026.01.01 00:00:00 Log - starting\n\
             2026.01.01 00:00:01 Log - [Behaviour] Initialized PlayerAPI \"Me\" is local\n\
             2026.01.01 00:00:02 Log - [Behaviour] Switching Me to avatar First\n\
             2026.01.01 00:00:03 Log - [Behaviour] Switching Friend to avatar Theirs\n\
             2026.01.01 00:00:04 Log - [Behaviour] Entering Room: World\n\
             2026.01.01 00:00:05 Log - [Behaviour] Switching Me to avatar Second\n\
             2026.01.01 00:00:06 Log - something else\n",
        )
        .unwrap();
        let (local, switch) = startup_state(&dir);
        assert_eq!(local.as_deref(), Some("Me"));
        assert_eq!(
            switch.as_deref(),
            Some("Second"),
            "the most recent local switch wins, not a friend's"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn recognises_the_local_player() {
        assert_eq!(
            local_name_from_line(
                r#"2026.08.06 18:51:10 Debug - [Behaviour] Initialized PlayerAPI "nikidash" is local"#
            )
            .as_deref(),
            Some("nikidash")
        );
        assert_eq!(
            local_name_from_line(
                r#"2026.08.06 18:36:36 Debug - [Behaviour] Initialized PlayerAPI "ZuzannaLea" is remote"#
            ),
            None
        );
        assert_eq!(local_name_from_line("[Behaviour] Entering Room: World"), None);

        assert_eq!(
            switch_from_line("[Behaviour] Switching Me to avatar Mine"),
            Some((Some("Me".into()), "Mine".into()))
        );
        assert!(!is_local(Some("Me"), Some("Friend")));
        assert!(is_local(Some("Me"), Some("Me")));
        assert!(is_local(None, Some("Friend")), "no local name to compare");
        assert!(is_local(Some("Me"), None), "old log format has no player");
    }
}
