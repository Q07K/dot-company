---
type: plan
status: 진행 중
created: 2026-12-22
related: [shared/requirements/first-version.md, shared/design/floors.md, shared/decisions/floors-as-companies.md, shared/design/employee-chat.md, shared/design/employee-management.md, shared/design/herdr-core-api.md, shared/decisions/chat-first.md, shared/decisions/runtime-herdr-core.md, shared/decisions/rust-egui.md]
tags: [채팅, herdr, egui]
---

# 구현 계획 1: 층마다 다른 회사와 직원 채팅

> **에이전트 작업자에게:** superpowers:subagent-driven-development 또는 superpowers:executing-plans로 작업 하나씩 진행함. 단계는 체크 칸(`- [ ]`)으로 표시함.

**목표:** 건물에 회사를 들이고(층 하나에 회사 하나) Claude Code 직원을 출근시켜 채팅으로 일을 맡기고, 버튼으로 결재하고, 앱을 껐다 켜도 대화가 이어지는 앱을 만듦.

**구조:** 진짜 Claude Code가 herdr-core 터미널에서 돔. 앱은 herdr-core의 named pipe로 말을 보내고 상태를 받으며, 앱 안의 작은 HTTP 서버로 Claude Code 훅을 받아 채팅을 만듦. 화면이 없는 `dot-core`와 화면만 있는 `dot-app`으로 나눔. 층마다 herdr 세션, 훅 서버, 저장 폴더를 따로 두어 회사끼리 섞이지 않게 함.

**쓰는 것:** Rust 2024, tokio, axum, serde, eframe/egui, alacritty_terminal

**설계:** `shared/design/employee-chat.md`, `shared/design/floors.md`, `shared/decisions/chat-first.md`

이 계획이 끝나면 픽셀 사무실은 아직 없음. 왼쪽에 층 버튼과 직원 이름, 오른쪽에 채팅만 있음. 사무실은 다음 계획에서 이 위에 올림.

## 모든 작업에 적용되는 것

- 버전: `eframe =0.38.1`, `alacritty_terminal =0.26.0`, `axum 0.8`, `tokio 1`, `serde 1`, `serde_json 1`, `uuid 1`, `directories 6`, `thiserror 2`. 시험용 `tempfile 3`, `tokio-test 0.4`, `reqwest 0.13`, `egui_kittest =0.38.1`
- 대상: Windows 11, herdr-core 0.1.23 이상, Claude Code 2.1.318 이상. 다른 운영체제는 이 계획에서 다루지 않음
- 사람이 누르지 않았는데 허용을 돌려주는 코드를 만들지 않음. 기본값, 시간 초과, 오류는 모두 "답하지 않음"임
- 훅 서버는 `127.0.0.1`에만 엶
- 한 층을 다루는 코드(`company.rs`)는 다른 층이 있다는 것을 모름. 여러 층은 `building.rs`만 다룸
- 토큰, 환경 변수 값, 대화 내용을 로그에 남기지 않음
- 사용자의 `~/.claude` 설정을 고치지 않음
- 화면 글은 해요체 한국어
- 자동 시험은 진짜 Claude Code와 herdr-core 없이 돌아감
- 커밋은 사용자가 이 계획의 실행과 커밋을 승인한 뒤에만 함. 브랜치는 `first-version`

## 특히 살필 것

시안과 설계에는 없지만 실제로 부딪힐 가능성이 큰 순서임.

1. 앱이 꺼진 사이에 결재 요청이 생김 → 다시 켜면 버튼을 만들 내용이 없음. 버튼 대신 도구 화면을 엶(작업 7)
2. 터미널에서 먼저 답함 → 채팅의 결재 버튼이 사라지고 "도구 화면에서 답했어요"로 바뀜(작업 4, 5)
3. 저장한 훅 포트를 다른 프로그램이 쓰고 있음 → 새 포트로 열고, 이미 출근한 직원에게는 다시 출근해야 한다고 알림(작업 4, 7)
4. 말을 보냈는데 거절되거나 시작되지 않음 → 쓴 글이 사라지지 않음(작업 7, 10)
5. 대화 파일 마지막 줄이 쓰다 만 상태임(강제 종료) → 그 줄만 버리고 나머지를 읽음(작업 6)

## 파일

| 파일 | 맡은 일 |
| --- | --- |
| `Cargo.toml` | 작업 공간, 공통 버전 |
| `crates/dot-core/src/wire.rs` | 프레임 나누기와 합치기 |
| `crates/dot-core/src/herdr.rs` | herdr-core 연결, 요청, 이벤트 |
| `crates/dot-core/src/employee.rs` | 직원, 아이디 규칙 |
| `crates/dot-core/src/claude.rs` | 훅 해석, 훅 설정 파일, 실행 인자 |
| `crates/dot-core/src/hooks.rs` | 훅을 받는 HTTP 서버 |
| `crates/dot-core/src/chat.rs` | 훅을 채팅 항목으로 바꿈 |
| `crates/dot-core/src/store.rs` | 회사 파일과 대화 파일 |
| `crates/dot-core/src/company.rs` | 한 층(회사 하나)의 규칙 |
| `crates/dot-core/src/building.rs` | 층 목록, 층마다 회사를 열고 닫음. 화면은 이것만 부름 |
| `crates/dot-app/src/main.rs` | 창, 첫 화면 |
| `crates/dot-app/src/theme.rs` | 색, 글꼴 |
| `crates/dot-app/src/chat_view.rs` | 채팅 |
| `crates/dot-app/src/approval_card.rs` | 결재 요청 칸 |
| `crates/dot-app/src/tool_screen.rs` | 도구 화면 그리기 |
| `crates/dot-app/src/keys.rs` | 키와 한글을 터미널 입력으로 바꿈 |

---

### 작업 1: 작업 공간과 프레임

**파일:** 만듦 `Cargo.toml`, `.gitignore`, `crates/dot-core/{Cargo.toml,src/lib.rs,src/wire.rs}`, `.github/workflows/ci.yml`

