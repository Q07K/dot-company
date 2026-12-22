use super::*;
use crate::employee::Job;
use crate::meeting::Pause;
use crate::report::Reply;
use crate::tools::OwnTool;
use crate::{
    chat::Item,
    claude::{HookCall, parse_hook},
    herdr::Status,
};
use serde_json::{Value, json};
use std::{path::Path, sync::Mutex};
use tokio::sync::{mpsc::unbounded_channel, oneshot};

/// 부른 것을 적고, 정해 둔 답을 주는 core.
#[derive(Default)]
pub(crate) struct FakeCore {
    pub runs: Mutex<Vec<Run>>,
    pub sent: Mutex<Vec<String>>,
    pub killed: Mutex<Vec<String>>,
    pub entered: Mutex<Vec<String>>,
    pub run_fails: Mutex<Option<String>>,
    pub send_fails: Mutex<bool>,
    pub send_blocks: Mutex<bool>,
    pub screen: Mutex<String>,
}

#[async_trait::async_trait]
impl Core for FakeCore {
    async fn run(&self, run: Run) -> Result<String, HerdrError> {
        self.runs.lock().unwrap().push(run);
        match self.run_fails.lock().unwrap().clone() {
            Some(message) => Err(HerdrError::Rpc { code: -1, message }),
            None => Ok("t1".into()),
        }
    }
    async fn send(&self, _: &str, text: &str) -> Result<Sent, HerdrError> {
        self.sent.lock().unwrap().push(text.into());
        let started = !*self.send_fails.lock().unwrap();
        // 받지 않은 말은 입력 칸에 남고, 직원은 쉬고 있음
        let idle = !started && !*self.send_blocks.lock().unwrap();
        Ok(Sent { started, idle })
    }
    async fn enter(&self, name: &str) -> Result<(), HerdrError> {
        self.entered.lock().unwrap().push(name.into());
        Ok(())
    }
    async fn read(&self, _: &str) -> Result<String, HerdrError> {
        Ok(self.screen.lock().unwrap().clone())
    }
    async fn kill(&self, name: &str) -> Result<(), HerdrError> {
        self.killed.lock().unwrap().push(name.into());
        Ok(())
    }
    async fn remove(&self, _: &str) -> Result<(), HerdrError> {
        Ok(())
    }
    async fn attach(&self, _: &str, _: u16, _: u16) -> Result<Attached, HerdrError> {
        Err(HerdrError::Lost)
    }
}

pub(crate) fn id(s: &str) -> EmployeeId {
    EmployeeId::new(s).unwrap()
}
pub(crate) fn hire(s: &str) -> Order {
    hire_with(s, ToolId::Claude, None)
}
pub(crate) fn hire_with(s: &str, tool: ToolId, model: Option<&str>) -> Order {
    let model = model.map(Into::into);
    Order::Hire {
        id: id(s),
        profile: profile(tool, model),
    }
}
pub(crate) fn profile(tool: ToolId, model: Option<String>) -> Profile {
    Profile {
        name: "쑥".into(),
        role: "개발자".into(),
        tool,
        model,
        ..Profile::default()
    }
}
pub(crate) fn terminal(name: &str, state: Option<&str>) -> Terminal {
    Terminal {
        address: "t1".into(),
        name: Some(name.into()),
        live: true,
        status: state.map(status),
        labels: Default::default(),
    }
}
fn status(state: &str) -> Status {
    Status {
        state: state.into(),
        kind: None,
        msg: None,
    }
}

struct Bench {
    dir: tempfile::TempDir,
    core: Arc<FakeCore>,
    c: Company,
    start: Instant,
    at: Duration,
}

impl Bench {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("work");
        std::fs::create_dir(&work).unwrap();
        let store = Store::open(dir.path().join("floor")).unwrap();
        let file = CompanyFile {
            name: "도토리상점".into(),
            folder: work,
            ..CompanyFile::default()
        };
        store.save(&file).unwrap();
        Self::on(dir, None).await
    }

    async fn on(dir: tempfile::TempDir, port: Option<u16>) -> Self {
        let core = Arc::new(FakeCore::default());
        let store = Store::open(dir.path().join("floor")).unwrap();
        let (tx, _) = unbounded_channel();
        let tokens = Tokens::default();
        let hooks = HookServer::start(port, tokens.clone(), tx).await.unwrap();
        let c = Company::new(core.clone(), store, hooks, tokens).unwrap();
        // 따로 재면 느린 컴퓨터에서 회사의 시각과 벌어짐
        let (start, at) = (c.now, Duration::ZERO);
        Self {
            dir,
            core,
            c,
            start,
            at,
        }
    }

    /// 앱을 껐다가 다시 켬.
    async fn restart(self, port: Option<u16>) -> Self {
        let Self { dir, c, .. } = self;
        drop(c);
        // 훅 서버가 포트를 놓을 틈을 줌
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        Self::on(dir, port).await
    }

    /// 채용하고 출근해 idle이 된 쑥.
    async fn with_ssuk() -> Self {
        let mut b = Self::starting(ToolId::Claude).await;
        b.status("idle").await;
        b.settle().await;
        b
    }

    /// 출근했지만 아직 상태를 말하지 않은 쑥.
    async fn starting(tool: ToolId) -> Self {
        let mut b = Self::new().await;
        b.c.equip(Arc::new(Tools {
            own: vec![OwnTool {
                id: "mine".into(),
                name: "내 도구".into(),
                command: "mine --go".into(),
            }],
            ..Tools::default()
        }));
        b.c.on_core(CoreEvent::Snapshot(vec![])).await;
        b.c.order(hire_with("ssuk", tool, None)).await.unwrap();
        b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
        b.c.on_core(CoreEvent::Started(terminal("dot-ssuk", None)))
            .await;
        b.settle().await;
        b
    }

    /// 뒤에서 하던 일이 끝나게 함.
    async fn settle(&mut self) {
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        self.c.tick(self.start + self.at).await;
    }

    async fn at(&mut self, ms: u64) {
        self.at = Duration::from_millis(ms);
        self.settle().await;
    }

    async fn status(&mut self, s: &str) {
        self.c
            .on_core(CoreEvent::Status {
                address: "t1".into(),
                status: Some(status(s)),
            })
            .await;
    }

    async fn say(&mut self, text: &str) {
        self.c
            .order(Order::Say {
                to: id("ssuk"),
                text: text.into(),
            })
            .await
            .unwrap();
        self.settle().await;
    }

    fn call(&self, event: &str, more: Value) -> HookCall {
        let mut v = json!({"session_id": self.desk().employee.session, "hook_event_name": event});
        v.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        parse_hook(v.to_string().as_bytes()).unwrap()
    }

    async fn hook(&mut self, event: &str, more: Value) {
        let call = self.call(event, more);
        let employee = id("ssuk");
        self.c.on_hook(Incoming::Hook { employee, call }).await;
    }

    async fn ask(&mut self, tool: &str) -> (AskId, oneshot::Receiver<Answer>) {
        let more = json!({"tool_name": tool, "tool_input": {"command": "npm install"}});
        let call = self.call("PermissionRequest", more);
        let Hook::Ask(ask) = call.hook else { panic!() };
        let (reply, answer) = oneshot::channel();
        let ask_id = AskId(Uuid::new_v4());
        self.c
            .on_hook(Incoming::Ask {
                employee: id("ssuk"),
                session: call.session,
                id: ask_id,
                ask,
                reply,
            })
            .await;
        (ask_id, answer)
    }

    async fn answer(&mut self, ask: AskId, answer: Answer) {
        let to = id("ssuk");
        self.c
            .order(Order::Answer { to, ask, answer })
            .await
            .unwrap();
    }

    fn desk(&self) -> Desk {
        self.c.view().desks.remove(0)
    }

    fn unsent(&self) -> Vec<String> {
        self.desk().unsent.into_iter().map(|u| u.text).collect()
    }

    fn saved(&self) -> Employee {
        let store = Store::open(self.dir.path().join("floor")).unwrap();
        store.load().unwrap().employees.remove(0)
    }

    fn argv(&self) -> Vec<String> {
        self.core.runs.lock().unwrap().last().unwrap().argv.clone()
    }
}

