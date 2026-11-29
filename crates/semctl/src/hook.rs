//! `semctl hook`: generic entry point for AI tool hooks.
//!
//! Reads the hook's JSON payload from stdin and resolves the session id, the
//! tool that sent it, a human-readable label (session title or project folder)
//! and whether the event ends the session, then updates the light.

use std::io::{BufRead, BufReader};
use std::path::Path;

use sem_core::ipc::send_set_labeled;
use sem_core::state::{LightState, SESSION_END_REASON};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookInfo {
    pub session: String,
    pub source: String,
    pub label: String,
    pub session_end: bool,
}

fn str_field<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(|v| v.as_str()))
        .filter(|s| !s.is_empty())
}

/// Best guess of which tool sent the payload, used when the hook command
/// itself doesn't say (hooks installed by Semaphore pass only state + reason).
pub fn infer_source(value: &Value) -> Option<&'static str> {
    if let Some(path) = str_field(value, &["transcript_path"]) {
        let path = path.replace('\\', "/");
        for (dir, source) in [
            ("/.claude/", "claude-code"),
            ("/.gemini/", "gemini-cli"),
            ("/.codex/", "codex"),
            ("/.copilot/", "copilot-cli"),
            ("/.cursor/", "cursor"),
        ] {
            if path.contains(dir) {
                return Some(source);
            }
        }
    }
    if value.get("conversation_id").is_some() || value.get("cursor_version").is_some() {
        return Some("cursor");
    }
    None
}

/// Session title from a Claude Code transcript: the last `/rename` title
/// (`custom-title`) wins over the auto-generated one (`ai-title`).
pub fn transcript_title(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    let mut custom: Option<String> = None;
    let mut ai: Option<String> = None;
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        // Cheap substring check before parsing; transcripts can be large.
        let is_custom = line.contains("\"custom-title\"");
        if !is_custom && !line.contains("\"ai-title\"") {
            continue;
        }
        let Ok(entry) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match entry.get("type").and_then(|t| t.as_str()) {
            Some("custom-title") => {
                if let Some(title) = str_field(&entry, &["customTitle"]) {
                    custom = Some(title.to_string());
                }
            }
            Some("ai-title") => {
                if let Some(title) = str_field(&entry, &["aiTitle"]) {
                    ai = Some(title.to_string());
                }
            }
            _ => {}
        }
    }
    custom.or(ai).map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

fn folder_name(path: &Path) -> Option<String> {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
}

/// Resolve everything the light needs from a hook payload.
pub fn parse_hook_input(input: &str, source_arg: &str) -> HookInfo {
    let value: Value = serde_json::from_str(input.trim()).unwrap_or(Value::Null);

    let session = str_field(&value, &["session_id", "conversation_id", "sessionId"])
        .unwrap_or("default")
        .to_string();

    let source = if source_arg.is_empty() || source_arg == "hook" {
        infer_source(&value).unwrap_or("hook").to_string()
    } else {
        source_arg.to_string()
    };

    let title = str_field(&value, &["session_title", "title"])
        .map(str::to_string)
        .or_else(|| {
            str_field(&value, &["transcript_path"]).and_then(|p| transcript_title(Path::new(p)))
        });
    let label = title
        .or_else(|| {
            let cwd = str_field(&value, &["cwd"]).map(std::path::PathBuf::from).or_else(|| {
                value
                    .get("workspace_roots")
                    .and_then(|r| r.as_array())
                    .and_then(|r| r.first())
                    .and_then(|r| r.as_str())
                    .map(std::path::PathBuf::from)
            });
            cwd.or_else(|| std::env::current_dir().ok())
                .and_then(|p| folder_name(&p))
        })
        .unwrap_or_default();

    let session_end = matches!(
        str_field(&value, &["hook_event_name"]),
        Some("SessionEnd" | "sessionEnd")
    );

    HookInfo {
        session,
        source,
        label,
        session_end,
    }
}

pub async fn handle_hook(
    state: &str,
    reason: &str,
    source: &str,
    input: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let state = LightState::parse(state).ok_or_else(|| format!("unknown state: {state}"))?;
    let info = parse_hook_input(input, source);
    let reason = if info.session_end {
        SESSION_END_REASON
    } else {
        reason
    };
    let _ = send_set_labeled(state, &info.session, &info.source, reason, &info.label).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn uses_custom_title_over_ai_title() {
        let dir = tempfile::tempdir().unwrap();
        let transcript = dir.path().join("s.jsonl");
        let mut f = std::fs::File::create(&transcript).unwrap();
        writeln!(f, r#"{{"type":"ai-title","aiTitle":"Auto title","sessionId":"s"}}"#).unwrap();
        writeln!(f, r#"{{"type":"user","message":{{"content":"hi"}}}}"#).unwrap();
        writeln!(f, r#"{{"type":"custom-title","customTitle":"my-rename","sessionId":"s"}}"#)
            .unwrap();
        writeln!(f, r#"{{"type":"ai-title","aiTitle":"Newer auto","sessionId":"s"}}"#).unwrap();
        drop(f);
        assert_eq!(transcript_title(&transcript).as_deref(), Some("my-rename"));
    }

    #[test]
    fn claude_payload_resolves_title_source_and_session() {
        let dir = tempfile::tempdir().unwrap();
        let claude_dir = dir.path().join(".claude").join("projects");
        std::fs::create_dir_all(&claude_dir).unwrap();
        let transcript = claude_dir.join("abc.jsonl");
        std::fs::write(
            &transcript,
            "{\"type\":\"ai-title\",\"aiTitle\":\"Traffic light por agente\"}\n",
        )
        .unwrap();
        let input = serde_json::json!({
            "session_id": "abc",
            "transcript_path": transcript,
            "cwd": "/home/me/api",
            "hook_event_name": "UserPromptSubmit",
        })
        .to_string();

        let info = parse_hook_input(&input, "hook");
        assert_eq!(info.session, "abc");
        assert_eq!(info.source, "claude-code");
        assert_eq!(info.label, "Traffic light por agente");
        assert!(!info.session_end);
    }

    #[test]
    fn falls_back_to_cwd_folder_and_detects_session_end() {
        let input = r#"{"session_id":"x","cwd":"/home/me/web/","hook_event_name":"SessionEnd"}"#;
        let info = parse_hook_input(input, "gemini-cli");
        assert_eq!(info.label, "web");
        assert_eq!(info.source, "gemini-cli");
        assert!(info.session_end);
    }

    #[test]
    fn cursor_payload_is_detected() {
        let input = r#"{"conversation_id":"c1","workspace_roots":["/w/site"]}"#;
        let info = parse_hook_input(input, "hook");
        assert_eq!(info.session, "c1");
        assert_eq!(info.source, "cursor");
        assert_eq!(info.label, "site");
    }
}