**만드는 것:**
```rust
pub enum Kind { Data = 0, Credit = 1, Close = 2, Resize = 3, Focus = 4, Facts = 5, AutomaticInput = 6, SizeControl = 7 }
pub struct Frame { pub channel: u32, pub kind: Kind, pub body: Vec<u8> }
impl Frame { pub fn encode(&self) -> Vec<u8> }
pub async fn read_frame<R: AsyncRead + Unpin>(r: &mut R) -> Result<Frame, WireError>
pub enum WireError { Io(std::io::Error), UnknownKind(u8), TooLarge(u32) }   // 16 MiB 넘으면 TooLarge
```
머리글은 `channel u32 LE`, `kind u8`, `길이 u32 LE` 순서로 9바이트임.

- [x] 실패하는 시험을 씀
```rust
#[test] fn encodes_header_little_endian() {
    let f = Frame { channel: 3, kind: Kind::Credit, body: vec![0, 1, 0, 0] };
    assert_eq!(f.encode(), [3,0,0,0, 1, 4,0,0,0, 0,1,0,0]);
}
#[tokio::test] async fn reads_two_frames_split_across_reads()   // tokio_test::io::Builder로 5바이트씩 나눠 넣고 두 프레임이 그대로 나옴
#[tokio::test] async fn rejects_oversized_length()              // 길이 16 MiB + 1 → Err(TooLarge(_)), 본문을 읽지 않음
#[tokio::test] async fn rejects_unknown_kind()                  // kind 9 → Err(UnknownKind(9))
```
- [x] `cargo test -p dot-core wire` 실행. 컴파일 오류로 실패하는지 확인
- [x] `wire.rs`를 만듦
- [x] 같은 명령이 `4 passed`인지 확인
- [x] `ci.yml`: `windows-latest`에서 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`
- [x] 커밋: `feat: add herdr-core frame codec`

### 작업 2: herdr-core 연결

**파일:** 만듦 `crates/dot-core/src/herdr.rs`

**쓰는 것:** `Frame`, `read_frame`

**만드는 것:**
```rust
pub fn pipe_for(session: &str) -> String                     // \\.\pipe\herdr-core-<USERNAME>-<세션>.sock
pub fn find_hc() -> Option<PathBuf>                          // PATH, 그다음 %LOCALAPPDATA%\Programs\herdr-core\hc.exe
pub async fn start_session(hc: &Path, session: &str) -> Result<(), HerdrError>   // HC_SESSION을 주고 `hc server start`. 이미 켜져 있으면 그대로 둠
pub async fn stop_session(hc: &Path, session: &str) -> Result<(), HerdrError>    // `hc server stop`
pub struct Status { pub state: String, pub kind: Option<String>, pub msg: Option<String> }
pub struct Terminal { pub address: String, pub name: Option<String>, pub live: bool, pub status: Option<Status>, pub labels: BTreeMap<String, String> }
pub enum CoreEvent { Snapshot(Vec<Terminal>), Started(Terminal), Status { address: String, status: Option<Status> }, Finished { address: String }, Removed { address: String }, Lost }
pub struct Run { pub argv: Vec<String>, pub name: String, pub cwd: PathBuf, pub labels: BTreeMap<String, String>, pub cols: u16, pub rows: u16 }
pub struct Sent { pub started: bool }
#[derive(Clone)] pub struct Herdr
impl Herdr {
    pub async fn connect<S: AsyncRead + AsyncWrite + Send + Unpin + 'static>(io: S) -> Result<Herdr, HerdrError>;
    pub async fn run(&self, run: Run) -> Result<String, HerdrError>;             // 터미널 주소. no_parent: true
    pub async fn send(&self, name: &str, text: &str) -> Result<Sent, HerdrError>;
    pub async fn read(&self, name: &str) -> Result<String, HerdrError>;          // terminal.read. 끝난 직후에도 마지막 화면이 옴
    pub async fn kill(&self, name: &str) -> Result<(), HerdrError>;
    pub async fn remove(&self, name: &str) -> Result<(), HerdrError>;            // terminal.rm
    pub async fn attach(&self, name: &str, cols: u16, rows: u16) -> Result<Attached, HerdrError>;
}
pub struct Attached { pub output: UnboundedReceiver<Vec<u8>>, pub input: ScreenInput }
impl ScreenInput { pub fn keys(&self, b: Vec<u8>); pub fn automatic(&self, b: Vec<u8>); pub fn resize(&self, cols: u16, rows: u16); }  // Drop이면 Close 프레임
pub async fn watch(pipe: String, tx: UnboundedSender<CoreEvent>)                 // 끊기면 Lost를 보내고 1초 뒤 다시 연결
pub enum HerdrError { Blocked, Rpc { code: i64, message: String }, Lost, Io(std::io::Error) }
```

- 첫 줄로 `hello {"framed":true,"generation":1}`을 보내고, 한 줄 응답 뒤부터 프레임으로 읽음
- 받은 `Data`만큼 같은 채널에 `Credit`(u32 LE)을 돌려줌
- 오류의 `data.kind`가 `blocked`면 `HerdrError::Blocked`
- 이벤트는 다른 연결에서 받음. 이 연결은 프레임이 아니라 한 줄씩임
- `missed` 알림과 다시 연결한 첫 응답은 모두 `Snapshot`으로 보냄

- [x] `tokio::io::duplex`로 가짜 core를 만들어 실패하는 시험을 씀
```rust
#[test] fn pipe_name_has_session()                   // pipe_for("dot-1a2b3c4d")가 "-dot-1a2b3c4d.sock"으로 끝남
#[tokio::test] async fn hello_then_frames()          // 첫 줄이 framed:true인 hello이고, 다음 요청은 채널 0의 Data 프레임
#[tokio::test] async fn send_reports_not_started()   // {"started":false,"status":"idle","turn":1} → Sent { started: false }
#[tokio::test] async fn send_while_blocked()         // error.data.kind == "blocked" → Err(HerdrError::Blocked)
#[tokio::test] async fn attach_returns_credit()      // 가짜 core가 10바이트를 보내면 Credit 프레임 본문이 [10,0,0,0]
#[tokio::test] async fn replies_match_out_of_order() // 요청 두 개의 응답이 거꾸로 와도 각자 제 답을 받음
#[tokio::test] async fn dropped_connection_fails_waiting_calls() // 기다리던 run이 Err(Lost)로 끝남. 멈춰 있지 않음
#[test] fn reads_status_from_snapshot()              // {"app":"claude-code","kind":"permission","msg":"approve Update: a.py","state":"blocked"}의 세 칸
```
- [x] `cargo test -p dot-core herdr` 실패 확인 → 구현 → `8 passed` 확인
- [x] 진짜 core로 확인: `examples/ls.rs`가 `Snapshot`의 이름과 상태를 찍음. `cargo run -p dot-core --example ls` 출력이 `hc ls`와 같은지 봄
- [x] 커밋: `feat: add herdr-core client`

### 작업 3: 직원과 Claude Code 실행

**파일:** 만듦 `crates/dot-core/src/employee.rs`, `crates/dot-core/src/claude.rs`

**만드는 것:**
```rust
pub struct EmployeeId(String);                       // [a-z0-9-] 1~24자. 터미널 이름은 "dot-<id>"
impl EmployeeId { pub fn new(s: &str) -> Option<Self>; pub fn terminal_name(&self) -> String }
pub struct Employee { pub id: EmployeeId, pub name: String, pub role: String, pub session: Uuid, pub has_talked: bool, pub hook_token: String }