const NO_BUTTONS: ScreenWish = ScreenWish::Open {
    why: Why::NoButtons,
};
const COMMAND: ScreenWish = ScreenWish::Open { why: Why::Command };

#[tokio::test]
async fn hire_and_clock_in() {
    let mut b = Bench::new().await;
    // core와 이어지기 전에는 출근할 수 없음
    b.c.order(hire("ssuk")).await.unwrap();
    assert_eq!(b.desk().presence, Presence::Out);
    assert_eq!(
        b.c.order(Order::ClockIn(id("ssuk"))).await,
        Err(Refused::CoreMissing)
    );
    b.c.on_core(CoreEvent::Snapshot(vec![])).await;
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    assert_eq!(b.desk().presence, Presence::Starting);
    b.settle().await;
    let run = b.core.runs.lock().unwrap().remove(0);
    assert_eq!(run.name, "dot-ssuk");
    assert_eq!(run.cwd, b.dir.path().join("work"));
    assert_eq!(run.labels["dot"], "ssuk");
    b.c.on_core(CoreEvent::Started(terminal("dot-ssuk", None)))
        .await;
    b.status("working").await;
    assert!(matches!(b.desk().presence, Presence::Working { .. }));
    assert!(!b.saved().has_talked);
    b.hook("UserPromptSubmit", json!({"prompt": "안녕"})).await;
    assert!(b.saved().has_talked);
}

#[tokio::test]
async fn same_id_is_refused() {
    let mut b = Bench::new().await;
    b.c.order(hire("ssuk")).await.unwrap();
    assert_eq!(b.c.order(hire("ssuk")).await, Err(Refused::IdTaken));
    assert_eq!(b.c.view().desks.len(), 1);
}

#[tokio::test]
async fn missing_folder_is_refused() {
    let mut b = Bench::new().await;
    b.c.on_core(CoreEvent::Snapshot(vec![])).await;
    b.c.order(hire("ssuk")).await.unwrap();
    std::fs::remove_dir(b.dir.path().join("work")).unwrap();
    assert_eq!(
        b.c.order(Order::ClockIn(id("ssuk"))).await,
        Err(Refused::FolderMissing)
    );
}

#[tokio::test]
async fn restart_reconnects_live_employee() {
    let mut b = Bench::with_ssuk().await;
    b.hook("UserPromptSubmit", json!({"prompt": "안녕"})).await;
    let mut b = b.restart(None).await;
    let snapshot = CoreEvent::Snapshot(vec![terminal("dot-ssuk", Some("idle"))]);
    b.c.on_core(snapshot.clone()).await;
    b.c.on_core(CoreEvent::Lost).await;
    assert_eq!(b.desk().presence, Presence::Unknown);
    b.c.on_core(snapshot).await;
    let d = b.desk();
    assert_eq!(d.presence, Presence::Idle);
    // 연결이 끊겼다 이어진 것은 앱을 다시 켠 것이 아니라 알림이 늘지 않음
    assert!(
        matches!(&d.chat.items[..], [Item::Me { text }, Item::Notice { .. }] if text == "안녕")
    );
}

#[tokio::test]
async fn stored_open_ask_is_closed_on_load() {
    let mut b = Bench::with_ssuk().await;
    b.ask("Bash").await;
    assert!(b.desk().chat.open_ask().is_some());
    let b = b.restart(None).await;
    assert_eq!(b.desk().chat.open_ask(), None);
    let b = b.restart(None).await;
    assert_eq!(b.desk().chat.items.len(), 1);
}

#[tokio::test]
async fn blocked_after_restart_opens_screen() {
    let mut b = Bench::with_ssuk().await;
    b.ask("Bash").await;
    let mut b = b.restart(None).await;
    let snapshot = CoreEvent::Snapshot(vec![terminal("dot-ssuk", Some("blocked"))]);
    b.c.on_core(snapshot).await;
    b.at(900).await;
    assert_eq!(b.desk().screen, ScreenWish::Closed);
    assert_eq!(b.desk().presence, Presence::Waiting);
    b.at(1100).await;
    assert_eq!(b.desk().screen, NO_BUTTONS);
    // 사람이 닫으면 같은 일로 다시 열지 않음
    b.c.order(Order::CloseScreen(id("ssuk"))).await.unwrap();
    b.at(3000).await;
    assert_eq!(b.desk().screen, ScreenWish::Closed);
}

