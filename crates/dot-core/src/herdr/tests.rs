use super::*;
use crate::wire::{Frame, Kind, read_frame};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex};
use tokio::sync::mpsc::unbounded_channel;

/// 진짜 core처럼 답하는 상대편.
struct FakeCore {
    io: DuplexStream,
    first_line: Value,
}

impl FakeCore {
    async fn meet() -> (Herdr, FakeCore) {
        let (ours, mut io) = duplex(64 * 1024);
        let connecting = tokio::spawn(Herdr::connect(ours));
        let mut line = vec![];
        loop {
            match io.read_u8().await.unwrap() {
                b'\n' => break,
                b => line.push(b),
            }
        }
        io.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"version\":\"0.1.23\"}}\n")
            .await
            .unwrap();
        let herdr = connecting.await.unwrap().unwrap();
        let first_line = serde_json::from_slice(&line).unwrap();
        (herdr, FakeCore { io, first_line })
    }

    async fn request(&mut self) -> Value {
        let f = read_frame(&mut self.io).await.unwrap();
        assert_eq!((f.channel, f.kind), (0, Kind::Data));
        serde_json::from_slice(&f.body).unwrap()
    }

    async fn write(&mut self, channel: u32, body: &[u8]) {
        let f = Frame {
            channel,
            kind: Kind::Data,
            body: body.to_vec(),
        };
        self.io.write_all(&f.encode()).await.unwrap();
    }

    async fn reply(&mut self, id: &Value, result: Value) {
        let v = json!({"jsonrpc": "2.0", "id": id, "result": result});
        self.write(0, v.to_string().as_bytes()).await;
    }
}

#[test]
fn pipe_name_has_session() {
    let name = pipe_for("dot-1a2b3c4d");
    assert!(name.starts_with(r"\\.\pipe\herdr-core-"), "{name}");
    assert!(name.ends_with("-dot-1a2b3c4d.sock"), "{name}");
}

#[tokio::test]
async fn hello_then_frames() {
    let (herdr, mut core) = FakeCore::meet().await;
    assert_eq!(core.first_line["method"], "hello");
    assert_eq!(core.first_line["params"]["framed"], true);
    let run = Run {
        argv: vec!["claude".into(), "--resume".into()],
        name: "dot-ssuk".into(),
        cwd: r"C:\work".into(),
        labels: [("dot".into(), "ssuk".into())].into(),
        env: [("A".into(), String::new())].into(),
        cols: 120,
        rows: 40,
    };
    let call = tokio::spawn(async move { herdr.run(run).await });
    let q = core.request().await;
    assert_eq!(q["method"], "terminal.run");
    assert_eq!(q["params"]["argv"], json!(["claude", "--resume"]));
    assert_eq!(q["params"]["name"], "dot-ssuk");
    assert_eq!(q["params"]["cwd"], r"C:\work");
    assert_eq!(q["params"]["no_parent"], true);
    assert_eq!(q["params"]["labels"], json!({"dot": "ssuk"}));
    assert_eq!(q["params"]["env"], json!({"A": ""}));
    assert_eq!(q["params"]["size"], json!({"cols": 120, "rows": 40}));
    core.reply(&q["id"], json!({"address": "t3"})).await;
    assert_eq!(call.await.unwrap().unwrap(), "t3");
}

#[tokio::test]
async fn send_reports_not_started() {
    let (herdr, mut core) = FakeCore::meet().await;
    let call = tokio::spawn(async move { herdr.send("dot-ssuk", "안녕").await });
    let q = core.request().await;
    assert_eq!(q["method"], "terminal.send");
    assert_eq!(q["params"], json!({"terminal": "dot-ssuk", "text": "안녕"}));
    core.reply(
        &q["id"],
        json!({"started": false, "status": "idle", "turn": 1}),
    )
    .await;
    let sent = call.await.unwrap().unwrap();
    assert_eq!((sent.started, sent.idle), (false, true));
}

#[tokio::test]
async fn send_while_blocked() {
    let (herdr, mut core) = FakeCore::meet().await;
    let call = tokio::spawn(async move { herdr.send("dot-ssuk", "안녕").await });
    let q = core.request().await;
    let v = json!({"jsonrpc": "2.0", "id": q["id"], "error": {"code": -32000, "message": "blocked", "data": {"kind": "blocked"}}});
    core.write(0, v.to_string().as_bytes()).await;
    assert!(matches!(call.await.unwrap(), Err(HerdrError::Blocked)));
}