pub struct HookFiles { pub settings: PathBuf, pub role: PathBuf }
pub fn write_hook_files(dir: &Path, notes: &str, e: &Employee, port: u16) -> io::Result<HookFiles>
pub fn launch_argv(e: &Employee, f: &HookFiles) -> Vec<String>

pub enum Hook {
    Prompt { text: String },                                              // UserPromptSubmit
    Said { message_id: String, index: u32, done: bool, delta: String },   // MessageDisplay
    ToolStarted { id: String, tool: String, target: String },             // PreToolUse. target은 파일 이름이나 명령 첫 줄
    ToolFinished { id: String },                                          // PostToolUse
    Stopped { last: Option<String> },                                     // Stop
    Ask(Ask),                                                             // PermissionRequest
    Other,
}
pub struct Ask { pub tool: String, pub change: Change }
pub enum Change { Edit { file: String, old: String, new: String }, Write { file: String, content: String }, Command { command: String, why: Option<String> }, Other { json: String }, NeedsToolScreen }
pub struct HookCall { pub session: Uuid, pub hook: Hook }
pub fn parse_hook(body: &[u8]) -> Result<HookCall, serde_json::Error>
```

- 실행 인자: 처음은 `claude --session-id <uuid> --append-system-prompt-file <role> --settings <settings>`. `has_talked`면 `--session-id` 대신 `--resume <uuid>`. 한 번도 말하지 않은 대화는 저장되지 않아 `--resume`이 `No conversation found`로 끝남. 말하지 않았으면 같은 번호로 `--session-id`를 다시 써도 됨(2026-12-22 확인)
- `role` 파일: 직원 이름과 직무, 그 아래 회사의 `notes`(모두에게 알릴 것). `notes`가 비었으면 그 절을 넣지 않음
- `--permission-mode`는 넣지 않음. 사용자의 원래 설정을 따름
- 설정 파일의 훅: `MessageDisplay`, `PreToolUse`, `PostToolUse`, `PermissionRequest`, `UserPromptSubmit`, `Stop`. 모두 `type: http`, `url: http://127.0.0.1:<port>/hook/<id>`, `headers: {"x-dot-token": <token>}`
- `timeout`: `PermissionRequest`는 86400초, 나머지는 5초
- `AskUserQuestion`과 `ExitPlanMode`는 허용만으로 답할 수 없어 `NeedsToolScreen`으로 봄

- [x] 실패하는 시험을 씀. 훅 본문은 기술 시험에서 받은 모양을 `tests/fixtures/*.json`에 둠(경로는 `C:\\work\\calc.py`로 바꿈)
```rust
#[test] fn id_rules()                    // "ssuk" 됨, "쑥"·""·"A"·25자 안 됨. terminal_name == "dot-ssuk"
#[test] fn first_launch_and_resume()     // 위 두 인자 순서 그대로. "--permission-mode"가 없음
#[test] fn role_file_has_company_notes() // 이름 "쑥", 직무, notes "테스트를 먼저 쓸 것"이 있음. notes가 비면 "모두에게 알릴 것" 제목도 없음
#[test] fn settings_point_to_this_employee() // url이 http://127.0.0.1:4100/hook/ssuk, 헤더에 토큰, PermissionRequest timeout 86400
#[test] fn parses_edit_request()         // Change::Edit { file: "C:\\work\\calc.py", old: "    return a - b", new: "    return a + b" }
#[test] fn parses_command_request()      // Change::Command { command: "npm install", why: Some("Install packages") }
#[test] fn unknown_tool_keeps_everything() // Change::Other의 json에 받은 tool_input이 모두 들어 있음
#[test] fn question_needs_tool_screen()  // AskUserQuestion → NeedsToolScreen
#[test] fn unknown_event_is_other()      // 모르는 hook_event_name → Hook::Other. 오류가 아님
```
- [x] `cargo test -p dot-core claude employee` 실패 확인 → 구현 → `9 passed` 확인
- [x] 커밋: `feat: launch claude code employees with hooks`

### 작업 4: 훅 서버

**파일:** 만듦 `crates/dot-core/src/hooks.rs`

**쓰는 것:** `parse_hook`, `Hook`, `Ask`, `EmployeeId`

**만드는 것:**
```rust
pub enum Answer { Allow, Deny { message: Option<String> } }
#[derive(Clone, Copy, PartialEq, Eq, Hash)] pub struct AskId(pub Uuid);   // 요청마다 새로 만듦. 저장된 지난 요청과 겹치지 않음
pub enum Incoming {
    Hook { employee: EmployeeId, call: HookCall },                              // Ask는 여기로 오지 않음
    Ask { employee: EmployeeId, id: AskId, ask: Ask, reply: oneshot::Sender<Answer> },
    AskGone { employee: EmployeeId, id: AskId },                                // 도구가 먼저 연결을 끊음
}
pub type Tokens = Arc<RwLock<HashMap<EmployeeId, String>>>;
pub struct HookServer { pub port: u16, pub moved: bool }                        // moved: 원하던 포트를 못 씀
impl HookServer { pub async fn start(wanted: Option<u16>, tokens: Tokens, tx: UnboundedSender<Incoming>) -> io::Result<HookServer> }
```

