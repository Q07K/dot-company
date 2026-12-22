//! Claude Code의 훅을 받는 HTTP 서버. 이 컴퓨터 안에서만 열리고, 직원마다 다른 열쇠를 확인함.
//!
//! 허용은 사람이 누른 `Answer::Allow`가 왔을 때만 돌려줌. 그 밖의 모든 경우는 아무 결정도 하지 않음.

use crate::{
    claude::{Ask, Change, Hook, HookCall, parse_hook},
    employee::EmployeeId,
};
use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::HashMap,
    io,
    net::{Ipv4Addr, SocketAddr},
    sync::{Arc, RwLock},
};
use tokio::{
    net::TcpListener,
    sync::{mpsc::UnboundedSender, oneshot},
    task::JoinHandle,
};
use uuid::Uuid;

/// 큰 파일을 통째로 쓰는 요청도 받을 수 있어야 함.
const MAX_BODY: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Allow,
    Deny { message: Option<String> },
}

/// 요청마다 새로 만듦. 저장된 지난 요청과 겹치지 않음.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AskId(pub Uuid);

#[derive(Debug)]
pub enum Incoming {
    /// 결재 요청은 여기로 오지 않음.
    Hook {
        employee: EmployeeId,
        call: HookCall,
    },
    Ask {
        employee: EmployeeId,
        session: Uuid,
        id: AskId,
        ask: Ask,
        reply: oneshot::Sender<Answer>,
    },
    /// 앱이 답하기 전에 도구가 연결을 끊음. 도구 화면에서 먼저 답한 것임.
    AskGone { employee: EmployeeId, id: AskId },
}

pub type Tokens = Arc<RwLock<HashMap<EmployeeId, String>>>;

#[derive(Clone)]
struct Shared {
    tokens: Tokens,
    tx: UnboundedSender<Incoming>,
}

pub struct HookServer {
    pub port: u16,
    /// 원하던 포트를 쓰지 못함.
    pub moved: bool,
    pub addr: SocketAddr,
    task: JoinHandle<()>,
}

impl HookServer {
    pub async fn start(
        wanted: Option<u16>,
        tokens: Tokens,
        tx: UnboundedSender<Incoming>,
    ) -> io::Result<HookServer> {
        let same = match wanted {
            Some(p) => TcpListener::bind((Ipv4Addr::LOCALHOST, p)).await.ok(),
            None => None,
        };
        let moved = wanted.is_some() && same.is_none();
        let listener = match same {
            Some(l) => l,
            None => TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?,
        };
        let addr = listener.local_addr()?;
        let app = Router::new()
            .route("/hook/{id}", post(receive))
            .layer(DefaultBodyLimit::max(MAX_BODY))
            .with_state(Shared { tokens, tx });
        let task = tokio::spawn(async move {
            // 끝나는 것은 서버를 버릴 때뿐임
            let _ = axum::serve(listener, app).await;
        });
        Ok(HookServer {
            port: addr.port(),
            moved,
            addr,
            task,
        })
    }
}

impl Drop for HookServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// 답하기 전에 버려지면 연결이 끊긴 것임.
struct Held {
    tx: UnboundedSender<Incoming>,
    who: Option<(EmployeeId, AskId)>,
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some((employee, id)) = self.who.take() {
            let _ = self.tx.send(Incoming::AskGone { employee, id });
        }
    }
}

async fn receive(
    State(s): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, String) {
    let nothing = || (StatusCode::OK, "{}".to_string());
    let given = headers
        .get("x-dot-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let Some(employee) = EmployeeId::new(&id).filter(|e| {
        let tokens = s.tokens.read().unwrap_or_else(|e| e.into_inner());
        tokens
            .get(e)
            .is_some_and(|t| !t.is_empty() && t.as_str() == given)
    }) else {
        return (StatusCode::UNAUTHORIZED, String::new());
    };
    let Ok(call) = parse_hook(&body) else {
        return nothing();
    };
    let session = call.session;
    let Hook::Ask(ask) = call.hook else {
        let _ = s.tx.send(Incoming::Hook { employee, call });
        return nothing();
    };

    let held = ask.change != Change::NeedsToolScreen;
    let id = AskId(Uuid::new_v4());
    let (reply, answer) = oneshot::channel();
    let _ = s.tx.send(Incoming::Ask {
        employee: employee.clone(),
        session,
        id,
        ask,
        reply,
    });
    if !held {
        return nothing();
    }
    let mut guard = Held {
        tx: s.tx,
        who: Some((employee, id)),
    };
    let answer = answer.await;
    guard.who = None;
    let decision = match answer {
        Ok(Answer::Allow) => json!({"behavior": "allow"}),
        Ok(Answer::Deny { message }) => {
            let why = message.filter(|m| !m.trim().is_empty());
            let message = match why {
                Some(m) => format!("사용자가 거절했어요. {}", m.trim()),
                None => "사용자가 거절했어요.".into(),
            };
            json!({"behavior": "deny", "message": message})
        }
        Err(_) => return nothing(),
    };
    let out =
        json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": decision}});
    (StatusCode::OK, out.to_string())
}

#[cfg(test)]
mod tests;