#[tokio::test]
async fn attach_returns_credit() {
    let (herdr, mut core) = FakeCore::meet().await;
    let call = tokio::spawn(async move { herdr.attach("dot-ssuk", 80, 24).await });
    let q = core.request().await;
    assert_eq!(q["method"], "terminal.attach");
    core.reply(&q["id"], json!({"channel": 5})).await;
    // 답 바로 뒤에 화면이 붙어 와도 놓치지 않음
    core.write(5, b"0123456789").await;
    let mut screen = call.await.unwrap().unwrap();
    assert_eq!(screen.output.recv().await.unwrap(), b"0123456789");
    let credit = read_frame(&mut core.io).await.unwrap();
    assert_eq!((credit.channel, credit.kind), (5, Kind::Credit));
    assert_eq!(credit.body, [10, 0, 0, 0]);
    screen.input.keys(b"a".to_vec());
    let key = read_frame(&mut core.io).await.unwrap();
    assert_eq!(
        (key.channel, key.kind, key.body),
        (5, Kind::Data, b"a".to_vec())
    );
    drop(screen);
    let close = read_frame(&mut core.io).await.unwrap();
    assert_eq!((close.channel, close.kind), (5, Kind::Close));
}

#[tokio::test]
async fn replies_match_out_of_order() {
    let (herdr, mut core) = FakeCore::meet().await;
    let (a, b) = (herdr.clone(), herdr);
    let first = tokio::spawn(async move { a.read("one").await });
    let q1 = core.request().await;
    let second = tokio::spawn(async move { b.read("two").await });
    let q2 = core.request().await;
    core.reply(&q2["id"], json!({"text": "둘"})).await;
    core.reply(&q1["id"], json!({"text": "하나"})).await;
    assert_eq!(first.await.unwrap().unwrap(), "하나");
    assert_eq!(second.await.unwrap().unwrap(), "둘");
}

#[tokio::test]
async fn dropped_connection_fails_waiting_calls() {
    let (herdr, mut core) = FakeCore::meet().await;
    let h = herdr.clone();
    let call = tokio::spawn(async move { h.read("one").await });
    core.request().await;
    drop(core);
    assert!(matches!(call.await.unwrap(), Err(HerdrError::Lost)));
    // 끊긴 뒤의 요청도 멈춰 있지 않음
    assert!(matches!(herdr.read("one").await, Err(HerdrError::Lost)));
}

#[tokio::test]
async fn reads_status_from_snapshot() {
    let (ours, mut core) = duplex(64 * 1024);
    let (tx, mut rx) = unbounded_channel();
    let reading = tokio::spawn(async move { read_events(ours, &tx).await });
    let mut asked = [0; 512];
    let n = core.read(&mut asked).await.unwrap();
    assert!(String::from_utf8_lossy(&asked[..n]).contains("events.subscribe"));
    let blocked = json!({"app": "claude-code", "kind": "permission", "msg": "approve Update: a.py", "state": "blocked"});
    for line in [
        json!({"jsonrpc": "2.0", "id": 1, "result": {"seq": 4, "terminals": [
            {"address": "t1", "name": "dot-ssuk", "state": "live", "status": blocked, "labels": {"dot": "ssuk"}},
            {"address": "t2", "name": null, "state": "finished", "status": null, "labels": {}}]}}),
        json!({"jsonrpc": "2.0", "method": "heartbeat", "params": {"seq": 4}}),
        json!({"jsonrpc": "2.0", "method": "event", "params": {"seq": 5, "type": "status", "terminal": "t1", "data": {"status": {"state": "working"}}}}),
        json!({"jsonrpc": "2.0", "method": "event", "params": {"seq": 6, "type": "finished", "terminal": "t1", "data": {"reason": "exited"}}}),
        json!({"jsonrpc": "2.0", "method": "missed", "params": {"seq": 9, "terminals": []}}),
        json!({"jsonrpc": "2.0", "method": "event", "params": {"seq": 8, "type": "removed", "terminal": "t1", "data": {}}}),
    ] {
        core.write_all(format!("{line}\n").as_bytes())
            .await
            .unwrap();
    }
    drop(core);
    assert!(reading.await.unwrap().is_err());

    let status = |state: &str, kind: Option<&str>, msg: Option<&str>| Status {
        state: state.into(),
        kind: kind.map(Into::into),
        msg: msg.map(Into::into),
    };
    let mut got = vec![];
    while let Ok(e) = rx.try_recv() {
        got.push(e);
    }
    let want = vec![
        CoreEvent::Snapshot(vec![
            Terminal {
                address: "t1".into(),
                name: Some("dot-ssuk".into()),
                live: true,
                status: Some(status(
                    "blocked",
                    Some("permission"),
                    Some("approve Update: a.py"),
                )),
                labels: [("dot".into(), "ssuk".into())].into(),
            },
            Terminal {
                address: "t2".into(),
                name: None,
                live: false,
                status: None,
                labels: Default::default(),
            },
        ]),
        CoreEvent::Status {
            address: "t1".into(),
            status: Some(status("working", None, None)),
        },
        CoreEvent::Finished {
            address: "t1".into(),
        },
        // 놓친 뒤의 목록보다 오래된 이벤트는 버림
        CoreEvent::Snapshot(vec![]),
    ];
    assert_eq!(got, want);
}