- `POST /hook/{id}` 하나뿐임. 토큰이 없거나 다르면 401이고 `tx`로 아무것도 보내지 않음
- `Ask`가 아니면 바로 `{}`로 답함. 도구를 기다리게 하지 않음
- `Ask`는 `reply`를 기다렸다가 아래로 답함. `reply`가 버려지면 `{}`(결정 없음)
- `NeedsToolScreen`은 바로 `{}`로 답하고 `Incoming::Ask`를 보냄. 그 `reply`는 쓰이지 않음
- 연결이 끊기면 axum이 처리 중인 함수를 버림. `Drop`에서 `AskGone`을 보냄. 답을 돌려준 뒤에는 보내지 않음

```json
{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}
{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"deny","message":"사용자가 거절했어요. 테스트부터 써 줘"}}}
```
할 말이 없을 때의 `message`는 `사용자가 거절했어요.`

- [x] 실패하는 시험을 씀. 진짜 포트에 `reqwest`(시험용)로 요청함
```rust
#[tokio::test] async fn wrong_token_is_refused()          // 401, 채널이 비어 있음
#[tokio::test] async fn normal_hook_answers_at_once()     // 본문 "{}", 1초 안
#[tokio::test] async fn allow_only_after_reply()          // 300ms 동안 응답 없음 → Answer::Allow 보냄 → behavior == "allow"
#[tokio::test] async fn deny_carries_message()            // 위 두 번째 JSON과 같음
#[tokio::test] async fn dropped_reply_decides_nothing()   // reply를 버리면 본문 "{}". "allow"라는 글자가 없음
#[tokio::test] async fn hang_up_sends_ask_gone()          // 클라이언트가 끊으면 같은 AskId의 AskGone
#[tokio::test] async fn answered_ask_is_not_gone()        // 답한 뒤에는 AskGone이 오지 않음
#[tokio::test] async fn busy_port_moves()                 // 쓰고 있는 포트를 주면 moved == true이고 다른 포트로 열림
#[tokio::test] async fn listens_on_loopback_only()        // local_addr().ip()가 127.0.0.1
```
- [x] `cargo test -p dot-core hooks` 실패 확인 → 구현 → `9 passed` 확인
- [x] 커밋: `feat: receive claude code hooks`

### 작업 5: 채팅 만들기

**파일:** 만듦 `crates/dot-core/src/chat.rs`

**쓰는 것:** `Hook`, `Change`, `AskId`, `Answer`

**만드는 것:**
```rust
#[derive(Serialize, Deserialize)] pub enum Entry {          // 대화 파일에 한 줄씩 저장되는 것
    Hook(Hook), Command { text: String }, Asked { id: AskId, ask: Ask }, Answered { id: AskId, answer: Answered }, Notice { text: String },
}
pub enum Answered { Allowed, Denied { message: Option<String> }, Elsewhere }
pub enum Item {
    Me { text: String }, Command { text: String }, Said { text: String, done: bool },
    Did { steps: Vec<Step> }, Asked { id: AskId, ask: Ask, answer: Option<Answered> }, Notice { text: String },
}
pub struct Step { pub tool: String, pub target: String, pub done: bool }
#[derive(Default)] pub struct Chat { pub items: Vec<Item> }
impl Chat { pub fn apply(&mut self, e: &Entry); pub fn open_ask(&self) -> Option<AskId> }
```

- 내 말은 `Prompt` 훅으로만 만듦. 도구 화면에서 친 말도 채팅에 나오고, 두 번 나오지 않음
- `/`로 시작하는 말은 보내는 순간 `Command`로 넣고, 바로 뒤에 같은 글의 `Prompt`가 오면 버림
- 같은 `message_id`의 `Said`는 `index` 순서로 붙임
- 이어서 온 도구 사용은 `Did` 하나에 모음. 직원이 말하면 새로 시작함
- `Stopped`가 오면 끝나지 않은 `Said`와 `Step`을 끝난 것으로 바꿈. 이 턴에 `Said`가 없었으면 `last`를 `Said`로 넣음

- [x] 실패하는 시험을 씀
```rust
#[test] fn streams_one_message()          // delta "안녕\n", "하세요" → Said { text: "안녕\n하세요", done: true } 하나
#[test] fn groups_tool_steps()            // Read, Glob, 말, Edit → Did(2개), Said, Did(1개)
#[test] fn command_is_not_doubled()       // Command "/review" 뒤 Prompt "/review" → 항목 1개
#[test] fn same_words_twice_are_kept()    // Prompt "계속" 두 번 → Me 2개
#[test] fn answered_elsewhere()           // Asked 뒤 Answered(Elsewhere) → open_ask() == None
#[test] fn stop_fills_missing_message()   // Said 없이 Stopped { last: Some("끝") } → Said "끝"
#[test] fn replay_gives_same_chat()       // Entry를 JSON으로 바꿨다가 다시 적용해도 items가 같음
```
- [x] `cargo test -p dot-core chat` 실패 확인 → 구현 → `7 passed` 확인
- [x] 커밋: `feat: build chat from hooks`

### 작업 6: 저장

**파일:** 만듦 `crates/dot-core/src/store.rs`

**쓰는 것:** `Employee`, `Entry`

**만드는 것:**
```rust
#[derive(Default, Serialize, Deserialize)] pub struct CompanyFile { pub version: u32, pub hook_port: Option<u16>, pub name: String, pub folder: PathBuf, pub notes: String, pub employees: Vec<Employee> }
pub struct Store
impl Store {
    pub fn open(dir: PathBuf) -> io::Result<Store>;                 // 층 하나의 폴더. building.rs가 정함
    pub fn load(&self) -> Result<CompanyFile, StoreError>;          // 파일이 없으면 기본값. version은 1
    pub fn save(&self, c: &CompanyFile) -> io::Result<()>;          // 임시 파일에 쓰고 이름을 바꿈
    pub fn append(&self, id: &EmployeeId, e: &Entry) -> io::Result<()>;
    pub fn entries(&self, id: &EmployeeId) -> io::Result<Vec<Entry>>;
    pub fn hook_dir(&self, id: &EmployeeId) -> PathBuf;
}
```
자리: `company.json`, `chats/<id>.jsonl`, `hooks/<id>/`

