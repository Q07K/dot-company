use super::*;
use crate::claude::Hook;
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedReceiver;

const SESSION: &str = "8f14e45f-ceea-467f-a0e6-1b2c3d4e5f60";

struct Bench {
    server: HookServer,
    rx: UnboundedReceiver<Incoming>,
}

impl Bench {
    async fn new() -> Self {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let ssuk = EmployeeId::new("ssuk").unwrap();
        let tokens = Tokens::default();
        tokens.write().unwrap().insert(ssuk, "good".into());
        let server = HookServer::start(None, tokens, tx).await.unwrap();
        Self { server, rx }
    }

    /// 훅 하나를 보내고 (상태 코드, 본문)을 받음.
    fn post(
        &self,
        token: &str,
        event: &str,
        input: Value,
    ) -> tokio::task::JoinHandle<(u16, Value)> {
        let url = format!("http://127.0.0.1:{}/hook/ssuk", self.server.port);
        let body = json!({"session_id": SESSION, "hook_event_name": event, "prompt": "안녕", "tool_name": "Bash", "tool_input": input});
        let q = reqwest::Client::new()
            .post(url)
            .header("x-dot-token", token)
            .body(body.to_string());
        tokio::spawn(async move {
            let r = q.send().await.unwrap();
            let code = r.status().as_u16();
            let text = r.text().await.unwrap();
            (code, serde_json::from_str(&text).unwrap_or(Value::Null))
        })
    }

    fn ask(&self) -> tokio::task::JoinHandle<(u16, Value)> {
        self.post("good", "PermissionRequest", json!({"command": "ls"}))
    }

    async fn asked(&mut self) -> (AskId, tokio::sync::oneshot::Sender<Answer>) {
        match self.rx.recv().await.unwrap() {
            Incoming::Ask {
                employee,
                id,
                reply,
                ..
            } => {
                assert_eq!(employee.as_str(), "ssuk");
                (id, reply)
            }
            _ => panic!("결재 요청이 아님"),
        }
    }
}

#[tokio::test]
async fn wrong_token_is_refused() {
    let mut b = Bench::new().await;
    for token in ["bad", ""] {
        let (code, _) = b
            .post(token, "PermissionRequest", json!({"command": "ls"}))
            .await
            .unwrap();
        assert_eq!(code, 401);
    }
    assert!(b.rx.try_recv().is_err());
}

#[tokio::test]
async fn normal_hook_answers_at_once() {
    let mut b = Bench::new().await;
    let start = Instant::now();
    let answer = b
        .post("good", "UserPromptSubmit", Value::Null)
        .await
        .unwrap();
    assert_eq!(answer, (200, json!({})));
    assert!(start.elapsed() < Duration::from_secs(1));
    let Incoming::Hook { employee, call } = b.rx.recv().await.unwrap() else {
        panic!()
    };
    assert_eq!(employee.as_str(), "ssuk");
    assert_eq!(
        call.hook,
        Hook::Prompt {
            text: "안녕".into()
        }
    );
}

#[tokio::test]
async fn allow_only_after_reply() {
    let mut b = Bench::new().await;
    let call = b.ask();
    let (_, reply) = b.asked().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!call.is_finished());
    reply.send(Answer::Allow).unwrap();
    let want = json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}});
    assert_eq!(call.await.unwrap(), (200, want));
}

#[tokio::test]
async fn deny_carries_message() {
    let mut b = Bench::new().await;
    for (message, want) in [
        (
            Some("테스트부터 써 줘".to_string()),
            "사용자가 거절했어요. 테스트부터 써 줘",
        ),
        (None, "사용자가 거절했어요."),
    ] {
        let call = b.ask();
        let (_, reply) = b.asked().await;
        reply.send(Answer::Deny { message }).unwrap();
        let want = json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "deny", "message": want}}});
        assert_eq!(call.await.unwrap().1, want);
    }
}

#[tokio::test]
async fn dropped_reply_decides_nothing() {
    let mut b = Bench::new().await;
    let call = b.ask();
    drop(b.asked().await);
    assert_eq!(call.await.unwrap(), (200, json!({})));
}

#[tokio::test]
async fn tool_screen_question_is_not_held() {
    let mut b = Bench::new().await;
    let url = format!("http://127.0.0.1:{}/hook/ssuk", b.server.port);
    let body = json!({"session_id": SESSION, "hook_event_name": "PermissionRequest", "tool_name": "AskUserQuestion", "tool_input": {}});
    let r = reqwest::Client::new()
        .post(url)
        .header("x-dot-token", "good")
        .body(body.to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(r.text().await.unwrap(), "{}");
    b.asked().await;
    assert!(b.rx.try_recv().is_err());
}

#[tokio::test]
async fn hang_up_sends_ask_gone() {
    let mut b = Bench::new().await;
    let call = b.ask();
    let (id, _reply) = b.asked().await;
    call.abort();
    let gone = tokio::time::timeout(Duration::from_secs(5), b.rx.recv())
        .await
        .unwrap();
    assert!(
        matches!(gone, Some(Incoming::AskGone { employee, id: i }) if i == id && employee.as_str() == "ssuk")
    );
}

#[tokio::test]
async fn answered_ask_is_not_gone() {
    let mut b = Bench::new().await;
    let call = b.ask();
    let (_, reply) = b.asked().await;
    reply.send(Answer::Allow).unwrap();
    call.await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(b.rx.try_recv().is_err());
}

#[tokio::test]
async fn busy_port_moves() {
    let first = Bench::new().await;
    assert!(!first.server.moved);
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let second = HookServer::start(Some(first.server.port), Tokens::default(), tx)
        .await
        .unwrap();
    assert!(second.moved);
    assert_ne!(second.port, first.server.port);
}

#[tokio::test]
async fn listens_on_loopback_only() {
    let b = Bench::new().await;
    assert!(b.server.addr.ip().is_loopback());
}
