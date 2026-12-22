use super::*;
use crate::{
    employee::EmployeeId,
    hooks::{Answer, HookServer, Incoming, Tokens},
};
use tokio::sync::mpsc::unbounded_channel;

fn ssuk() -> Employee {
    Employee::new(
        EmployeeId::new("ssuk").unwrap(),
        "쑥".into(),
        "개발자".into(),
    )
}

#[test]
fn every_employee_has_the_same_hook_command() {
    // 명령이 직원마다 다르면 사람이 채용할 때마다 다시 신뢰해야 함
    let me = Path::new(r"C:\Program Files\it's\dot.exe");
    let hooks = |e: &Employee| -> Vec<String> {
        let all = launch_argv(e, "역할", me);
        all.into_iter()
            .filter(|a| a.starts_with("hooks."))
            .collect()
    };
    let (a, b) = (hooks(&ssuk()), hooks(&ssuk()));
    assert_eq!(a, b);
    assert_eq!(a.len(), EVENTS.len());
    assert!(
        a[0].contains(r"& 'C:\\Program Files\\it''s\\dot.exe' --tell"),
        "{}",
        a[0]
    );
    assert!(!a.join("").contains(&ssuk().hook_token));
}

#[test]
fn talk_goes_on_after_the_first_word() {
    let mut e = ssuk();
    let me = Path::new("dot.exe");
    assert!(!launch_argv(&e, "", me).contains(&"resume".to_string()));
    e.has_talked = true;
    let argv = launch_argv(&e, "", me);
    assert_eq!(argv[..2], ["resume".to_string(), e.session.to_string()]);
    // 뒤에서 도는 서버를 나눠 쓰면 다른 직원의 훅으로 올 수 있음
    assert!(argv.contains(&"--no-daemon".to_string()));
    // 사용자의 훅을 끄거나 신뢰를 건너뛰지 않음
    let all = argv.join(" ");
    assert!(!all.contains("--disable") && !all.contains("bypass"));
}

#[test]
fn role_survives_quotes_and_lines() {
    let argv = launch_argv(&ssuk(), "첫 \"줄\"\n둘째 \\ 줄", Path::new("dot.exe"));
    let role = argv
        .iter()
        .find(|a| a.starts_with("developer_instructions="));
    assert_eq!(
        role.unwrap(),
        r#"developer_instructions="첫 \"줄\"\n둘째 \\ 줄""#
    );
}

#[tokio::test]
async fn hook_program_reaches_the_app() {
    let (tx, mut rx) = unbounded_channel();
    let e = ssuk();
    let tokens = Tokens::default();
    let entry = (e.id.clone(), e.hook_token.clone());
    tokens.write().unwrap().extend([entry]);
    let server = HookServer::start(None, tokens, tx).await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let desk = write_desk(dir.path(), &e, server.port).unwrap();
    let body = serde_json::json!({
        "session_id": e.session, "hook_event_name": "PermissionRequest",
        "tool_name": "Bash", "tool_input": {"command": "ls", "description": "보기"},
    });
    let told = tokio::task::spawn_blocking(move || tell(&desk, body.to_string().as_bytes()));
    let Some(Incoming::Ask { reply, .. }) = rx.recv().await else {
        panic!()
    };
    let message = Some("안 돼요".into());
    reply.send(Answer::Deny { message }).unwrap();
    let said = told.await.unwrap();
    // PowerShell을 거치며 깨지지 않게 영어 글자로만 답함
    assert!(said.is_ascii());
    let v: serde_json::Value = serde_json::from_str(&said).unwrap();
    let d = &v["hookSpecificOutput"]["decision"];
    assert_eq!(d["behavior"], "deny");
    assert!(d["message"].as_str().unwrap().contains("안 돼요"));
}

#[test]
fn hook_program_decides_nothing_when_the_app_is_off() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("none.json");
    assert_eq!(tell(&missing, b"{}"), "{}");
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let desk = write_desk(dir.path(), &ssuk(), port).unwrap();
    assert_eq!(tell(&desk, b"{}"), "{}");
}