- [x] 실패하는 시험을 씀
```rust
#[test] fn company_round_trip()             // 회사 이름 "도토리상점", notes, 직원 이름 "쑥"이 그대로 돌아옴
#[test] fn missing_files_are_empty()        // load는 기본값, entries는 빈 목록
#[test] fn half_written_last_line()         // 온전한 2줄과 잘린 1줄 → 2개. 그 뒤 append해도 3번째가 읽힘
#[test] fn broken_company_file_is_kept()    // 깨진 company.json → Err(StoreError::Broken { path }). 파일을 덮어쓰지 않음
```
- [x] `cargo test -p dot-core store` 실패 확인 → 구현 → `4 passed` 확인
- [x] 커밋: `feat: persist company and chats`

### 작업 7: 회사(한 층)

**파일:** 만듦 `crates/dot-core/src/company.rs`

**쓰는 것:** 작업 2~6의 모든 것

**만드는 것:**
```rust
pub enum Order { StartFresh(EmployeeId), EditCompany { name: String, notes: String }, Hire { id: EmployeeId, name: String, role: String }, ClockIn(EmployeeId), ClockOut(EmployeeId), Say { to: EmployeeId, text: String }, Answer { to: EmployeeId, ask: AskId, answer: Answer }, OpenScreen(EmployeeId), CloseScreen(EmployeeId) }
pub enum Presence { Out, Starting, Idle, Working { doing: Option<String> }, Waiting, Done, Trouble, Unknown }
pub struct Desk { pub employee: Employee, pub presence: Presence, pub chat: Chat, pub screen: ScreenWish, pub unsent: Option<Unsent>, pub needs_restart: bool, pub failed: Option<String> }   // failed: 출근하지 못한 까닭
pub enum ScreenWish { Closed, Open { why: Why } }
pub enum Why { Asked, Command, FirstStart, NoButtons }
pub struct Unsent { pub text: String, pub why: String }
pub struct View { pub name: String, pub folder: PathBuf, pub notes: String, pub desks: Vec<Desk>, pub waiting: usize, pub core: CoreState }  // waiting: Waiting, Done, Trouble의 수
pub enum CoreState { Connecting, Ready, Missing }        // Missing: 파이프가 없음
pub enum Refused { FolderMissing, FolderInUse, IdTaken, SomeoneIsWorking, CoreMissing }
pub trait Core { /* run, send, read, kill, remove, attach: Herdr와 같은 모양. 시험에서 바꿔 끼움 */ }
pub struct Company
impl Company {
    pub fn new(core: impl Core + 'static, store: Store, hooks: HookServer, tokens: Tokens) -> Result<Company, StoreError>;
    // building.rs가 store.load()의 hook_port로 HookServer를 먼저 열고 넘김. new가 새 포트를 저장하고 tokens를 채움
    pub async fn order(&mut self, o: Order) -> Result<(), Refused>;
    pub async fn on_core(&mut self, e: CoreEvent);
    pub async fn on_hook(&mut self, i: Incoming);
    pub async fn tick(&mut self, now: Instant);
    pub fn view(&self) -> View;
    pub async fn screen(&self, id: &EmployeeId, cols: u16, rows: u16) -> Result<Attached, HerdrError>;   // 도구 화면을 그릴 때 화면 쪽이 부름
}
```

규칙은 모두 여기에 둠. 화면은 `View`를 그리고 `Order`를 보내기만 함.

| 때 | 하는 일 |
| --- | --- |
| 채용 | 아이디는 이 회사 안에서만 하나뿐이면 됨. 겹치면 `IdTaken` |
| 출근 | 훅 파일을 새로 쓰고 회사 폴더에서 터미널을 엶. 폴더가 없어졌으면 `FolderMissing`. 라벨 `dot=<id>` |
| 출근이 안 됨: `run`이 오류를 주거나, 첫 상태 보고 전에 터미널이 끝남 | `presence = Trouble`, `failed`에 오류나 `read`로 읽은 마지막 화면을 넣음. 자동으로 다시 하지 않음 |
| `StartFresh` | 새 `session`을 만들고 `has_talked = false`로 바꿔 출근시킴. 채팅에 `Notice` "새 대화로 시작했어요" |
| 앱을 켤 때 답하지 않은 `Asked`가 저장돼 있음 | `Answered(Elsewhere)`를 이어 적어 닫음. 답을 돌려줄 연결이 이미 없기 때문임 |
| 첫 `Prompt` 훅 | `has_talked = true`로 저장 |
| 앱을 다시 켬 | `Snapshot`에서 이름이 `dot-<id>`인 산 터미널을 그 직원과 이음. 채팅에 `Notice` "앱이 꺼진 동안의 대화는 여기에 없어요"를 한 번 넣음 |
| 포트가 바뀜(`moved`) | 이미 산 직원은 `needs_restart = true` |
| 출근하고 10초 동안 상태 보고가 없음 | 도구 화면을 엶(`FirstStart`). 폴더를 믿는지 묻는 중일 수 있음 |
| 상태가 `blocked`인데 1초 안에 열린 결재가 없음 | 도구 화면을 엶(`NoButtons`) |
| `NeedsToolScreen` 요청 | 도구 화면을 엶(`NoButtons`) |
| `/`로 시작하는 말을 보냄 | 도구 화면을 엶(`Command`). `/compact`와 `/clear`는 열지 않음. 뒤에 명령마다 정하게 바뀜(`shared/design/employee-chat.md`) |
| 도구 화면이 `Command`로 열린 뒤 `Prompt`나 `Said`가 옴 | 글로 답하는 명령이었으므로 닫음 |
| 상태가 `blocked`에서 다른 것으로 바뀜 | `NoButtons`로 연 도구 화면을 닫음 |
| 보내기가 `Blocked`, `Lost`, `started: false` | `unsent`에 글과 까닭을 남김. 자동으로 다시 보내지 않음 |
| 훅의 `session`이 저장된 것과 다름(`/clear`) | 직원의 `session`을 바꿔 저장 |
| `Answer` | 열려 있는 그 `AskId`에만 보냄. 이미 닫혔으면 아무 일도 하지 않음 |