#[tokio::test]
async fn failed_start_shows_reason() {
    let mut b = Bench::new().await;
    b.c.on_core(CoreEvent::Snapshot(vec![])).await;
    b.c.order(hire("ssuk")).await.unwrap();
    *b.core.screen.lock().unwrap() = "No conversation found with session ID\n\n".into();
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    b.c.on_core(CoreEvent::Started(terminal("dot-ssuk", None)))
        .await;
    b.c.on_core(CoreEvent::Finished {
        address: "t1".into(),
    })
    .await;
    b.settle().await;
    let d = b.desk();
    assert_eq!(d.presence, Presence::Trouble);
    assert_eq!(
        d.failed.as_deref(),
        Some("No conversation found with session ID")
    );
    b.at(60_000).await;
    assert_eq!(b.core.runs.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn run_error_shows_reason() {
    let mut b = Bench::new().await;
    b.c.on_core(CoreEvent::Snapshot(vec![])).await;
    b.c.order(hire("ssuk")).await.unwrap();
    *b.core.run_fails.lock().unwrap() = Some("claude not found".into());
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    b.settle().await;
    assert_eq!(b.desk().failed.as_deref(), Some("claude not found"));
    *b.core.run_fails.lock().unwrap() = None;
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    assert_eq!(b.desk().presence, Presence::Starting);
}

#[tokio::test]
async fn start_fresh_uses_new_session() {
    let mut b = Bench::with_ssuk().await;
    b.hook("UserPromptSubmit", json!({"prompt": "안녕"})).await;
    let old = b.desk().employee.session;
    b.c.on_core(CoreEvent::Finished {
        address: "t1".into(),
    })
    .await;
    b.c.order(Order::StartFresh(id("ssuk"))).await.unwrap();
    b.settle().await;
    let argv = b.argv();
    assert_eq!(argv[1], "--session-id");
    assert_ne!(argv[2], old.to_string());
    assert_eq!(argv[2], b.saved().session.to_string());
    assert!(matches!(
        b.desk().chat.items.last(),
        Some(Item::Notice { .. })
    ));
}

#[tokio::test]
async fn clock_out_then_in_resumes() {
    let mut b = Bench::with_ssuk().await;
    b.hook("UserPromptSubmit", json!({"prompt": "안녕"})).await;
    b.c.order(Order::ClockOut(id("ssuk"))).await.unwrap();
    b.settle().await;
    assert_eq!(*b.core.killed.lock().unwrap(), ["dot-ssuk"]);
    b.c.on_core(CoreEvent::Finished {
        address: "t1".into(),
    })
    .await;
    assert_eq!(b.desk().presence, Presence::Out);
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    b.settle().await;
    assert_eq!(b.argv()[1], "--resume");
}

#[tokio::test]
async fn answered_in_terminal_closes_card() {
    let mut b = Bench::with_ssuk().await;
    let (ask, _answer) = b.ask("Bash").await;
    assert_eq!(b.desk().presence, Presence::Waiting);
    assert_eq!(b.c.view().waiting, 1);
    b.c.on_hook(Incoming::AskGone {
        employee: id("ssuk"),
        id: ask,
    })
    .await;
    let d = b.desk();
    assert_eq!(d.chat.open_ask(), None);
    assert!(matches!(
        d.chat.items.last(),
        Some(Item::Asked {
            answer: Some(Answered::Elsewhere),
            ..
        })
    ));
}

#[tokio::test]
async fn answer_reaches_the_tool() {
    let mut b = Bench::with_ssuk().await;
    let (ask, answer) = b.ask("Bash").await;
    b.status("blocked").await;
    b.at(5000).await;
    assert_eq!(b.desk().screen, ScreenWish::Closed);
    b.answer(ask, Answer::Allow).await;
    assert_eq!(answer.await.unwrap(), Answer::Allow);
    assert_eq!(b.desk().chat.open_ask(), None);
    // 답한 직후 상태가 늦게 바뀌어도 도구 화면이 튀어나오지 않음
    b.at(5500).await;
    assert_eq!(b.desk().screen, ScreenWish::Closed);
}

#[tokio::test]
async fn question_opens_tool_screen() {
    let mut b = Bench::with_ssuk().await;
    b.ask("AskUserQuestion").await;
    let d = b.desk();
    assert_eq!(d.screen, NO_BUTTONS);
    assert_eq!(d.chat.open_ask(), None);
    b.status("blocked").await;
    b.status("working").await;
    assert_eq!(b.desk().screen, ScreenWish::Closed);
}

#[tokio::test]
async fn silence_opens_first_start_screen() {
    let mut b = Bench::new().await;
    b.c.on_core(CoreEvent::Snapshot(vec![])).await;
    b.c.order(hire("ssuk")).await.unwrap();
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    b.c.on_core(CoreEvent::Started(terminal("dot-ssuk", None)))
        .await;
    b.at(9000).await;
    assert_eq!(b.desk().screen, ScreenWish::Closed);
    b.at(10_100).await;
    assert_eq!(
        b.desk().screen,
        ScreenWish::Open {
            why: Why::FirstStart
        }
    );
    b.status("idle").await;
    assert_eq!(b.desk().screen, ScreenWish::Closed);
}

#[tokio::test]
async fn picker_command_opens_and_text_command_closes() {
    let mut b = Bench::with_ssuk().await;
    // 고르는 화면은 일을 시작하지 않지만 보내기에 실패한 것이 아님
    *b.core.send_fails.lock().unwrap() = true;
    b.say("/model").await;
    assert_eq!(b.desk().screen, COMMAND);
    assert!(b.unsent().is_empty());
    b.at(60_000).await;
    assert_eq!(b.desk().screen, COMMAND);
    b.c.order(Order::CloseScreen(id("ssuk"))).await.unwrap();
    b.say("/compact").await;
    assert_eq!(b.desk().screen, ScreenWish::Closed);
    b.say("/plan").await;
    assert_eq!(b.desk().screen, COMMAND);
    b.hook("UserPromptSubmit", json!({"prompt": "/plan"})).await;
    assert_eq!(b.desk().screen, ScreenWish::Closed);
}

/// 직원이 일을 시작하는 명령은 답이 채팅으로 옴.
#[tokio::test]
async fn commands_that_start_work_leave_the_screen_closed() {
    let mut b = Bench::with_ssuk().await;
    b.say("/review").await;
    assert_eq!(b.desk().screen, ScreenWish::Closed);
    // 모르는 명령은 무엇이 뜰지 몰라 엶
    b.say("/release-note 1.2").await;
    assert_eq!(b.desk().screen, COMMAND);
    b.c.order(Order::CloseScreen(id("ssuk"))).await.unwrap();
    let mut all = commands::known(&ToolId::Claude);
    all.push(commands::Command {
        name: "/release-note".into(),
        mine: true,
        ..commands::Command::default()
    });
    b.c.learn(&ToolId::Claude, all.clone());
    assert_eq!(*b.desk().commands, all);
    b.say("/release-note 1.2").await;
    assert_eq!(b.desk().screen, ScreenWish::Closed);
}

#[tokio::test]
async fn screen_opened_by_person_stays() {
    let mut b = Bench::with_ssuk().await;
    b.c.order(Order::OpenScreen(id("ssuk"))).await.unwrap();
    b.say("/plan").await;
    b.hook("UserPromptSubmit", json!({"prompt": "/plan"})).await;
    b.status("blocked").await;
    b.at(5000).await;
    b.status("working").await;
    assert_eq!(b.desk().screen, ScreenWish::Open { why: Why::Asked });
}

#[tokio::test]
async fn failed_send_keeps_text() {
    let mut b = Bench::with_ssuk().await;
    *b.core.send_fails.lock().unwrap() = true;
    b.say("테스트를 고쳐 줘").await;
    assert_eq!(b.unsent(), ["테스트를 고쳐 줘"]);
    assert!(b.desk().pending.is_empty());
    b.at(60_000).await;
    assert_eq!(b.core.sent.lock().unwrap().len(), 1);
    b.say("다시").await;
    let unsent = b.desk().unsent;
    assert_eq!(b.unsent(), ["테스트를 고쳐 줘", "다시"]);
    assert!(unsent[0].number < unsent[1].number);
}

#[tokio::test]
async fn text_the_tool_never_took_is_kept_when_it_ends() {
    let mut b = Bench::with_ssuk().await;
    b.say("하나").await;
    b.say("둘").await;
    b.hook("UserPromptSubmit", json!({"prompt": "하나"})).await;
    // 셋은 보내는 중, 넷은 차례를 기다리는 중에 끝남
    for text in ["셋", "넷"] {
        let (to, text) = (id("ssuk"), text.into());
        b.c.order(Order::Say { to, text }).await.unwrap();
    }
    b.c.on_core(CoreEvent::Finished {
        address: "t1".into(),
    })
    .await;
    b.settle().await;
    b.settle().await;
    assert_eq!(b.unsent(), ["둘", "셋", "넷"]);
}

#[tokio::test]
async fn sent_text_is_pending_until_the_tool_takes_it() {
    let mut b = Bench::with_ssuk().await;
    b.say("하나").await;
    b.say("둘").await;
    assert_eq!(*b.core.sent.lock().unwrap(), ["하나", "둘"]);
    assert_eq!(b.desk().pending, ["하나", "둘"]);
    b.hook("UserPromptSubmit", json!({"prompt": "하나"})).await;
    assert_eq!(b.desk().pending, ["둘"]);
}

#[tokio::test]
async fn announcement_reaches_everyone_at_work() {
    let mut b = Bench::with_ssuk().await;
    b.c.order(hire("pat")).await.unwrap();
    let announce = |later| Order::Announce {
        text: "/clear 오늘은 커밋하지 마세요".into(),
        later,
    };
    b.c.order(announce(false)).await.unwrap();
    b.settle().await;
    // 명령으로 읽히지 않게 앞에 말을 붙임
    let text = "[전체 공지] /clear 오늘은 커밋하지 마세요";
    assert_eq!(*b.core.sent.lock().unwrap(), [text]);
    assert_eq!(b.c.view().notes, "");
    // 퇴근한 직원에게 가지 못한 말로 남지 않음
    assert!(b.c.view().desks.iter().all(|d| d.unsent.is_empty()));
    b.c.order(announce(true)).await.unwrap();
    assert_eq!(b.c.view().notes, "/clear 오늘은 커밋하지 마세요");
    b.c.order(announce(true)).await.unwrap();
    let twice = "/clear 오늘은 커밋하지 마세요\n/clear 오늘은 커밋하지 마세요";
    assert_eq!(b.c.view().notes, twice);
}

#[tokio::test]
async fn text_waits_while_an_approval_is_open() {
    let mut b = Bench::with_ssuk().await;
    b.status("working").await;
    let (ask, _answer) = b.ask("Bash").await;
    let text = "공지예요".into();
    let o = Order::Announce { text, later: false };
    b.c.order(o).await.unwrap();
    b.settle().await;
    // 글과 엔터가 허용할지 묻는 화면의 답이 되면 안 됨
    assert!(b.core.sent.lock().unwrap().is_empty());
    b.status("blocked").await;
    b.answer(ask, Answer::Allow).await;
    b.settle().await;
    assert!(b.core.sent.lock().unwrap().is_empty());
    b.status("working").await;
    b.settle().await;
    assert_eq!(*b.core.sent.lock().unwrap(), ["[전체 공지] 공지예요"]);
    assert!(b.unsent().is_empty());
}

#[tokio::test]
async fn text_goes_after_the_answer_without_a_new_status() {
    let mut b = Bench::with_ssuk().await;
    b.status("working").await;
    let (ask, _answer) = b.ask("Bash").await;
    b.say("하나").await;
    b.answer(ask, Answer::Allow).await;
    b.settle().await;
    // 묻던 화면이 아직 닫히지 않았을 수 있음
    assert!(b.core.sent.lock().unwrap().is_empty());
    b.at(2500).await;
    b.settle().await;
    assert_eq!(*b.core.sent.lock().unwrap(), ["하나"]);
    let (ask, _answer) = b.ask("Bash").await;
    b.say("둘").await;
    let employee = id("ssuk");
    b.c.on_hook(Incoming::AskGone { employee, id: ask }).await;
    b.at(5000).await;
    b.settle().await;
    assert_eq!(*b.core.sent.lock().unwrap(), ["하나", "둘"]);
}

#[tokio::test]
async fn text_to_absent_employee_is_kept() {
    let mut b = Bench::new().await;
    b.c.order(hire("ssuk")).await.unwrap();
    b.say("안녕").await;
    assert_eq!(b.unsent(), ["안녕"]);
    assert!(b.core.sent.lock().unwrap().is_empty());
}

#[tokio::test]
async fn late_answer_is_ignored() {
    let mut b = Bench::with_ssuk().await;
    let (ask, mut answer) = b.ask("Bash").await;
    b.c.on_hook(Incoming::AskGone {
        employee: id("ssuk"),
        id: ask,
    })
    .await;
    b.answer(ask, Answer::Allow).await;
    assert!(answer.try_recv().is_err());
    assert!(matches!(
        b.desk().chat.items.last(),
        Some(Item::Asked {
            answer: Some(Answered::Elsewhere),
            ..
        })
    ));
}

#[tokio::test]
async fn moved_port_marks_live_employee() {
    let b = Bench::with_ssuk().await;
    let busy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = busy.local_addr().unwrap().port();
    let mut b = b.restart(Some(port)).await;
    let snapshot = CoreEvent::Snapshot(vec![terminal("dot-ssuk", Some("idle"))]);
    b.c.on_core(snapshot).await;
    assert!(b.desk().needs_restart);
    let store = Store::open(b.dir.path().join("floor")).unwrap();
    assert_ne!(store.load().unwrap().hook_port, Some(port));
    // 새로 출근하면 새 포트를 씀
    b.c.on_core(CoreEvent::Finished {
        address: "t1".into(),
    })
    .await;
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    assert!(!b.desk().needs_restart);
}

#[tokio::test]
async fn clear_updates_session() {
    let mut b = Bench::with_ssuk().await;
    let new = Uuid::new_v4();
    let more = json!({"session_id": new, "prompt": "새로"});
    b.hook("UserPromptSubmit", more).await;
    assert_eq!(b.saved().session, new);
    assert!(b.saved().has_talked);
}

#[tokio::test]
async fn edit_company_is_saved_and_used() {
    let mut b = Bench::new().await;
    b.c.on_core(CoreEvent::Snapshot(vec![])).await;
    b.c.order(hire("ssuk")).await.unwrap();
    b.c.order(Order::EditCompany {
        name: "참나무".into(),
        notes: "테스트를 먼저 쓸 것".into(),
    })
    .await
    .unwrap();
    assert_eq!(b.c.view().name, "참나무");
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    b.settle().await;
    let argv = b.argv();
    let role = std::fs::read_to_string(Path::new(&argv[4])).unwrap();
    assert!(role.contains("테스트를 먼저 쓸 것"));
}

#[tokio::test]
async fn text_waits_until_the_employee_is_ready() {
    let mut b = Bench::new().await;
    b.c.on_core(CoreEvent::Snapshot(vec![])).await;
    b.c.order(hire("ssuk")).await.unwrap();
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    b.c.on_core(CoreEvent::Started(terminal("dot-ssuk", None)))
        .await;
    // 폴더를 믿을지 묻는 화면일 수 있음. 글과 엔터가 그 답이 되면 안 됨
    b.say("하나").await;
    b.say("/compact").await;
    assert!(b.core.sent.lock().unwrap().is_empty());
    assert_eq!(b.desk().pending, ["하나"]);
    b.status("idle").await;
    b.settle().await;
    b.settle().await;
    assert_eq!(*b.core.sent.lock().unwrap(), ["하나", "/compact"]);
}

#[tokio::test]
async fn waiting_text_comes_back_if_the_employee_never_starts() {
    let mut b = Bench::new().await;
    b.c.on_core(CoreEvent::Snapshot(vec![])).await;
    b.c.order(hire("ssuk")).await.unwrap();
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    b.c.on_core(CoreEvent::Started(terminal("dot-ssuk", None)))
        .await;
    b.say("하나").await;
    b.c.on_core(CoreEvent::Finished {
        address: "t1".into(),
    })
    .await;
    b.settle().await;
    assert_eq!(b.unsent(), ["하나"]);
    assert!(b.desk().pending.is_empty());
    assert!(b.core.sent.lock().unwrap().is_empty());
}

#[tokio::test]
async fn moved_port_is_remembered_after_another_restart() {
    let b = Bench::with_ssuk().await;
    let busy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut b = b.restart(Some(busy.local_addr().unwrap().port())).await;
    let snapshot = || CoreEvent::Snapshot(vec![terminal("dot-ssuk", Some("idle"))]);
    b.c.on_core(snapshot()).await;
    assert!(b.desk().needs_restart);
    // 직원은 아직 옛 포트로 말하는데 앱만 다시 켬
    let store = Store::open(b.dir.path().join("floor")).unwrap();
    let port = store.load().unwrap().hook_port;
    let mut b = b.restart(port).await;
    assert!(!b.c.hooks.moved);
    b.c.on_core(snapshot()).await;
    assert!(b.desk().needs_restart);
}

#[tokio::test]
async fn unsent_numbers_keep_growing_after_reopening() {
    let mut b = Bench::new().await;
    b.c.order(hire("ssuk")).await.unwrap();
    b.say("하나").await;
    let first = b.desk().unsent[0].number;
    let mut b = b.restart(None).await;
    b.say("둘").await;
    assert!(b.desk().unsent[0].number > first);
}

// ------------------------------------------------ 회의

/// 쑥은 출근했고 팥은 퇴근한 회사에서 둘을 부름.
async fn meeting() -> Bench {
    let mut b = Bench::with_ssuk().await;
    b.c.order(hire("pat")).await.unwrap();
    let topic = "결제를 고칠까?".into();
    let people = vec![id("ssuk"), id("pat")];
    let limit = 5;
    let o = Order::Meet {
        topic,
        people,
        limit,
    };
    b.c.order(o).await.unwrap();
    let pat = Terminal {
        address: "t2".into(),
        ..terminal("dot-pat", Some("idle"))
    };
    b.c.on_core(CoreEvent::Started(pat)).await;
    b.settle().await;
    b
}

impl Bench {
    fn meeting(&self) -> Arc<Meeting> {
        self.c.view().meetings.last().unwrap().clone()
    }

    fn last_sent(&self) -> String {
        self.core.sent.lock().unwrap().last().unwrap().clone()
    }

    async fn hook_of(&mut self, who: &str, event: &str, more: Value) {
        let employee = id(who);
        let desks = self.c.view().desks;
        let desk = desks.iter().find(|d| d.employee.id == employee).unwrap();
        let mut v = json!({"session_id": desk.employee.session, "hook_event_name": event});
        v.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let call = parse_hook(v.to_string().as_bytes()).unwrap();
        self.c.on_hook(Incoming::Hook { employee, call }).await;
        self.settle().await;
    }

    /// 받은 차례에 답함.
    async fn speak(&mut self, who: &str, text: &str) {
        let prompt = self.last_sent();
        self.hook_of(who, "UserPromptSubmit", json!({"prompt": prompt}))
            .await;
        self.hook_of(who, "Stop", json!({"last_assistant_message": text}))
            .await;
    }
}

#[tokio::test]
async fn meeting_runs_to_a_report() {
    let mut b = meeting().await;
    // 퇴근한 사람도 불러옴
    assert_eq!(b.core.runs.lock().unwrap().len(), 2);
    assert!(b.last_sent().contains("결제를 고칠까?"));
    b.speak("ssuk", "고치죠\n[동의]").await;
    assert!(b.last_sent().contains("쑥: 고치죠"));
    b.speak("pat", "좋아요\n[동의]").await;
    b.speak("ssuk", "네\n[동의]").await;
    b.speak("pat", "그래요\n[동의]").await;
    assert!(b.last_sent().contains("검토 보고서"));
    b.status("done").await;
    // 회의에서 말을 마친 것은 나에게 할 보고가 아님
    assert_eq!(b.desk().presence, Presence::Idle);
    assert_eq!(b.c.view().waiting, 0);
    b.speak("ssuk", "# 고친다\n## 검토 결과\n- 싸다").await;
    assert_eq!(b.meeting().report.as_ref().unwrap().title, "고친다");
    assert_eq!((b.c.view().waiting, b.c.counts().waiting), (1, 1));
    // 긴 회의 글이 내 말로 채팅에 남지 않음
    let me = |i: &&Item| matches!(i, Item::Me { .. });
    assert_eq!(b.desk().chat.items.iter().filter(me).count(), 0);
    assert!(b.desk().pending.is_empty());
    let mut b = b.restart(None).await;
    assert!(b.meeting().report.is_some());
    b.c.order(Order::ReadReport(1)).await.unwrap();
    assert_eq!(b.c.counts().waiting, 0);
}

#[tokio::test]
async fn one_meeting_at_a_time() {
    let mut b = meeting().await;
    let o = Order::Meet {
        topic: "또".into(),
        people: vec![id("ssuk"), id("pat")],
        limit: 5,
    };
    assert_eq!(b.c.order(o.clone()).await, Err(Refused::MeetingOpen));
    b.c.order(Order::Chair(Chair::End)).await.unwrap();
    b.c.order(o).await.unwrap();
    assert_eq!(b.meeting().number, 2);
}

#[tokio::test]
async fn meeting_stops_when_the_speaker_leaves_and_can_go_on() {
    let mut b = meeting().await;
    b.speak("ssuk", "고치죠").await;
    b.c.on_core(CoreEvent::Finished {
        address: "t2".into(),
    })
    .await;
    b.settle().await;
    let why = Some(Pause::Trouble("쑥 직원이 퇴근했어요".into()));
    assert_eq!(b.meeting().pause, why);
    assert_eq!(b.c.view().waiting, 1);
    // 가지 못한 차례를 내가 쓰던 말로 되돌리지 않음
    assert!(b.c.view().desks.iter().all(|d| d.unsent.is_empty()));
    let before = b.core.runs.lock().unwrap().len();
    b.c.order(Order::Chair(Chair::Resume)).await.unwrap();
    b.settle().await;
    assert_eq!(b.core.runs.lock().unwrap().len(), before + 1);
    assert_eq!(b.meeting().pause, None);
}

#[tokio::test]
async fn meeting_notices_failed_send_and_silence() {
    let mut b = meeting().await;
    let prompt = b.last_sent();
    b.hook_of("ssuk", "UserPromptSubmit", json!({"prompt": prompt}))
        .await;
    b.at(3000).await;
    assert_eq!(b.meeting().pause, None);
    b.at(9000).await;
    let why = Some(Pause::Trouble("쑥 직원이 말하다 멈췄어요".into()));
    assert_eq!(b.meeting().pause, why);
    *b.core.send_fails.lock().unwrap() = true;
    b.c.order(Order::Chair(Chair::Resume)).await.unwrap();
    b.settle().await;
    let Some(Pause::Trouble(why)) = b.meeting().pause.clone() else {
        panic!()
    };
    assert!(why.contains("차례가 가지 않았어요"));
}

#[tokio::test]
async fn unfinished_meeting_waits_after_restart() {
    let b = meeting().await;
    let b = b.restart(None).await;
    let why = Some(Pause::Trouble("앱을 껐다 켰어요".into()));
    assert_eq!(b.meeting().pause, why);
}

#[tokio::test]
async fn meeting_turn_is_not_a_report_to_me_after_restart() {
    let mut b = meeting().await;
    b.speak("ssuk", "고치죠\n[동의]").await;
    let mut b = b.restart(None).await;
    let snapshot = CoreEvent::Snapshot(vec![terminal("dot-ssuk", Some("done"))]);
    b.c.on_core(snapshot).await;
    b.settle().await;
    assert_eq!(b.desk().presence, Presence::Idle);
    // 회의 뒤에 맡긴 일은 보고하러 옴
    b.hook_of("ssuk", "UserPromptSubmit", json!({"prompt": "고쳐 줘"}))
        .await;
    let mut b = b.restart(None).await;
    let snapshot = CoreEvent::Snapshot(vec![terminal("dot-ssuk", Some("done"))]);
    b.c.on_core(snapshot).await;
    assert_eq!(b.desk().presence, Presence::Done);
}

#[tokio::test]
async fn first_hired_attendee_writes_whatever_the_picking_order() {
    let mut b = Bench::with_ssuk().await;
    b.c.order(hire("pat")).await.unwrap();
    let o = Order::Meet {
        topic: "가".into(),
        people: vec![id("pat"), id("ssuk")],
        limit: 5,
    };
    b.c.order(o).await.unwrap();
    assert_eq!(b.meeting().people[0].id, id("ssuk"));
}

// ---------------------------------------------------------------- 도구

#[tokio::test]
async fn codex_employee_starts_codex_and_talks_in_the_chat() {
    let mut b = Bench::starting(ToolId::Codex).await;
    let run = b.core.runs.lock().unwrap()[0].clone();
    assert_eq!(run.argv[0], "codex");
    assert!(run.env[crate::codex::DESK].ends_with("desk.json"));
    b.status("idle").await;
    b.say("이름이 뭐야").await;
    b.hook("UserPromptSubmit", json!({"prompt": "이름이 뭐야"}))
        .await;
    b.hook("Stop", json!({"last_assistant_message": "쑥이에요"}))
        .await;
    b.status("done").await;
    let d = b.desk();
    assert_eq!((d.presence, d.pending.len()), (Presence::Done, 0));
    let said = |t: &str| Item::Said {
        text: t.into(),
        done: true,
    };
    assert_eq!(d.chat.items.last(), Some(&said("쑥이에요")));
    assert!(!format!("{:?}", d.chat.items).contains("채팅으로 받지 못했어요"));
}

#[tokio::test]
async fn long_words_left_in_codex_get_one_enter() {
    let mut b = Bench::starting(ToolId::Codex).await;
    b.status("idle").await;
    *b.core.send_fails.lock().unwrap() = true;
    b.say("긴 글").await;
    assert_eq!(*b.core.entered.lock().unwrap(), ["dot-ssuk"]);
    assert_eq!(b.unsent(), [""; 0]);
    // 쉬고 있지 않으면 무엇을 묻는 화면일 수 있어 누르지 않음
    *b.core.send_blocks.lock().unwrap() = true;
    b.say("또").await;
    assert_eq!(b.core.entered.lock().unwrap().len(), 1);
    assert_eq!(b.unsent(), ["또"]);
}

#[tokio::test]
async fn claude_never_gets_an_extra_enter() {
    let mut b = Bench::with_ssuk().await;
    *b.core.send_fails.lock().unwrap() = true;
    b.say("긴 글").await;
    assert!(b.core.entered.lock().unwrap().is_empty());
}

#[tokio::test]
async fn title_talk_of_codex_is_not_shown() {
    let mut b = Bench::starting(ToolId::Codex).await;
    b.status("idle").await;
    let session = b.desk().employee.session;
    let other = Uuid::new_v4();
    let title = "Generate a concise, single-line task title of at most 36 characters";
    b.hook(
        "UserPromptSubmit",
        json!({"session_id": other, "prompt": title}),
    )
    .await;
    b.hook(
        "Stop",
        json!({"session_id": other, "last_assistant_message": "{}"}),
    )
    .await;
    let d = b.desk();
    assert_eq!((d.employee.session, d.chat.items.len()), (session, 0));
}

#[tokio::test]
async fn codex_without_trusted_hooks_says_why_the_answer_is_missing() {
    let mut b = Bench::starting(ToolId::Codex).await;
    b.status("idle").await;
    b.say("안녕").await;
    b.status("working").await;
    b.status("done").await;
    let d = b.desk();
    assert!(d.pending.is_empty());
    assert_eq!(d.screen, NO_BUTTONS);
    assert!(
        matches!(d.chat.items.last(), Some(Item::Notice { text }) if text.contains("훅")),
        "{:?}",
        d.chat.items
    );
}

#[tokio::test]
async fn own_tool_without_status_is_shown_on_its_screen() {
    let mut b = Bench::starting(ToolId::Own("mine".into())).await;
    let run = b.core.runs.lock().unwrap()[0].clone();
    assert_eq!(run.argv, ["mine", "--go"]);
    b.say("안녕").await;
    assert!(b.core.sent.lock().unwrap().is_empty());
    b.at(10_000).await;
    b.settle().await;
    let d = b.desk();
    assert_eq!(d.presence, Presence::Unknown);
    assert!(matches!(d.screen, ScreenWish::Open { .. }));
    // 화면이 보이는 채로 보냄. 답은 화면에서 봄
    assert_eq!(*b.core.sent.lock().unwrap(), ["안녕"]);
    assert!(d.pending.is_empty());
    let mine = Item::Me {
        text: "안녕".into(),
    };
    assert_eq!(d.chat.items.last(), Some(&mine));
}

#[tokio::test]
async fn own_tool_cannot_join_a_meeting() {
    let mut b = Bench::starting(ToolId::Own("mine".into())).await;
    b.c.order(hire("mint")).await.unwrap();
    b.c.order(Order::Meet {
        topic: "안건".into(),
        people: vec![id("ssuk"), id("mint")],
        limit: 2,
    })
    .await
    .unwrap();
    assert!(b.c.view().meetings.is_empty());
}

#[tokio::test]
async fn missing_model_keeps_the_employee_home() {
    let mut b = Bench::new().await;
    b.c.on_core(CoreEvent::Snapshot(vec![])).await;
    b.c.order(hire_with("ssuk", ToolId::Claude, Some("gone")))
        .await
        .unwrap();
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    b.settle().await;
    assert!(b.core.runs.lock().unwrap().is_empty());
    assert!(b.desk().failed.unwrap().contains("모델"));
}

#[tokio::test]
async fn waiting_since_is_when_the_oldest_request_came() {
    let mut b = Bench::with_ssuk().await;
    let after = |b: &Bench| b.desk().since.map(|s| (s - b.start).as_millis());
    assert_eq!((b.desk().waits(), after(&b)), (None, None));
    b.at(1000).await;
    let (first, _one) = b.ask("Bash").await;
    b.at(3000).await;
    let (_, _two) = b.ask("Bash").await;
    b.at(4000).await;
    assert_eq!(b.desk().waits(), Some(Wait::Approval));
    assert_eq!(after(&b), Some(1000));
    // 앞의 것에 답하면 다음 요청이 온 때가 됨
    b.answer(first, Answer::Allow).await;
    assert_eq!(after(&b), Some(3000));
}

#[tokio::test]
async fn waiting_since_restarts_with_a_new_reason() {
    let mut b = Bench::with_ssuk().await;
    let after = |b: &Bench| b.desk().since.map(|s| (s - b.start).as_millis());
    b.at(1000).await;
    b.status("done").await;
    b.at(1500).await;
    b.at(9000).await;
    assert_eq!(
        (b.desk().waits(), after(&b)),
        (Some(Wait::Done), Some(1500))
    );
    b.status("working").await;
    assert_eq!((b.desk().waits(), after(&b)), (None, None));
    b.at(9500).await;
    b.status("error").await;
    b.at(9900).await;
    assert_eq!(after(&b), Some(9900));
}

#[tokio::test]
async fn question_on_the_tool_screen_is_counted_as_waiting() {
    let mut b = Bench::starting(ToolId::Claude).await;
    b.at(10_100).await;
    assert_eq!(b.desk().waits(), Some(Wait::Question));
    assert_eq!((b.c.view().waiting, b.c.counts().waiting), (1, 1));
}

#[tokio::test]
async fn taken_report_does_not_wait_until_the_next_one() {
    let mut b = Bench::with_ssuk().await;
    b.status("done").await;
    b.take(None).await;
    assert_eq!((b.desk().presence, b.c.view().waiting), (Presence::Idle, 0));
    // 같은 상태가 다시 와도 되살아나지 않음
    b.status("done").await;
    assert_eq!(b.desk().waits(), None);
    b.status("working").await;
    b.status("done").await;
    assert_eq!(b.desk().waits(), Some(Wait::Done));
}

#[tokio::test]
async fn only_a_report_can_be_taken() {
    let mut b = Bench::with_ssuk().await;
    b.status("working").await;
    b.take(None).await;
    b.status("done").await;
    assert_eq!(b.desk().waits(), Some(Wait::Done));
}

const REPORT: &str =
    "# 고쳤어요\n## 한 일\n- 하나\n## 확인한 것\n- 확인함: 둘\n## 다음 할 일\n없음";

impl Bench {
    /// 지금 보고를 받음.
    async fn take(&mut self, reply: Option<Reply>) {
        let turn = self.desk().chat.turns();
        self.take_turn(turn, reply).await;
    }

    async fn take_turn(&mut self, turn: u64, reply: Option<Reply>) {
        let from = id("ssuk");
        let order = Order::TakeReport { from, turn, reply };
        self.c.order(order).await.unwrap();
        self.settle().await;
    }

    /// 일을 맡아 마침. 끝난 뒤의 상태는 도구마다 다름.
    async fn work(&mut self, last: &str, after: &str) {
        self.hook("UserPromptSubmit", json!({"prompt": "고쳐 줘"}))
            .await;
        self.status("working").await;
        self.hook("Stop", json!({"last_assistant_message": last}))
            .await;
        self.status(after).await;
        self.settle().await;
    }

    async fn back(self, state: &str) -> Self {
        let mut b = self.restart(None).await;
        let list = vec![terminal("dot-ssuk", Some(state))];
        b.c.on_core(CoreEvent::Snapshot(list)).await;
        b.settle().await;
        b
    }

    fn sent(&self) -> Vec<String> {
        self.core.sent.lock().unwrap().clone()
    }
}

#[tokio::test]
async fn report_waits_whatever_the_tool_says_after_it() {
    for state in ["done", "idle"] {
        let mut b = Bench::with_ssuk().await;
        b.work(REPORT, state).await;
        let d = b.desk();
        assert_eq!(
            (d.waits(), d.presence.clone()),
            (Some(Wait::Done), Presence::Done)
        );
        assert_eq!(d.report().unwrap().0.title, "고쳤어요");
        assert_eq!((b.c.view().waiting, b.c.counts().waiting), (1, 1));
        b.take(None).await;
        assert_eq!((b.desk().waits(), b.c.view().waiting), (None, 0), "{state}");
        // 아무 말도 적지 않았으면 직원에게 가는 것이 없음
        assert_eq!(b.sent(), [""; 0]);
    }
}

#[tokio::test]
async fn taken_report_stays_taken_after_a_restart() {
    for (last, state) in [(REPORT, "done"), (REPORT, "idle"), ("네", "done")] {
        let mut b = Bench::with_ssuk().await;
        b.work(last, state).await;
        let b = b.back(state).await;
        assert_eq!(b.desk().waits(), Some(Wait::Done), "{last}: 아직 받지 않음");
        let mut b = b;
        b.take(None).await;
        let b = b.back(state).await;
        assert_eq!(b.desk().waits(), None, "{last}");
        let mut b = b.back(state).await;
        assert_eq!(b.desk().waits(), None, "{last}");
        b.work(REPORT, state).await;
        assert_eq!(b.desk().waits(), Some(Wait::Done), "{last}: 새 보고");
    }
}

#[tokio::test]
async fn work_finished_while_the_app_was_off_is_not_called_taken() {
    let mut b = Bench::with_ssuk().await;
    b.work(REPORT, "done").await;
    b.take(None).await;
    b.hook("UserPromptSubmit", json!({"prompt": "문서도"}))
        .await;
    let b = b.back("done").await;
    assert_eq!(b.desk().waits(), Some(Wait::Done));
    assert!(b.desk().report().is_none());
}

#[tokio::test]
async fn reply_is_told_to_the_employee_once() {
    let mut b = Bench::with_ssuk().await;
    b.work(REPORT, "done").await;
    b.take(Some(Reply::Redo("시험이 빠졌어요".into()))).await;
    assert_eq!(b.desk().waits(), None);
    // 화면이 바뀌기 전에 한 번 더 눌림
    b.take(Some(Reply::Next("문서도".into()))).await;
    b.take(None).await;
    assert_eq!(b.sent(), ["[다시 해 오기] 시험이 빠졌어요"]);
    assert_eq!(b.desk().pending, b.sent());
    assert_eq!(b.unsent(), ["문서도"]);
}

#[tokio::test]
async fn reply_to_an_old_report_comes_back() {
    let mut b = Bench::with_ssuk().await;
    b.work(REPORT, "done").await;
    let old = b.desk().chat.turns();
    b.work(REPORT, "done").await;
    b.take_turn(old, Some(Reply::Next("문서도".into()))).await;
    // 보지 못한 보고를 받은 것으로 치지 않음
    assert_eq!(b.desk().waits(), Some(Wait::Done));
    assert_eq!((b.sent(), b.unsent()), (vec![], vec!["문서도".to_string()]));
}

#[tokio::test]
async fn reply_waits_while_an_approval_is_open() {
    let mut b = Bench::with_ssuk().await;
    b.work(REPORT, "done").await;
    let turn = b.desk().chat.turns();
    let (_, _answer) = b.ask("Bash").await;
    b.take_turn(turn, Some(Reply::Next("문서도".into()))).await;
    assert_eq!(b.sent(), [""; 0]);
    assert_eq!(b.unsent(), ["문서도"]);
}

#[tokio::test]
async fn role_file_tells_how_to_report() {
    let b = Bench::with_ssuk().await;
    let argv = b.argv();
    let at = argv
        .iter()
        .position(|a| a == "--append-system-prompt-file")
        .unwrap();
    let role = std::fs::read_to_string(&argv[at + 1]).unwrap();
    assert_eq!(role.matches("## 확인한 것").count(), 1);
    let b = Bench::starting(ToolId::Codex).await;
    let told = b.argv().iter().any(|a| {
        a.starts_with("developer_instructions=") && a.matches("## 확인한 것").count() == 1
    });
    assert!(told);
}

#[tokio::test]
async fn request_with_buttons_comes_before_the_tool_screen() {
    let mut b = Bench::starting(ToolId::Claude).await;
    b.at(10_100).await;
    let (ask, _answer) = b.ask("Bash").await;
    assert_eq!(b.desk().waits(), Some(Wait::Approval));
    b.answer(ask, Answer::Allow).await;
    assert_eq!(b.desk().waits(), Some(Wait::Question));
}

// ------------------------------------------------ 인사

impl Bench {
    async fn edit(&mut self, profile: Profile) -> Result<(), Refused> {
        let id = id("ssuk");
        self.c.order(Order::Edit { id, profile }).await
    }

    async fn fire(&mut self) -> Result<(), Refused> {
        let done = self.c.order(Order::Fire(id("ssuk"))).await;
        self.settle().await;
        done
    }

    /// 쑥의 터미널이 끝남.
    async fn end(&mut self) {
        let address = "t1".into();
        self.c.on_core(CoreEvent::Finished { address }).await;
        self.settle().await;
    }

    fn role_file(&self) -> std::path::PathBuf {
        self.dir.path().join("floor/hooks/ssuk/role.md")
    }
}

#[tokio::test]
async fn edited_employee_is_saved_and_told_at_the_next_start() {
    let mut b = Bench::with_ssuk().await;
    let new = Profile {
        name: "쑥이".into(),
        look: 7,
        role: "조사원".into(),
        dept: "조사팀".into(),
        ask_always: true,
        ..Profile::default()
    };
    b.edit(new.clone()).await.unwrap();
    assert_eq!(b.desk().employee.profile(), new);
    assert_eq!(b.saved().profile(), new);
    // 일하고 있는 터미널에는 손대지 않음
    assert_eq!(b.core.runs.lock().unwrap().len(), 1);
    assert!(b.core.killed.lock().unwrap().is_empty());
    b.end().await;
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    b.settle().await;
    assert!(b.argv().iter().any(|a| a == "--permission-mode"));
    let role = std::fs::read_to_string(b.role_file()).unwrap();
    for part in ["쑥이", "조사원", "조사팀"] {
        assert!(role.contains(part), "{part}: {role}");
    }
}

/// 같은 도구 안에서 모델과 사고 수준만 바꾸면 하던 대화를 이어 감.
#[tokio::test]
async fn new_model_and_effort_wait_for_the_next_start_and_keep_the_talk() {
    let mut b = Bench::with_ssuk().await;
    b.hook("UserPromptSubmit", json!({"prompt": "안녕"})).await;
    let old = b.desk().employee.session;
    let new = Profile {
        engine: Some("opus".into()),
        effort: Some("high".into()),
        ..profile(ToolId::Claude, None)
    };
    b.edit(new.clone()).await.unwrap();
    // 지금 도는 것은 그대로임
    let e = b.desk().employee;
    assert_eq!((e.engine.clone(), e.effort.clone()), (None, None));
    assert_eq!(e.profile(), new);
    assert_eq!(b.core.runs.lock().unwrap().len(), 1);
    b.end().await;
    let e = b.saved();
    assert_eq!((e.next.clone(), e.profile()), (None, new));
    assert!(e.has_talked && e.session == old);
    let told = |i: &Item| matches!(i, Item::Notice { text } if text == MOVED_NOTICE);
    assert!(!b.desk().chat.items.iter().any(told));
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    b.settle().await;
    let argv = b.argv();
    let has = |pair: [&str; 2]| argv.windows(2).any(|w| w == pair);
    assert!(has(["--model", "opus"]) && has(["--effort", "high"]));
    assert!(has(["--resume", &old.to_string()]));
}

#[tokio::test]
async fn new_tool_waits_for_the_next_start_and_a_new_talk() {
    let mut b = Bench::with_ssuk().await;
    b.hook("UserPromptSubmit", json!({"prompt": "안녕"})).await;
    let old = b.desk().employee.session;
    b.edit(profile(ToolId::Codex, None)).await.unwrap();
    // 지금 도는 것은 아직 Claude Code임
    let e = b.desk().employee;
    assert_eq!(
        (e.tool.clone(), e.profile().tool),
        (ToolId::Claude, ToolId::Codex)
    );
    assert_eq!(e.session, old);
    // 앱을 껐다 켜도 같음
    let mut b = b.restart(None).await;
    let here = vec![terminal("dot-ssuk", Some("idle"))];
    b.c.on_core(CoreEvent::Snapshot(here)).await;
    b.settle().await;
    assert_eq!(b.desk().employee.tool, ToolId::Claude);
    b.end().await;
    let e = b.saved();
    assert_eq!((e.tool.clone(), e.next.clone()), (ToolId::Codex, None));
    // 다른 도구의 대화 번호로 이어 가려 하면 출근하지 못함
    assert!(!e.has_talked && e.session != old);
    assert!(matches!(
        b.desk().chat.items.last(),
        Some(Item::Notice { text }) if text == MOVED_NOTICE
    ));
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    b.settle().await;
    assert_eq!(b.argv()[0], "codex");
    assert!(!b.argv().iter().any(|a| a == "resume"));
}

#[tokio::test]
async fn changing_back_before_leaving_keeps_the_talk() {
    let mut b = Bench::with_ssuk().await;
    b.hook("UserPromptSubmit", json!({"prompt": "안녕"})).await;
    let old = b.desk().employee.session;
    b.edit(profile(ToolId::Codex, None)).await.unwrap();
    b.edit(profile(ToolId::Claude, None)).await.unwrap();
    b.end().await;
    let e = b.saved();
    assert_eq!((e.session, e.has_talked), (old, true));
}

#[tokio::test]
async fn tool_stays_until_the_meeting_is_over() {
    let mut b = meeting().await;
    let own = ToolId::Own("mine".into());
    let done = b.edit(profile(own, None)).await;
    assert_eq!(done, Err(Refused::InMeeting));
    assert_eq!(b.desk().employee.profile().tool, ToolId::Claude);
    // 도구가 그대로면 다른 것은 고칠 수 있음
    let mut p = profile(ToolId::Claude, None);
    p.dept = "개발팀".into();
    b.edit(p).await.unwrap();
}

#[tokio::test]
async fn absent_employee_is_let_go_and_the_chat_stays() {
    let mut b = Bench::with_ssuk().await;
    b.hook("UserPromptSubmit", json!({"prompt": "안녕"})).await;
    b.end().await;
    assert!(b.role_file().exists());
    b.fire().await.unwrap();
    assert!(b.c.view().desks.is_empty());
    assert!(!b.role_file().exists());
    assert!(b.c.tokens.read().unwrap().is_empty());
    let chat = b.dir.path().join("floor/chats/ssuk.jsonl");
    assert!(std::fs::read_to_string(&chat).unwrap().contains("안녕"));
    // 새 직원이 옛 직원의 대화를 이어받지 않게 아이디를 다시 쓰지 않음
    let mut b = b.restart(None).await;
    assert!(b.c.view().desks.is_empty());
    assert_eq!(b.c.view().former, [id("ssuk")]);
    assert_eq!(b.c.order(hire("ssuk")).await, Err(Refused::IdTaken));
}

#[tokio::test]
async fn resting_employee_leaves_before_being_let_go() {
    let mut b = Bench::with_ssuk().await;
    b.fire().await.unwrap();
    assert_eq!(*b.core.killed.lock().unwrap(), ["dot-ssuk"]);
    // 터미널이 끝나기 전에 명부에서 빼면 주인 없는 터미널이 남음
    assert_eq!(b.c.view().desks.len(), 1);
    b.end().await;
    assert!(b.c.view().desks.is_empty());
}

#[tokio::test]
async fn busy_employee_cannot_be_let_go() {
    let mut b = Bench::with_ssuk().await;
    b.status("working").await;
    assert_eq!(b.fire().await, Err(Refused::StaffBusy));
    b.status("blocked").await;
    assert_eq!(b.fire().await, Err(Refused::StaffBusy));
    assert!(b.core.killed.lock().unwrap().is_empty());
    assert_eq!(b.c.view().desks.len(), 1);
    // 끊긴 동안에는 일하는지 알 수 없음
    b.status("idle").await;
    b.c.on_core(CoreEvent::Lost).await;
    assert_eq!(b.fire().await, Err(Refused::StaffBusy));
}

#[tokio::test]
async fn nobody_is_let_go_before_the_first_list_of_terminals() {
    let b = Bench::with_ssuk().await;
    let mut b = b.restart(None).await;
    // 퇴근한 것처럼 보이지만 아직 터미널이 있는지 모름
    assert_eq!(b.fire().await, Err(Refused::CoreMissing));
    assert_eq!(b.c.view().desks.len(), 1);
}

#[tokio::test]
async fn attendee_cannot_be_let_go_until_the_meeting_ends() {
    let mut b = meeting().await;
    assert_eq!(b.fire().await, Err(Refused::StaffBusy));
    b.c.order(Order::Chair(Chair::Pause)).await.unwrap();
    assert_eq!(b.fire().await, Err(Refused::StaffBusy));
    b.c.order(Order::Chair(Chair::End)).await.unwrap();
    b.fire().await.unwrap();
    b.end().await;
    assert_eq!(b.c.view().desks.len(), 1);
    let again = Order::MeetAgain {
        number: 1,
        text: "다시".into(),
    };
    assert_eq!(b.c.order(again).await, Err(Refused::SomeoneLeft));
}

#[tokio::test]
async fn failed_leaving_keeps_the_employee() {
    let mut b = Bench::with_ssuk().await;
    b.fire().await.unwrap();
    let (who, why) = (id("ssuk"), "안 끝남".into());
    b.c.signal(Signal::NotKilled { who, why });
    // 나중에 스스로 퇴근해도 해고되지 않음
    b.end().await;
    assert_eq!(b.c.view().desks.len(), 1);
}

#[tokio::test]
async fn job_is_kept_per_company_and_told_to_its_employees() {
    let mut b = Bench::with_ssuk().await;
    let job = Job {
        name: "개발자".into(),
        text: "시험부터 쓴다.".into(),
    };
    b.c.order(Order::SaveJob(job.clone())).await.unwrap();
    let before = b.c.view().jobs.len();
    let new = Job {
        name: "디자이너".into(),
        text: String::new(),
    };
    b.c.order(Order::SaveJob(new)).await.unwrap();
    assert_eq!(b.c.view().jobs.len(), before + 1);
    b.end().await;
    let mut b = b.restart(None).await;
    assert!(b.c.view().jobs.contains(&job));
    b.c.on_core(CoreEvent::Snapshot(vec![])).await;
    b.c.order(Order::ClockIn(id("ssuk"))).await.unwrap();
    let role = std::fs::read_to_string(b.role_file()).unwrap();
    assert!(role.contains("시험부터 쓴다."), "{role}");
}

#[tokio::test]
async fn job_in_use_cannot_be_dropped() {
    let mut b = Bench::with_ssuk().await;
    let drop = |name: &str| Order::DropJob(name.into());
    assert_eq!(b.c.order(drop("개발자")).await, Err(Refused::JobInUse));
    b.c.order(drop("조사원")).await.unwrap();
    let has = |b: &Bench, name| b.c.view().jobs.iter().any(|j| j.name == name);
    assert!(has(&b, "개발자") && !has(&b, "조사원"));
    // 지운 직무는 앱을 다시 켜도 돌아오지 않음
    let b = b.restart(None).await;
    assert!(!has(&b, "조사원"));
}

#[tokio::test]
async fn unknown_role_becomes_an_empty_job() {
    let mut b = Bench::with_ssuk().await;
    let mut p = profile(ToolId::Claude, None);
    p.role = "결제 담당".into();
    b.edit(p).await.unwrap();
    let jobs = b.c.view().jobs;
    let job = jobs.iter().find(|j| j.name == "결제 담당").unwrap();
    assert_eq!(job.text, "");
}

/// 지원서의 첫 업무는 출근하기 전에 보내짐. 어느 쪽이든 글이 사라지지 않음.
#[tokio::test]
async fn first_task_waits_for_the_start_or_comes_back() {
    for refused in [false, true] {
        let mut b = Bench::new().await;
        if !refused {
            b.c.on_core(CoreEvent::Snapshot(vec![])).await;
        }
        b.c.order(hire("ssuk")).await.unwrap();
        let start = b.c.order(Order::ClockIn(id("ssuk"))).await;
        assert_eq!(start.is_err(), refused);
        b.say("첫 업무").await;
        assert!(b.core.sent.lock().unwrap().is_empty());
        if refused {
            assert_eq!(b.unsent(), ["첫 업무"]);
            continue;
        }
        assert_eq!(b.desk().pending, ["첫 업무"]);
        b.c.on_core(CoreEvent::Started(terminal("dot-ssuk", None)))
            .await;
        b.status("idle").await;
        b.settle().await;
        assert_eq!(*b.core.sent.lock().unwrap(), ["첫 업무"]);
    }
}
