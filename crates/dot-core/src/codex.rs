//! Codex를 직원으로 실행함. 훅의 내용이 Claude Code와 같아 `claude::parse_hook`이 읽음.
//!
//! Codex의 훅은 프로그램만 부를 수 있음. 이 앱이 `--tell`로 불려 받은 것을 훅 서버에 넘김.

use crate::employee::Employee;
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpStream},
    path::{Path, PathBuf},
};

/// 앱이 훅으로 불렸다는 표시.
pub const TELL: &str = "--tell";
/// 어느 직원의 훅인지 적은 파일의 경로가 담긴 환경 변수.
pub const DESK: &str = "DOT_DESK";
/// 사람이 답할 때까지 기다리는 시간(초).
const ASK_SECONDS: u32 = 24 * 60 * 60;
const HOOK_SECONDS: u32 = 10;
const EVENTS: [&str; 5] = [
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PermissionRequest",
    "Stop",
];

#[derive(Serialize, Deserialize)]
struct Desk {
    port: u16,
    id: String,
    token: String,
}

pub fn write_desk(dir: &Path, e: &Employee, port: u16) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let desk = Desk {
        port,
        id: e.id.to_string(),
        token: e.hook_token.clone(),
    };
    let path = dir.join("desk.json");
    std::fs::write(&path, serde_json::to_vec(&desk)?)?;
    Ok(path)
}

/// 프로그램 이름을 뺀 인자. `me`는 이 앱의 실행 파일.
pub fn launch_argv(e: &Employee, role: &str, me: &Path) -> Vec<String> {
    let mut argv: Vec<String> = vec![];
    if e.has_talked {
        argv.extend(["resume".into(), e.session.to_string()]);
    }
    // 뒤에서 도는 서버를 나눠 쓰면 훅이 그 서버의 환경에서 돌아 다른 직원의 것으로 올 수 있음
    argv.push("--no-daemon".into());
    let mut set = |text: String| argv.extend(["-c".into(), text]);
    set("check_for_update_on_startup=false".into());
    set(format!("developer_instructions={}", quoted(role)));
    let me = me.display().to_string().replace('\'', "''");
    let command = quoted(&format!("& '{me}' {TELL}"));
    for event in EVENTS {
        let wait = if event == "PermissionRequest" {
            ASK_SECONDS
        } else {
            HOOK_SECONDS
        };
        set(format!(
            r#"hooks.{event}=[{{hooks=[{{type="command",command={command},timeout={wait}}}]}}]"#
        ));
    }
    argv
}

/// TOML의 글. JSON의 글과 쓰는 법이 같음.
pub(crate) fn quoted(text: &str) -> String {
    serde_json::Value::from(text)
        .to_string()
        .replace('\u{7f}', "")
}

/// 훅으로 받은 것을 앱에 넘기고 답을 돌려줌. 앱이 없으면 아무 결정도 하지 않음.
pub fn tell(desk: &Path, body: &[u8]) -> String {
    let answer =
        post(desk, body).filter(|a| serde_json::from_str::<serde::de::IgnoredAny>(a).is_ok());
    let answer = answer.unwrap_or_else(|| "{}".into());
    let mut out = String::new();
    for c in answer.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            for unit in c.encode_utf16(&mut [0; 2]) {
                out += &format!("\\u{unit:04x}");
            }
        }
    }
    out
}

fn post(desk: &Path, body: &[u8]) -> Option<String> {
    let d: Desk = serde_json::from_slice(&std::fs::read(desk).ok()?).ok()?;
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, d.port)).ok()?;
    let head = format!(
        "POST /hook/{} HTTP/1.1\r\nhost: 127.0.0.1\r\nx-dot-token: {}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        d.id,
        d.token,
        body.len()
    );
    s.write_all(head.as_bytes()).ok()?;
    s.write_all(body).ok()?;
    let mut all = String::new();
    s.read_to_string(&mut all).ok()?;
    let (head, answer) = all.split_once("\r\n\r\n")?;
    head.starts_with("HTTP/1.1 200").then(|| answer.into())
}

#[cfg(test)]
mod tests;