- [x] 가짜 `Core`로 실패하는 시험을 씀. 시간은 `tick`에 넘겨 조절함
```rust
#[tokio::test] async fn hire_and_clock_in()             // run의 name "dot-ssuk", cwd는 회사 폴더. Prompt 훅 전에는 has_talked == false, 뒤에는 true로 저장됨
#[tokio::test] async fn same_id_is_refused()            // 두 번째 "ssuk" → Err(IdTaken)
#[tokio::test] async fn restart_reconnects_live_employee() // 같은 Store로 다시 만들고 Snapshot을 주면 Out이 아니고 지난 대화가 있음. 마지막 항목이 Notice
#[tokio::test] async fn stored_open_ask_is_closed_on_load() // 답 없는 Asked가 저장된 채로 new → open_ask() == None
#[tokio::test] async fn blocked_after_restart_opens_screen() // 위 상태에서 blocked → 1초 뒤 Open { why: NoButtons }
#[tokio::test] async fn failed_start_shows_reason()     // 상태 보고 전에 Finished, read가 "No conversation found" → Trouble이고 failed에 그 글. run은 한 번만
#[tokio::test] async fn start_fresh_uses_new_session()  // argv에 --session-id와 전과 다른 uuid
#[tokio::test] async fn answered_in_terminal_closes_card()   // AskGone → Answered(Elsewhere)
#[tokio::test] async fn silence_opens_first_start_screen()   // 9초에는 Closed, 10초에 FirstStart
#[tokio::test] async fn picker_command_opens_and_text_command_closes() // "/model"은 열린 채, "/review"는 Prompt가 오면 닫힘
#[tokio::test] async fn failed_send_keeps_text()        // started:false → unsent.text가 보낸 글과 같음. send가 한 번만 불림
#[tokio::test] async fn late_answer_is_ignored()        // AskGone 뒤의 Allow는 아무 데도 가지 않음
#[tokio::test] async fn moved_port_marks_live_employee() // needs_restart == true
#[tokio::test] async fn clear_updates_session()         // 다른 session의 훅 → 저장된 session이 바뀜
```
- [x] `cargo test -p dot-core company` 실패 확인 → 구현 → `14 passed` 확인
- [x] 커밋: `feat: coordinate employees, chats and approvals`

### 작업 8: 건물(여러 층)

**파일:** 만듦 `crates/dot-core/src/building.rs`

**쓰는 것:** `Company`, `Order`, `View`, `Refused`, `HookServer`, `Store`, `start_session`, `stop_session`

**만드는 것:**
```rust
pub struct FloorId(String);                              // 무작위 16진수 8자. 다시 쓰지 않음. herdr 세션 이름은 "dot-<id>"
pub struct Floor { pub id: FloorId, pub number: u32, pub closed: bool }
#[derive(Default)] pub struct BuildingFile { pub version: u32, pub floors: Vec<Floor>, pub last: Option<FloorId> }
pub enum BuildingOrder { MoveIn { name: String, folder: PathBuf }, CloseDoor(FloorId), Reopen(FloorId), GoTo(FloorId), On(FloorId, Order) }
pub struct FloorView { pub floor: Floor, pub name: String, pub waiting: usize, pub working: usize, pub staff: usize, pub broken: Option<String> }
pub struct BuildingView { pub floors: Vec<FloorView>, pub here: Option<(FloorId, View)> }   // 들어가 있는 층의 View만 줌
pub trait Sessions { /* start(session) -> impl Core와 CoreEvent 받는 쪽, stop(session). 시험에서 바꿔 끼움 */ }
pub struct Building
impl Building {
    pub async fn open(root: PathBuf, sessions: impl Sessions + 'static) -> io::Result<Building>;   // 앱은 ProjectDirs의 data_local_dir를 넘김
    pub async fn order(&mut self, o: BuildingOrder) -> Result<(), Refused>;
    pub async fn step(&mut self);                        // 어느 층의 이벤트든 하나 처리하고 돌아옴
    pub fn view(&self) -> BuildingView;
    pub async fn screen(&self, id: &EmployeeId, cols: u16, rows: u16) -> Result<Attached, HerdrError>;   // 들어가 있는 층의 직원만
}
```
자리: `building.json`, `floors/<id>/`(작업 6의 `Store` 하나)

| 때 | 하는 일 |
| --- | --- |
| 회사 들이기 | 가장 높은 번호 다음 층을 줌. 폴더가 없으면 `FolderMissing`, 다른 층이 쓰는 폴더이거나 그 안팎이면 `FolderInUse`. 문 닫은 층의 폴더도 쓰는 중으로 봄 |
| 앱을 켬 | 문이 열린 층마다 세션을 켜고 훅 서버를 하나씩 엶. 마지막에 있던 층으로 감 |
| 한 층을 열지 못함(깨진 파일, core 없음) | 그 층만 `broken`에 까닭을 적음. 다른 층은 그대로 엶 |
| 문 닫기 | 일하는 중이거나 나를 기다리는 직원이 있으면 `SomeoneIsWorking`. 아니면 모두 퇴근시키고 그 층의 세션만 끔. 파일은 지우지 않음 |
| 앱을 끔 | 세션을 끄지 않음. 직원이 계속 일함 |