#[tokio::test]
async fn line_connects_again_after_loss() {
    use tokio::net::windows::named_pipe::ServerOptions;
    let pipe = format!(r"\\.\pipe\dot-test-{}", uuid::Uuid::new_v4());
    let line = Line::new(pipe.clone());
    assert!(line.get().await.is_err());
    for _ in 0..2 {
        let mut io = ServerOptions::new().create(&pipe).unwrap();
        let l = line.clone();
        let call = tokio::spawn(async move { l.get().await });
        io.connect().await.unwrap();
        while io.read_u8().await.unwrap() != b'\n' {}
        io.write_all(b"{\"id\":1,\"result\":{}}\n").await.unwrap();
        let herdr = call.await.unwrap().unwrap();
        // 이어져 있는 동안에는 같은 연결을 씀
        let again = line.get().await.unwrap();
        assert!(Arc::ptr_eq(&herdr.inner, &again.inner));
        drop(io);
        while !herdr.is_lost() {
            tokio::task::yield_now().await;
        }
    }
}

#[test]
fn outer_claude_session_is_not_passed_on() {
    let left = |names: &[&str]| -> Vec<String> {
        let names = names.iter().map(|n| n.to_string());
        let dropped = outer_claude(names.clone());
        names.filter(|n| !dropped.contains(n)).collect()
    };
    // Claude Code 안에서 앱을 켰을 때
    let inside = [
        "PATH",
        "CLAUDECODE",
        "CLAUDE_CODE_SESSION_ID",
        "CLAUDE_PID",
        "CLAUDE_CODE_OAUTH_TOKEN",
        "CLAUDE_CONFIG_DIR",
        "ANTHROPIC_API_KEY",
    ];
    let kept = [
        "PATH",
        "CLAUDE_CODE_OAUTH_TOKEN",
        "CLAUDE_CONFIG_DIR",
        "ANTHROPIC_API_KEY",
    ];
    assert_eq!(left(&inside), kept);
    // 밖에서 켰으면 사용자가 정한 것이라 그대로 둠
    let outside = ["PATH", "CLAUDE_CODE_MAX_OUTPUT_TOKENS"];
    assert_eq!(left(&outside), outside);
}

#[tokio::test]
async fn stuck_hc_is_given_up() {
    let dir = tempfile::tempdir().unwrap();
    let hc = dir.path().join("hc.cmd");
    std::fs::write(&hc, "@ping -n 4 127.0.0.1 >nul\r\n").unwrap();
    let began = std::time::Instant::now();
    let r = stop_session(&hc, "dot-test").await;
    assert!(matches!(r, Err(HerdrError::Timeout)), "{r:?}");
    assert!(began.elapsed() < Duration::from_secs(2));
}

#[tokio::test(start_paused = true)]
async fn send_waits_for_a_program_that_is_still_starting() {
    let (herdr, mut core) = FakeCore::meet().await;
    let call = tokio::spawn(async move { herdr.send("dot-ssuk", "안녕").await });
    for _ in 0..2 {
        let q = core.request().await;
        assert_eq!(q["params"]["text"], "안녕");
        let message = "t1 is still starting: its output has not settled";
        let v = json!({"jsonrpc": "2.0", "id": q["id"], "error": {"code": -32000, "message": message, "data": {"kind": "unavailable"}}});
        core.write(0, v.to_string().as_bytes()).await;
    }
    let q = core.request().await;
    core.reply(&q["id"], json!({"started": true, "status": "idle"}))
        .await;
    assert!(call.await.unwrap().unwrap().started);
}

#[tokio::test]
async fn enter_presses_one_key() {
    let (herdr, mut core) = FakeCore::meet().await;
    let call = tokio::spawn(async move { herdr.enter("dot-ssuk").await });
    let q = core.request().await;
    assert_eq!(q["method"], "terminal.keys");
    assert_eq!(
        q["params"],
        json!({"terminal": "dot-ssuk", "keys": ["enter"]})
    );
    core.reply(&q["id"], json!({"status": "idle"})).await;
    call.await.unwrap().unwrap();
}
