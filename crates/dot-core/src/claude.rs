//! Claude Code를 직원으로 실행하고, 그 훅을 읽음.

use crate::employee::Employee;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};
use uuid::Uuid;

/// 사람이 답할 때까지 기다리는 시간(초). 넘기면 Claude Code가 터미널에서 물음.
const ASK_SECONDS: u32 = 24 * 60 * 60;
/// 나머지 훅은 바로 답함. 앱이 꺼져 있어도 직원이 오래 멈추지 않게 짧게 둠.
const HOOK_SECONDS: u32 = 5;
const EVENTS: [&str; 7] = [
    "MessageDisplay",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "UserPromptSubmit",
    "Stop",
];

// ---------------------------------------------------------------- 실행

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookFiles {
    pub settings: PathBuf,
    pub role: PathBuf,
}

/// `role`은 직원에게 알릴 글. `env`는 사용자의 설정 파일보다 앞섬.
pub fn write_hook_files(
    dir: &Path,
    role: &str,
    e: &Employee,
    port: u16,
    env: &BTreeMap<String, String>,
) -> io::Result<HookFiles> {
    std::fs::create_dir_all(dir)?;
    let hooks: Map<String, Value> = EVENTS
        .iter()
        .map(|&event| {
            let timeout = if event == "PermissionRequest" {
                ASK_SECONDS
            } else {
                HOOK_SECONDS
            };
            let hook = json!({
                "type": "http",
                "url": format!("http://127.0.0.1:{port}/hook/{}", e.id),
                "headers": {"x-dot-token": e.hook_token},
                "timeout": timeout,
            });
            (event.into(), json!([{"hooks": [hook]}]))
        })
        .collect();
    let mut settings = json!({"hooks": hooks});
    if !env.is_empty() {
        settings["env"] = json!(env);
    }
    let files = HookFiles {
        settings: dir.join("settings.json"),
        role: dir.join("role.md"),
    };
    std::fs::write(&files.settings, settings.to_string())?;
    std::fs::write(&files.role, role)?;
    Ok(files)
}

/// 프로그램 이름을 뺀 인자.
pub fn launch_argv(e: &Employee, f: &HookFiles) -> Vec<String> {
    let session = if e.has_talked {
        "--resume"
    } else {
        "--session-id"
    };
    vec![
        session.into(),
        e.session.to_string(),
        "--append-system-prompt-file".into(),
        f.role.display().to_string(),
        "--settings".into(),
        f.settings.display().to_string(),
    ]
}

// ---------------------------------------------------------------- 훅

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hook {
    Prompt {
        text: String,
    },
    Said {
        message_id: String,
        index: u32,
        done: bool,
        delta: String,
    },
    ToolStarted {
        id: String,
        tool: String,
        target: String,
    },
    ToolFinished {
        id: String,
        /// 도구가 해냈는지. 말하지 않았으면 None.
        #[serde(default)]
        worked: Option<bool>,
    },
    Stopped {
        last: Option<String>,
    },
    Ask(Ask),
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    pub tool: String,
    pub change: Change,
}

/// 사람이 보고 허용할 내용. 화면에 다 보여 줄 수 없는 것이 섞이면 `Other`로 받은 그대로 둠.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    Edit {
        file: String,
        old: String,
        new: String,
        everywhere: bool,
    },
    Write {
        file: String,
        content: String,
    },
    Command {
        command: String,
        why: Option<String>,
    },
    Other {
        json: String,
    },
    /// 허용과 거절만으로 답할 수 없음.
    NeedsToolScreen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookCall {
    pub session: Uuid,
    pub hook: Hook,
}

#[derive(Deserialize)]
struct Raw {
    session_id: Uuid,
    hook_event_name: String,
    #[serde(flatten)]
    rest: Map<String, Value>,
}