- [x] 가짜 `Sessions`로 실패하는 시험을 씀
```rust
#[tokio::test] async fn floors_use_their_own_session_port_and_folder() // 두 층의 세션 이름, 훅 포트, 저장 폴더가 모두 다름
#[tokio::test] async fn same_employee_id_on_two_floors()  // 두 층에 "ssuk" → 둘 다 됨. 한쪽의 결재 요청은 그 층의 waiting만 1로 만듦
#[tokio::test] async fn token_of_other_floor_is_refused() // 1층 열쇠로 2층 훅 서버에 보내면 401
#[tokio::test] async fn other_floors_show_only_counts()   // here는 들어간 층 하나뿐
#[tokio::test] async fn folder_in_use_is_refused()        // 같은 폴더, 하위 폴더, 상위 폴더, 대소문자만 다른 경로 → Err(FolderInUse)
#[tokio::test] async fn one_broken_floor_does_not_stop_others() // 1층 company.json이 깨짐 → 1층 broken, 2층은 직원이 보임
#[tokio::test] async fn close_door_refuses_while_working() // Err(SomeoneIsWorking), kill과 stop이 불리지 않음
#[tokio::test] async fn close_and_reopen_keeps_chats()    // 닫으면 그 세션만 stop. 다시 열면 층 번호와 대화가 그대로
```
- [x] `cargo test -p dot-core building` 실패 확인 → 구현 → `8 passed` 확인
- [x] 커밋: `feat: keep each company on its own floor`

### 작업 9: 도구 화면

**파일:** 만듦 `crates/dot-app/{Cargo.toml,src/keys.rs,src/tool_screen.rs}`

**쓰는 것:** `Attached`, `ScreenInput`

**만드는 것:**
```rust
// keys.rs
pub struct InputMode { pub win32: bool, pub app_cursor: bool, pub bracketed_paste: bool }
pub fn text(s: &str, m: InputMode) -> Vec<u8>;
pub fn key(k: egui::Key, mods: egui::Modifiers, m: InputMode) -> Option<Vec<u8>>;
pub fn paste(s: &str, m: InputMode) -> Vec<u8>;
// tool_screen.rs
pub struct ToolScreen
impl ToolScreen { pub fn new(a: Attached, cols: u16, rows: u16) -> Self; pub fn ui(&mut self, ui: &mut egui::Ui); }
```

- win32 형식은 `CSI Vk;Sc;Uc;Kd;Cs;Rc _`. 한글은 `Vk=0`이고 UTF-16 단위마다 누름과 뗌을 보냄
- `CSI ?9001h`와 `CSI ?9001l`이 두 번에 나뉘어 와도 알아봄
- 조합 중인 글자는 커서 자리에 그림. 확정된 글자만 보냄. `IMEPurpose::Terminal`을 씀
- 글꼴은 `CascadiaMono.ttf`, 한글은 `malgun.ttf`. 없으면 egui 기본 글꼴
- 그리는 방법은 기술 시험에서 확인함: 한 줄에서 색이 같은 글자를 모아 그리고, 두 칸 글자는 가운데에 맞춤

- [x] 실패하는 시험을 씀
```rust
#[test] fn hangul_win32()        // text("값", win32) == "\x1b[0;0;44050;1;0;1_\x1b[0;0;44050;0;0;1_"
#[test] fn enter_win32()         // key(Enter) == "\x1b[13;28;13;1;0;1_\x1b[13;28;13;0;0;1_"
#[test] fn hangul_plain()        // text("값", plain) == "값".as_bytes()
#[test] fn arrows_follow_mode()  // 위 화살표: 보통 "\x1b[A", app_cursor "\x1bOA"
#[test] fn ctrl_c_plain()        // [3]
#[test] fn paste_strips_end_mark() // 붙인 글 안의 "\x1b[201~"를 지우고 200~, 201~로 감쌈
#[test] fn mode_switch_split_in_two() // "\x1b[?90" 다음 "01h" → win32 == true
```
- [x] `cargo test -p dot-app keys tool_screen` 실패 확인 → 구현 → `7 passed` 확인
- [x] 커밋: `feat: show the tool screen inside the app`

### 작업 10: 채팅 화면

**파일:** 만듦 `crates/dot-app/src/{main.rs,theme.rs,chat_view.rs,approval_card.rs}`, `assets/fonts/`(Galmuri11, Galmuri14와 OFL 글)

**쓰는 것:** `Building`, `BuildingView`, `BuildingOrder`, `Order`, `ToolScreen`

**만드는 것:**
```rust
pub enum ChatAction { None, Say(String), Answer(AskId, Answer), OpenScreen, CloseScreen, ClockIn, StartFresh }
pub fn chat(ui: &mut egui::Ui, desk: &Desk, draft: &mut String, screen: Option<&mut ToolScreen>) -> ChatAction
pub fn approval_card(ui: &mut egui::Ui, ask: &Ask, reason: &mut String) -> Option<Answer>
pub fn diff_lines(old: &str, new: &str) -> Vec<(char, String)>      // ' ', '-', '+'
```

- 모습은 `shared/design/images/chat-office.png`의 오른쪽 채팅을 따름
- 색: 먹색 `#2a2433`, 종이 `#f4ecd8`, 종이 그늘 `#e8dcc0`, 빨강 `#c8402f`, 초록 `#37907a`, 노랑 `#b98022`. 테두리 3픽셀, 둥근 모서리 없음
- 왼쪽: 층 버튼(번호, 기다리는 일 수), 그 아래에 지금 층의 회사 이름과 직원 상태. 다음 계획에서 건물과 사무실로 바뀜
- 층을 옮기면 쓰던 글은 층과 직원마다 따로 남음. 다른 회사 직원에게 잘못 보내는 일을 막음
- 회사 들이기는 이름과 폴더, 채용은 이름, 아이디, 직무만 받는 임시 화면
- 엔터는 보내기, Shift+엔터는 줄바꿈. **한글을 조합하는 중의 엔터는 보내지 않음**
- `failed`가 있으면 까닭과 "다시 출근", "새 대화로 출근" 버튼을 보임
- `unsent`가 있으면 글을 입력 칸에 되돌리고 까닭을 위에 보임
- 결재 칸: 바꿀 내용, 허용, 거절. 허용과 거절에는 키보드 단축키를 두지 않음. 채팅에 엔터를 치다가 허용되는 일을 막음
- 결재 칸이 새로 뜨고 0.5초 동안은 버튼이 눌리지 않음
- 앱 로직은 tokio 스레드에서 돌고, 화면에는 `BuildingView`를 넘김. 바뀔 때만 다시 그림

