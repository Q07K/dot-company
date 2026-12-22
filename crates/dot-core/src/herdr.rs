//! herdr-core 연결. 요청과 터미널 화면은 프레임 연결 하나로, 상태 변화는 다른 연결로 받음.

use crate::wire::{Frame, Kind, WireError, read_frame};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, Weak},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    net::windows::named_pipe::{ClientOptions, NamedPipeClient},
    process::Command,
    sync::{
        mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
        oneshot,
    },
    task::AbortHandle,
};

/// 보통 요청이 이보다 오래 걸리면 포기함.
const CALL_LIMIT: Duration = Duration::from_secs(15);
/// `terminal.send`는 화면이 조용해지기를 최대 60초 기다림.
const SEND_LIMIT: Duration = Duration::from_secs(90);
const RETRY: Duration = Duration::from_secs(1);
/// 켜지는 중인 프로그램에 다시 보내 보는 횟수.
const START_TRIES: u32 = 30;
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// idle, working, done, blocked, error. 모르는 말이 올 수도 있음.
    pub state: String,
    pub kind: Option<String>,
    pub msg: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terminal {
    pub address: String,
    pub name: Option<String>,
    pub live: bool,
    pub status: Option<Status>,
    pub labels: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreEvent {
    Snapshot(Vec<Terminal>),
    Started(Terminal),
    Status {
        address: String,
        status: Option<Status>,
    },
    Finished {
        address: String,
    },
    Removed {
        address: String,
    },
    Lost,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub argv: Vec<String>,
    pub name: String,
    pub cwd: PathBuf,
    pub labels: BTreeMap<String, String>,
    /// 세션의 환경에 덮어쓰는 것.
    pub env: BTreeMap<String, String>,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// 프로그램이 일을 시작했는지. 프로그램이 상태를 말하지 않으면 시작한 것으로 봄.
    pub started: bool,
    /// 보낸 뒤에도 쉬고 있음.
    pub idle: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum HerdrError {
    #[error("직원이 결재나 답을 기다리는 중이에요")]
    Blocked,
    #[error("{message}")]
    Rpc { code: i64, message: String },
    #[error("herdr-core와 연결이 끊겼어요")]
    Lost,
    #[error("herdr-core가 제때 답하지 않았어요")]
    Timeout,
    #[error("herdr-core를 켜지 못했어요: {0}")]
    Session(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl From<WireError> for HerdrError {
    fn from(_: WireError) -> Self {
        Self::Lost
    }
}

// ---------------------------------------------------------------- 세션

pub fn pipe_for(session: &str) -> String {
    let user = std::env::var("USERNAME").unwrap_or_default();
    format!(r"\\.\pipe\herdr-core-{user}-{session}.sock")
}

pub fn find_hc() -> Option<PathBuf> {
    let on_path = std::env::var_os("PATH").and_then(|p| {
        std::env::split_paths(&p)
            .map(|d| d.join("hc.exe"))
            .find(|f| f.is_file())
    });
    on_path.or_else(|| {
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        Some(local.join(r"Programs\herdr-core\hc.exe")).filter(|f| f.is_file())
    })
}

/// 세션을 켜고 끄는 데는 보통 1초도 걸리지 않음.
const HC_LIMIT: Duration = Duration::from_millis(if cfg!(test) { 300 } else { 20_000 });

/// Claude Code 안에서 앱을 켰을 때 직원에게 넘기지 않을 환경 변수 이름.
/// 넘기면 직원의 Claude Code가 안쪽 대화로 여겨 상태를 알리지 않음. 로그인과 설정 폴더는 넘김.
fn outer_claude(names: impl Iterator<Item = String>) -> Vec<String> {
    const KEEP: [&str; 2] = ["CLAUDE_CODE_OAUTH_TOKEN", "CLAUDE_CONFIG_DIR"];
    let names: Vec<_> = names.filter(|n| n.starts_with("CLAUDE")).collect();
    if !names.iter().any(|n| n == "CLAUDECODE") {
        return vec![];
    }
    let drop = |n: &String| !KEEP.contains(&n.as_str());
    names.into_iter().filter(drop).collect()
}

pub(crate) fn outer_claude_here() -> Vec<String> {
    outer_claude(std::env::vars_os().filter_map(|(k, _)| k.into_string().ok()))
}

async fn hc_server(hc: &Path, session: &str, verb: &str) -> Result<(), HerdrError> {
    let mut run = Command::new(hc);
    for name in outer_claude_here() {
        run.env_remove(name);
    }
    let out = run
        .args(["server", verb])
        .env("HC_SESSION", session)
        .creation_flags(CREATE_NO_WINDOW)
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(HC_LIMIT, out)
        .await
        .map_err(|_| HerdrError::Timeout)??;
    if out.status.success() {
        return Ok(());
    }
    let said = [out.stderr, out.stdout].concat();
    Err(HerdrError::Session(
        String::from_utf8_lossy(&said).trim().into(),
    ))
}

/// 이미 켜져 있으면 그대로 둠.
pub async fn start_session(hc: &Path, session: &str) -> Result<(), HerdrError> {
    if open_pipe(&pipe_for(session)).await.is_ok() {
        return Ok(());
    }
    hc_server(hc, session, "start").await
}

pub async fn stop_session(hc: &Path, session: &str) -> Result<(), HerdrError> {
    hc_server(hc, session, "stop").await
}

pub async fn open_pipe(name: &str) -> std::io::Result<NamedPipeClient> {
    const PIPE_BUSY: i32 = 231;
    for _ in 0..20 {
        match ClientOptions::new().open(name) {
            Err(e) if e.raw_os_error() == Some(PIPE_BUSY) => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            done => return done,
        }
    }
    ClientOptions::new().open(name)
}

// ---------------------------------------------------------------- 요청

type Reply = Result<Value, HerdrError>;

struct Waiting {
    reply: oneshot::Sender<Reply>,
    /// 붙기 요청이면 답과 함께 화면 채널을 등록함. 화면이 답 바로 뒤에 붙어 오기 때문임.
    screen: Option<UnboundedSender<Vec<u8>>>,
}

#[derive(Default)]
struct State {
    lost: bool,
    last_id: u64,
    waiting: HashMap<u64, Waiting>,
    screens: HashMap<u32, UnboundedSender<Vec<u8>>>,
}

struct Inner {
    out: UnboundedSender<Frame>,
    state: Mutex<State>,
    reader: Mutex<Option<AbortHandle>>,
}

impl Inner {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn frame(&self, channel: u32, kind: Kind, body: Vec<u8>) {
        // 쓰는 쪽이 끝났으면 읽는 쪽도 곧 끝나며 모두 Lost가 됨
        let _ = self.out.send(Frame {
            channel,
            kind,
            body,
        });
    }

    fn lose(&self) {
        let mut s = self.state();
        s.lost = true;
        s.screens.clear();
        for (_, w) in s.waiting.drain() {
            let _ = w.reply.send(Err(HerdrError::Lost));
        }
    }

    fn receive(&self, f: Frame) {
        if f.channel != 0 {
            match f.kind {
                Kind::Data => {
                    let credit = (f.body.len() as u32).to_le_bytes().to_vec();
                    if let Some(tx) = self.state().screens.get(&f.channel) {
                        let _ = tx.send(f.body);
                    }
                    self.frame(f.channel, Kind::Credit, credit);
                }
                Kind::Close => {
                    self.state().screens.remove(&f.channel);
                }
                _ => {}
            }
            return;
        }
        let Ok(mut v) = serde_json::from_slice::<Value>(&f.body) else {
            return;
        };
        let mut s = self.state();
        let Some(w) = v["id"].as_u64().and_then(|id| s.waiting.remove(&id)) else {
            return;
        };
        let reply = reply_from(&mut v);
        if let (Ok(r), Some(tx)) = (&reply, w.screen)
            && let Some(ch) = r["channel"].as_u64()
        {
            s.screens.insert(ch as u32, tx);
        }
        let _ = w.reply.send(reply);
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Some(h) = self
            .reader
            .get_mut()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            h.abort();
        }
    }
}

fn reply_from(v: &mut Value) -> Reply {
    let e = &v["error"];
    if e.is_null() {
        return Ok(v["result"].take());
    }
    if e["data"]["kind"] == "blocked" {
        return Err(HerdrError::Blocked);
    }
    Err(HerdrError::Rpc {
        code: e["code"].as_i64().unwrap_or(0),
        message: e["message"].as_str().unwrap_or("알 수 없는 오류").into(),
    })
}

#[derive(Clone)]
pub struct Herdr {
    inner: Arc<Inner>,
}

impl Herdr {
    pub async fn connect<S>(mut io: S) -> Result<Herdr, HerdrError>
    where
        S: AsyncRead + AsyncWrite + Send + Unpin + 'static,
    {
        let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "hello", "params": {"framed": true, "generation": 1}});
        io.write_all(format!("{hello}\n").as_bytes()).await?;
        io.flush().await?;
        // 한 줄 답 바로 뒤부터 프레임이라 넘겨 읽지 않게 한 바이트씩 읽음
        let mut line = vec![];
        loop {
            match io.read_u8().await? {
                b'\n' => break,
                b => line.push(b),
            }
        }
        let mut v: Value = serde_json::from_slice(&line).map_err(|_| HerdrError::Lost)?;
        reply_from(&mut v)?;

        let (mut rd, mut wr) = tokio::io::split(io);
        let (out, mut frames) = unbounded_channel::<Frame>();
        tokio::spawn(async move {
            while let Some(f) = frames.recv().await {
                if wr.write_all(&f.encode()).await.is_err() || wr.flush().await.is_err() {
                    break;
                }
            }
        });
        let inner = Arc::new(Inner {
            out,
            state: Mutex::new(State {
                last_id: 1,
                ..State::default()
            }),
            reader: Mutex::new(None),
        });
        let weak: Weak<Inner> = Arc::downgrade(&inner);
        let reader = tokio::spawn(async move {
            loop {
                let frame = read_frame(&mut rd).await;
                let Some(inner) = weak.upgrade() else { break };
                match frame {
                    Ok(f) => inner.receive(f),
                    // 모르는 종류나 너무 긴 프레임 뒤로는 경계를 믿을 수 없음
                    Err(_) => {
                        inner.lose();
                        break;
                    }
                }
            }
        });
        *inner.reader.lock().unwrap_or_else(|e| e.into_inner()) = Some(reader.abort_handle());
        Ok(Herdr { inner })
    }

    pub fn is_lost(&self) -> bool {
        self.inner.state().lost
    }

    async fn call(
        &self,
        method: &str,
        params: Value,
        limit: Duration,
        screen: Option<UnboundedSender<Vec<u8>>>,
    ) -> Reply {
        let (tx, rx) = oneshot::channel();
        let id = {
            let mut s = self.inner.state();
            if s.lost {
                return Err(HerdrError::Lost);
            }
            s.last_id += 1;
            let id = s.last_id;
            s.waiting.insert(id, Waiting { reply: tx, screen });
            id
        };
        let q = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.inner.frame(0, Kind::Data, q.to_string().into_bytes());
        match tokio::time::timeout(limit, rx).await {
            Ok(Ok(reply)) => reply,
            Ok(Err(_)) => Err(HerdrError::Lost),
            Err(_) => {
                self.inner.state().waiting.remove(&id);
                Err(HerdrError::Timeout)
            }
        }
    }

    /// 터미널 주소를 돌려줌.
    pub async fn run(&self, run: Run) -> Result<String, HerdrError> {
        let params = json!({
            "argv": run.argv, "name": run.name, "cwd": run.cwd, "labels": run.labels, "env": run.env,
            "no_parent": true, "size": {"cols": run.cols, "rows": run.rows},
        });
        let r = self.call("terminal.run", params, CALL_LIMIT, None).await?;
        Ok(r["address"].as_str().unwrap_or_default().into())
    }

    pub async fn send(&self, name: &str, text: &str) -> Result<Sent, HerdrError> {
        let params = json!({"terminal": name, "text": text});
        let mut tries = 0;
        let r = loop {
            match self
                .call("terminal.send", params.clone(), SEND_LIMIT, None)
                .await
            {
                // 막 켜진 프로그램. 아무것도 쳐지지 않았으므로 다시 보내도 됨
                Err(HerdrError::Rpc { message, .. })
                    if message.contains("still starting") && tries < START_TRIES =>
                {
                    tries += 1;
                    tokio::time::sleep(RETRY).await;
                }
                r => break r?,
            }
        };
        Ok(Sent {
            started: r["started"].as_bool().unwrap_or(true),
            idle: matches!(r["status"].as_str(), Some("idle" | "done")),
        })
    }

    pub async fn enter(&self, name: &str) -> Result<(), HerdrError> {
        let params = json!({"terminal": name, "keys": ["enter"]});
        self.call("terminal.keys", params, CALL_LIMIT, None)
            .await
            .map(drop)
    }

    /// 지금 화면의 글. 프로그램이 끝난 직후에도 마지막 화면이 옴.
    pub async fn read(&self, name: &str) -> Result<String, HerdrError> {
        let r = self
            .call("terminal.read", json!({"terminal": name}), CALL_LIMIT, None)
            .await?;
        Ok(r["text"].as_str().unwrap_or_default().into())
    }

    pub async fn kill(&self, name: &str) -> Result<(), HerdrError> {
        self.call("terminal.kill", json!({"terminal": name}), CALL_LIMIT, None)
            .await
            .map(drop)
    }

    pub async fn remove(&self, name: &str) -> Result<(), HerdrError> {
        self.call("terminal.rm", json!({"terminal": name}), CALL_LIMIT, None)
            .await
            .map(drop)
    }

    pub async fn attach(&self, name: &str, cols: u16, rows: u16) -> Result<Attached, HerdrError> {
        let (tx, output) = unbounded_channel();
        let display = json!({"fg": "#e9dfc8", "bg": "#16211f", "cursor": "#e0a63a"});
        let params = json!({"terminal": name, "cols": cols, "rows": rows, "history": 200, "display": display});
        let r = self
            .call("terminal.attach", params, CALL_LIMIT, Some(tx))
            .await?;
        let channel = r["channel"].as_u64().ok_or(HerdrError::Lost)? as u32;
        let input = ScreenInput {
            inner: self.inner.clone(),
            channel,
        };
        Ok(Attached { output, input })
    }
}

/// 세션 하나로 가는 줄. core가 다시 켜지면 다음 요청 때 새로 이음.
#[derive(Clone)]
pub struct Line {
    pipe: String,
    now: Arc<tokio::sync::Mutex<Option<Herdr>>>,
}

impl Line {
    pub fn new(pipe: String) -> Self {
        Self {
            pipe,
            now: Arc::default(),
        }
    }

    pub async fn get(&self) -> Result<Herdr, HerdrError> {
        let mut now = self.now.lock().await;
        if let Some(h) = now.as_ref().filter(|h| !h.is_lost()) {
            return Ok(h.clone());
        }
        let connecting = async { Herdr::connect(open_pipe(&self.pipe).await?).await };
        let h = tokio::time::timeout(CALL_LIMIT, connecting)
            .await
            .map_err(|_| HerdrError::Timeout)??;
        *now = Some(h.clone());
        Ok(h)
    }
}

pub struct Attached {
    /// 닫히면 화면이 끝난 것.
    pub output: UnboundedReceiver<Vec<u8>>,
    pub input: ScreenInput,
}

pub struct ScreenInput {
    inner: Arc<Inner>,
    channel: u32,
}

impl ScreenInput {
    /// 사람이 친 키.
    pub fn keys(&self, b: Vec<u8>) {
        self.inner.frame(self.channel, Kind::Data, b);
    }

    /// 터미널이 스스로 하는 대답(커서 위치 같은 것).
    pub fn automatic(&self, b: Vec<u8>) {
        self.inner.frame(self.channel, Kind::AutomaticInput, b);
    }

    /// 화면이 키를 받고 있는지.
    pub fn focus(&self, on: bool) {
        self.inner.frame(self.channel, Kind::Focus, vec![on.into()]);
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let body = [cols.to_le_bytes(), rows.to_le_bytes()].concat();
        self.inner.frame(self.channel, Kind::Resize, body);
    }
}

impl Drop for ScreenInput {
    fn drop(&mut self) {
        self.inner.state().screens.remove(&self.channel);
        self.inner.frame(self.channel, Kind::Close, vec![]);
    }
}

// ---------------------------------------------------------------- 이벤트

fn status_from(v: &Value) -> Option<Status> {
    let text = |k: &str| v[k].as_str().filter(|s| !s.is_empty()).map(String::from);
    Some(Status {
        state: text("state")?,
        kind: text("kind"),
        msg: text("msg"),
    })
}

fn terminal_from(v: &Value) -> Terminal {
    let labels = v["labels"].as_object().into_iter().flatten();
    Terminal {
        address: v["address"].as_str().unwrap_or_default().into(),
        name: v["name"].as_str().map(Into::into),
        live: v["state"] == "live",
        status: status_from(&v["status"]),
        labels: labels
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.into())))
            .collect(),
    }
}