pub fn parse_hook(body: &[u8]) -> Result<HookCall, serde_json::Error> {
    let raw: Raw = serde_json::from_slice(body)?;
    let text = |k: &str| {
        raw.rest
            .get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let input = raw.rest.get("tool_input").unwrap_or(&Value::Null);
    let hook = match raw.hook_event_name.as_str() {
        "UserPromptSubmit" => Hook::Prompt {
            text: unpasted(&text("prompt")).into(),
        },
        "MessageDisplay" => Hook::Said {
            message_id: text("message_id"),
            index: raw.rest.get("index").and_then(Value::as_u64).unwrap_or(0) as u32,
            done: raw.rest.get("final") == Some(&Value::Bool(true)),
            delta: text("delta"),
        },
        "PreToolUse" => Hook::ToolStarted {
            id: text("tool_use_id"),
            tool: text("tool_name"),
            target: target(&text("tool_name"), input),
        },
        event @ ("PostToolUse" | "PostToolUseFailure") => Hook::ToolFinished {
            id: text("tool_use_id"),
            worked: match event {
                "PostToolUseFailure" => Some(false),
                // Codex만 `turn_id`를 보냄. 실패한 명령도 이 이름으로 알리고 성공했는지는 말하지 않음
                _ if text("tool_name") == "Bash" && raw.rest.get("turn_id").is_some() => None,
                _ => Some(true),
            },
        },
        "PermissionRequest" => {
            let tool = text("tool_name");
            let change = change(&tool, input);
            Hook::Ask(Ask { tool, change })
        }
        "Stop" => Hook::Stopped {
            last: Some(text("last_assistant_message")).filter(|s| !s.is_empty()),
        },
        _ => Hook::Other,
    };
    Ok(HookCall {
        session: raw.session_id,
        hook,
    })
}

impl Ask {
    /// 같은 일의 `Hook::ToolStarted`에 담긴 대상. 모르면 None.
    pub fn target(&self) -> Option<&str> {
        match &self.change {
            Change::Edit { file, .. } | Change::Write { file, .. } => {
                file.rsplit(['/', '\\']).next()
            }
            Change::Command { command, .. } => command.lines().next(),
            Change::Other { .. } | Change::NeedsToolScreen => None,
        }
    }
}

/// Codex가 고친 파일의 이름들. 파일 하나에 머리글이 하나씩 있음.
fn patched(patch: &str) -> Option<String> {
    let heads = [
        "*** Add File: ",
        "*** Update File: ",
        "*** Delete File: ",
        "*** Move to: ",
    ];
    let path = |l: &str| {
        heads.iter().find_map(|h| {
            l.strip_prefix(h)?
                .rsplit(['/', '\\'])
                .next()
                .map(String::from)
        })
    };
    let names: Vec<String> = patch.lines().filter_map(path).collect();
    (!names.is_empty()).then(|| names.join(", "))
}

/// 채팅에 한 줄로 보일 대상: 파일 이름이나 명령 첫 줄.
fn target(tool: &str, input: &Value) -> String {
    if tool == "apply_patch" {
        return input["command"]
            .as_str()
            .and_then(patched)
            .unwrap_or_default();
    }
    let file = |k: &str| {
        let path = input[k].as_str()?;
        path.rsplit(['/', '\\']).next()
    };
    let line = |k: &str| input[k].as_str()?.lines().next();
    file("file_path")
        .or_else(|| file("notebook_path"))
        .or_else(|| {
            ["command", "pattern", "url", "query", "description"]
                .into_iter()
                .find_map(line)
        })
        .unwrap_or_default()
        .into()
}

fn change(tool: &str, input: &Value) -> Change {
    let known = match tool {
        "AskUserQuestion" | "ExitPlanMode" => Some(Change::NeedsToolScreen),
        "Edit" => edit(input),
        "Write" => write(input),
        "Bash" | "PowerShell" => command(input),
        _ => None,
    };
    known.unwrap_or_else(|| Change::Other {
        json: serde_json::to_string_pretty(input).unwrap_or_default(),
    })
}

fn only(input: &Value, keys: &[&str]) -> Option<()> {
    let all_known = input
        .as_object()?
        .keys()
        .all(|k| keys.contains(&k.as_str()));
    all_known.then_some(())
}

fn edit(v: &Value) -> Option<Change> {
    only(v, &["file_path", "old_string", "new_string", "replace_all"])?;
    Some(Change::Edit {
        file: v["file_path"].as_str()?.into(),
        old: v["old_string"].as_str()?.into(),
        new: v["new_string"].as_str()?.into(),
        everywhere: v["replace_all"] == true,
    })
}

fn write(v: &Value) -> Option<Change> {
    only(v, &["file_path", "content"])?;
    Some(Change::Write {
        file: v["file_path"].as_str()?.into(),
        content: v["content"].as_str()?.into(),
    })
}

fn command(v: &Value) -> Option<Change> {
    only(v, &["command", "description", "timeout"])?;
    Some(Change::Command {
        command: v["command"].as_str()?.into(),
        why: v["description"].as_str().map(Into::into),
    })
}

/// 긴 글은 Claude Code가 붙여 넣은 글로 보고 앞뒤를 감쌈. 글 전체가 감싸였을 때만 벗김.
fn unpasted(text: &str) -> &str {
    let inside = || {
        let (id, rest) = text
            .trim()
            .strip_prefix("<pasted_content id=\"")?
            .split_once("\">")?;
        let (body, end) = rest.rsplit_once("</pasted_content")?;
        let whole = end == format!(" id=\"{id}\">") || end == ">";
        whole.then(|| body.trim_matches('\n'))
    };
    inside().unwrap_or(text)
}

#[cfg(test)]
mod tests;