- [x] 실패하는 시험을 씀. 화면 시험은 `egui_kittest`를 씀
```rust
#[test] fn diff_marks_changed_lines()      // "a\nb" → "a\nc": [(' ',"a"), ('-',"b"), ('+',"c")]
#[test] fn enter_sends_and_shift_enter_does_not()
#[test] fn enter_while_composing_does_not_send() // Preedit "가"가 있는 동안의 Enter → ChatAction::None
#[test] fn allow_needs_a_click()           // Enter, Space, Y를 눌러도 None. 클릭하면 Allow
#[test] fn fresh_card_ignores_clicks()     // 뜬 지 0.4초 클릭 → None, 0.6초 클릭 → Allow
#[test] fn deny_sends_reason()             // "테스트부터" → Deny { message: Some("테스트부터") }
#[test] fn answered_card_has_no_buttons()  // Elsewhere → "도구 화면에서 답했어요", 버튼 없음
#[test] fn unsent_text_returns_to_draft()
#[test] fn draft_stays_with_its_floor()    // 1층 쑥에게 쓰던 글이 2층 쑥의 입력 칸에 없음. 돌아오면 그대로 있음
```
- [x] `cargo test -p dot-app` 실패 확인 → 구현 → 작업 9까지 합쳐 `16 passed` 확인
- [x] 1280×800과 800×600에서 화면을 찍어 시안과 견줌. 글이 잘리거나 겹치지 않는지 봄
- [x] 커밋: `feat: chat with an employee`

### 작업 11: 진짜로 해 보기

**파일:** 고침 `README.md`, `.siloroot/shared/architecture.md`, `.siloroot/shared/design/employee-chat.md`

허락과 결재는 사람이 직접 누름. 에이전트가 대신 누르지 않음.

- [ ] `cargo build --release` 뒤 앱을 켜고 연습용 폴더 두 개로 회사 둘을 들여 같은 이름의 직원을 한 명씩 출근시킴. 빌드와 앱 켜기는 됨. 두 층은 시험 프로그램으로만 해 봄(2026-12-22)
- [ ] 사람이 함께 확인함(2026-12-22 현재). 남은 것: 허용 버튼, 폴더 신뢰에 답하면 화면이 닫히는지, 직접 만든 명령, `/compact`, 두 층에서 함께 일하기. 나머지는 진짜 Claude Code로 돌린 시험 프로그램에서 됨

| 할 일 | 되어야 하는 것 |
| --- | --- |
| 처음 쓰는 폴더로 출근 | 도구 화면이 저절로 열리고, 답하면 닫힘 |
| 한글로 긴 말 보내기 | 채팅에 한 번만 나옴 |
| 파일을 고치게 하고 **허용** | 파일이 바뀌고 직원이 이어서 일함 |
| 다시 고치게 하고 **할 말을 적어 거절** | 파일이 그대로이고 직원이 그 말을 따름 |
| 도구 화면을 열어 거기서 답하기 | 채팅의 버튼이 사라짐 |
| `/model`, `/compact`, 직접 만든 명령 | 앞의 것은 화면이 열리고 나머지는 채팅에 나옴 |
| 결재가 떠 있을 때 앱을 껐다 켜기 | 지난 대화가 보이고 도구 화면이 열림 |
| 직원이 일하는 중에 앱을 끄기 | 직원이 멈추지 않음 |
| 퇴근했다가 다시 출근 | 전에 하던 대화를 기억함 |
| 2층에서 결재 요청이 올 때 1층 보기 | 2층 버튼에 수만 붙고 내용은 보이지 않음 |
| 1층 문 닫기 | 2층 직원은 계속 일함 |

- [x] 안 된 것은 `shared/issues/`에 하나씩 적고 고침
- [x] `employee-chat.md`의 확인 목록, `architecture.md`의 부품과 흐름을 채움. README에 실행 방법을 씀
- [x] 커밋: `docs: describe the chat build`

## 검토에서 나왔지만 미룬 것

- 앱을 닫으면 아직 전하지 못한 말이 사라짐. 차례를 기다리는 말, 출근하는 중이거나 폴더 신뢰를 묻는 동안 보낸 말("출근하면 전할게요"), 쓰던 글이 모두 해당함
- herdr-core가 죽으면 앱을 다시 켜야 함
- 결재 칸의 "도구 화면에서 답했어요"가 사실과 다른 경우가 있음
- 퇴근하거나 중단한 뒤 "말하는 중…"이 남을 수 있음
- 거절된 `/명령`이 보낸 것처럼 보임
- `/model` 화면이 이어지던 말 때문에 닫힐 수 있음
- 보낸 말이 도착했는지를 글의 일부로 맞춰 봄
- 긴 대화를 자주 복사해 느려질 수 있음
- 도구 화면으로 오는 출력의 양에 제한이 없음
- 도구 화면을 붙이지 못하면 닫았다 다시 열어야 함
- 뒤에서 일하는 부분이 죽어도 화면에 보이지 않음
- 거절할 때 할 말 칸을 여러 결재 요청이 같이 씀
- 줄바꿈 방식만 바뀐 것은 바뀐 줄로 보이지 않음
- Claude Code 안에서 앱을 켜면 `CLAUDE_`로 시작하는 다른 설정(Bedrock 등)도 직원에게 넘어가지 않음

## 이 계획에 없는 것

- 픽셀 사무실, 인사팀, 결재함, 보고서, 도구실, Codex: 다음 계획들. 순서는 `shared/requirements/first-version.md`
- `/` 명령 목록: 이 계획에서는 쳐서 보내는 것까지 됨. 그 뒤에 만듦(`shared/design/employee-chat.md`)
- 앱이 꺼진 동안의 대화: 훅을 받지 못해 채팅에 빠짐. 다시 켜면 그 사이가 비었다고 알리기만 함(작업 7)
- 회사마다 다른 계정: 도구실 계획에서 만듦. 이 계획에서는 모든 층이 이 컴퓨터의 계정을 씀
- 직원끼리 같은 파일을 고칠 때 나누기: `shared/design/floors.md`의 정할 것