fn event_from(p: &Value) -> Option<CoreEvent> {
    let address = p["terminal"].as_str()?.to_string();
    Some(match p["type"].as_str()? {
        "created" | "restarted" => CoreEvent::Started(terminal_from(&p["data"])),
        "status" => CoreEvent::Status {
            address,
            status: status_from(&p["data"]["status"]),
        },
        "finished" => CoreEvent::Finished { address },
        "removed" => CoreEvent::Removed { address },
        _ => return None,
    })
}

/// 연결이 끝날 때까지 이벤트를 넘김. 끝나면 늘 Err임.
pub async fn read_events<S>(mut io: S, tx: &UnboundedSender<CoreEvent>) -> std::io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let q = json!({"jsonrpc": "2.0", "id": 1, "method": "events.subscribe", "params": {}});
    io.write_all(format!("{q}\n").as_bytes()).await?;
    io.flush().await?;
    let mut lines = BufReader::new(io).lines();
    let mut seen = 0;
    while let Some(line) = lines.next_line().await? {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let body = if v["id"] == 1 {
            &v["result"]
        } else {
            &v["params"]
        };
        let seq = body["seq"].as_u64().unwrap_or(0);
        let event = if let Some(list) = body["terminals"].as_array() {
            seen = seq;
            Some(CoreEvent::Snapshot(
                list.iter().map(terminal_from).collect(),
            ))
        } else if v["method"] == "event" && seq > seen {
            event_from(body)
        } else {
            None
        };
        if let Some(e) = event
            && tx.send(e).is_err()
        {
            break;
        }
    }
    Err(std::io::ErrorKind::UnexpectedEof.into())
}

/// 받는 쪽이 없어질 때까지 이벤트를 넘김. 끊기면 Lost를 보내고 다시 연결함.
pub async fn watch(pipe: String, tx: UnboundedSender<CoreEvent>) {
    while !tx.is_closed() {
        if let Ok(io) = open_pipe(&pipe).await {
            tokio::select! {
                _ = read_events(io, &tx) => {}
                () = tx.closed() => return,
            }
        }
        if tx.send(CoreEvent::Lost).is_err() {
            return;
        }
        tokio::time::sleep(RETRY).await;
    }
}

#[cfg(test)]
mod tests;
