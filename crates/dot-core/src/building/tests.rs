use super::*;
use crate::account::{Limits, Talk, tests::hello};
use crate::tools::{Fit, Setup, ToolId, ToolOrder};
use crate::{
    company::{
        Presence,
        tests::{FakeCore, hire, hire_with, id, profile, terminal},
    },
    herdr::Status,
};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Mutex};
use tokio::sync::mpsc::UnboundedSender;

type Started = (Arc<FakeCore>, UnboundedSender<CoreEvent>);

#[derive(Default)]
struct FakeSessions {
    cores: Mutex<HashMap<String, Started>>,
    stopped: Mutex<Vec<String>>,
    /// 켜고 끄는 일이 끝나지 않음.
    stuck: Mutex<bool>,
}

impl FakeSessions {
    async fn wait(&self) {
        let stuck = *self.stuck.lock().unwrap();
        if stuck {
            std::future::pending::<()>().await;
        }
    }
}

#[async_trait::async_trait]
impl Sessions for Arc<FakeSessions> {
    async fn start(
        &self,
        session: &str,
    ) -> Result<(Arc<dyn Core>, UnboundedReceiver<CoreEvent>), HerdrError> {
        self.wait().await;
        let core = Arc::new(FakeCore::default());
        let (tx, rx) = unbounded_channel();
        tx.send(CoreEvent::Snapshot(vec![])).unwrap();
        let mut cores = self.cores.lock().unwrap();
        cores.insert(session.into(), (core.clone(), tx));
        Ok((core, rx))
    }
    async fn stop(&self, session: &str) -> Result<(), HerdrError> {
        self.wait().await;
        self.stopped.lock().unwrap().push(session.into());
        Ok(())
    }
}

/// 도구 둘과 모델 서버가 있는 컴퓨터. 도구와 말을 나눌 때마다 셈.
const TOKEN: &str = "CLAUDE_CODE_OAUTH_TOKEN";

#[derive(Default, Clone)]
struct FakePc {
    talks: Arc<Mutex<Vec<String>>>,
    /// 폴더를 정해 말을 나눈 곳.
    places: Arc<Mutex<Vec<PathBuf>>>,
    /// 도구가 답하지 않음.
    silent: Arc<Mutex<bool>>,
    /// 환경 변수의 토큰으로 일함. 토큰을 빼면 쓰는, 이 컴퓨터의 로그인이 있는지.
    token: Arc<Mutex<Option<bool>>>,
    /// 도구가 답을 끝내지 않음.
    slow: Arc<Mutex<bool>>,
}

#[async_trait::async_trait]
impl Probe for FakePc {
    fn find(&self, program: &str) -> Option<PathBuf> {
        Some(program.into())
    }
    async fn run(&self, _: &Path, args: &[&str]) -> Option<String> {
        let said = match args[0] {
            "auth" => r#"{"loggedIn": true}"#,
            "login" => "Not logged in",
            _ => "1.2.3",
        };
        Some(said.into())
    }
    async fn ask(&self, _: &str, _: Option<Value>) -> Result<(u16, String), String> {
        Ok((200, "{}".into()))
    }
    async fn talk(
        &self,
        program: &Path,
        args: &[&str],
        without: &[&str],
        at: Option<&Path>,
        talk: &mut dyn Talk,
    ) {
        let line = format!("{} {}", program.display(), args.join(" "));
        self.talks.lock().unwrap().push(line);
        if let Some(at) = at {
            self.places.lock().unwrap().push(at.into());
        }
        let slow = *self.slow.lock().unwrap();
        if slow {
            std::future::pending::<()>().await;
        }
        if program == Path::new("codex") || *self.silent.lock().unwrap() {
            return;
        }
        talk.open();
        let token = *self.token.lock().unwrap();
        let mut account = json!({"apiProvider": "firstParty"});
        match token {
            Some(_) if without.is_empty() => account["tokenSource"] = TOKEN.into(),
            Some(false) => account["tokenSource"] = "none".into(),
            _ => {}
        }
        talk.hear(&hello(account).to_string());
        if talk.is_done() {
            return;
        }
        if token.is_some() && without != [TOKEN] {
            talk.hear(&json!({"type": "result"}).to_string());
            return;
        }
        let limits = json!({"limits": [{"kind": "session", "percent": 39}]});
        talk.hear(&json!({"usage_report": {"rate_limits": limits}}).to_string());
    }
}

struct Bench {
    dir: tempfile::TempDir,
    sessions: Arc<FakeSessions>,
    pc: FakePc,
    b: Building,
}

impl Bench {
    async fn new() -> Self {
        Self::on(tempfile::tempdir().unwrap()).await
    }

    async fn on(dir: tempfile::TempDir) -> Self {
        let sessions = Arc::new(FakeSessions::default());
        let pc = FakePc::default();
        let root = dir.path().join("data");
        let b = Building::open(root, sessions.clone(), pc.clone(), |_| None)
            .await
            .unwrap();
        let mut b = Self {
            dir,
            sessions,
            pc,
            b,
        };
        b.run().await;
        b
    }

    async fn restart(self) -> Self {
        let Self { dir, b, .. } = self;
        drop(b);
        Self::on(dir).await
    }

    fn folder(&self, name: &str) -> PathBuf {
        let p = self.dir.path().join(name);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    async fn try_move_in(&mut self, name: &str, folder: PathBuf) -> Result<(), Refused> {
        let name = name.into();
        self.b.order(BuildingOrder::MoveIn { name, folder }).await
    }

    async fn move_in(&mut self, name: &str) -> FloorId {
        let folder = self.folder(name);
        self.try_move_in(name, folder).await.unwrap();
        self.run().await;
        self.b.view().here.unwrap().0
    }

    async fn on_floor(&mut self, f: &FloorId, o: Order) -> Result<(), Refused> {
        let r = self.b.order(BuildingOrder::On(f.clone(), o)).await;
        self.run().await;
        r
    }

    /// 쌓인 이벤트를 모두 처리함.
    async fn run(&mut self) {
        for _ in 0..10 {
            self.b.step().await;
        }
    }

    async fn event(&mut self, f: &FloorId, e: CoreEvent) {
        self.sessions.cores.lock().unwrap()[&f.session()]
            .1
            .send(e)
            .unwrap();
        self.run().await;
    }

    /// 쑥을 채용하고 출근시켜 그 상태로 둠.
    async fn ssuk(&mut self, f: &FloorId, state: &str) {
        self.on_floor(f, hire("ssuk")).await.unwrap();
        self.on_floor(f, Order::ClockIn(id("ssuk"))).await.unwrap();
        self.event(f, CoreEvent::Started(terminal("dot-ssuk", Some(state))))
            .await;
    }

    fn file(&self, f: &FloorId) -> crate::store::CompanyFile {
        let dir = self.dir.path().join("data/floors").join(f.as_str());
        Store::open(dir).unwrap().load().unwrap()
    }

    fn floor(&self, f: &FloorId) -> FloorView {
        let mut all = self.b.view().floors.into_iter();
        all.find(|v| v.floor.id == *f).unwrap()
    }

    fn core(&self, f: &FloorId) -> Arc<FakeCore> {
        self.sessions.cores.lock().unwrap()[&f.session()].0.clone()
    }
}

/// 진짜 훅 서버에 결재 요청을 보냄.
fn ask(port: u16, token: &str) -> tokio::task::JoinHandle<u16> {
    let body = json!({"session_id": uuid::Uuid::new_v4(), "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": {"command": "ls"}});
    let q = reqwest::Client::new()
        .post(format!("http://127.0.0.1:{port}/hook/ssuk"))
        .header("x-dot-token", token)
        .body(body.to_string());
    tokio::spawn(async move { q.send().await.unwrap().status().as_u16() })
}

#[tokio::test(start_paused = true)]
async fn floors_use_their_own_session_port_and_folder() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    let two = b.move_in("밤나무").await;
    assert_ne!(one, two);
    let sessions: Vec<_> = b.sessions.cores.lock().unwrap().keys().cloned().collect();
    assert_eq!(sessions.len(), 2);
    assert!(
        sessions
            .iter()
            .all(|s| s.starts_with("dot-") && s.len() == 12)
    );
    let (a, z) = (b.file(&one), b.file(&two));
    assert_ne!(a.hook_port, z.hook_port);
    assert!(a.hook_port.is_some());
    assert_eq!((a.name.as_str(), a.folder), ("도토리", b.folder("도토리")));
    assert_eq!(
        (b.floor(&one).floor.number, b.floor(&two).floor.number),
        (1, 2)
    );
}

#[tokio::test(start_paused = true)]
async fn same_employee_id_on_two_floors() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    let two = b.move_in("밤나무").await;
    b.ssuk(&one, "idle").await;
    b.ssuk(&two, "idle").await;
    let file = b.file(&two);
    let call = ask(file.hook_port.unwrap(), &file.employees[0].hook_token);
    while b.floor(&two).waiting == 0 {
        b.b.step().await;
    }
    assert_eq!(b.floor(&one).waiting, 0);
    assert!(!call.is_finished());
    call.abort();
}

#[tokio::test(start_paused = true)]
async fn token_of_other_floor_is_refused() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    let two = b.move_in("밤나무").await;
    b.ssuk(&one, "idle").await;
    b.ssuk(&two, "idle").await;
    let token = &b.file(&one).employees[0].hook_token;
    let code = ask(b.file(&two).hook_port.unwrap(), token).await.unwrap();
    assert_eq!(code, 401);
}

#[tokio::test(start_paused = true)]
async fn other_floors_show_only_counts() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    b.ssuk(&one, "working").await;
    let two = b.move_in("밤나무").await;
    let v = b.b.view();
    let (here, view) = v.here.unwrap();
    assert_eq!((here, view.name.as_str()), (two.clone(), "밤나무"));
    let f = b.floor(&one);
    assert_eq!(
        (f.name.as_str(), f.staff, f.working, f.waiting),
        ("도토리", 1, 1, 0)
    );
    b.b.order(BuildingOrder::GoTo(one.clone())).await.unwrap();
    // 다시 켜면 마지막에 있던 층으로 감
    let b = b.restart().await;
    assert_eq!(b.b.view().here.unwrap().0, one);
}

#[tokio::test(start_paused = true)]
async fn folder_in_use_is_refused() {
    let mut b = Bench::new().await;
    b.move_in("work/dotori").await;
    let same = b.folder("work/dotori");
    let inside = b.folder("work/dotori/src");
    let outside = b.folder("work");
    let upper = PathBuf::from(same.to_str().unwrap().to_uppercase());
    for folder in [same.clone(), inside, outside, upper, same.join("../dotori")] {
        assert_eq!(
            b.try_move_in("밤나무", folder.clone()).await,
            Err(Refused::FolderInUse),
            "{folder:?}"
        );
    }
    let missing = b.dir.path().join("없음");
    assert_eq!(
        b.try_move_in("밤나무", missing).await,
        Err(Refused::FolderMissing)
    );
    // 이름이 앞부분만 같은 폴더는 다른 폴더임
    let folder = b.folder("work/dotori2");
    assert_eq!(b.try_move_in("밤나무", folder).await, Ok(()));
}

#[tokio::test(start_paused = true)]
async fn one_broken_floor_does_not_stop_others() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    let two = b.move_in("밤나무").await;
    b.ssuk(&two, "idle").await;
    let path = b.dir.path().join("data/floors").join(one.as_str());
    let path = path.join("company.json");
    let good = std::fs::read(&path).unwrap();
    std::fs::write(&path, "{").unwrap();
    let mut b = b.restart().await;
    assert!(b.floor(&one).broken.unwrap().contains("company.json"));
    assert_eq!(b.floor(&two).broken, None);
    assert_eq!(b.b.view().here.unwrap().1.desks.len(), 1);
    // 파일을 고치고 그 층으로 가면 다시 엶
    std::fs::write(&path, good).unwrap();
    b.b.order(BuildingOrder::GoTo(one.clone())).await.unwrap();
    b.run().await;
    assert_eq!(b.floor(&one).broken, None);
    assert_eq!(b.b.view().here.unwrap().0, one);
}

#[tokio::test(start_paused = true)]
async fn close_door_refuses_while_working() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    b.ssuk(&one, "working").await;
    let close = BuildingOrder::CloseDoor(one.clone());
    assert_eq!(b.b.order(close).await, Err(Refused::SomeoneIsWorking));
    assert!(b.core(&one).killed.lock().unwrap().is_empty());
    assert!(b.sessions.stopped.lock().unwrap().is_empty());
    assert!(!b.floor(&one).floor.closed);
}

#[tokio::test(start_paused = true)]
async fn close_and_reopen_keeps_chats() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    let two = b.move_in("밤나무").await;
    b.ssuk(&one, "idle").await;
    b.on_floor(
        &one,
        Order::Say {
            to: id("ssuk"),
            text: "/compact".into(),
        },
    )
    .await
    .unwrap();
    b.event(
        &one,
        CoreEvent::Status {
            address: "t1".into(),
            status: Some(Status {
                state: "done".into(),
                kind: None,
                msg: None,
            }),
        },
    )
    .await;
    b.b.order(BuildingOrder::GoTo(one.clone())).await.unwrap();
    b.b.order(BuildingOrder::CloseDoor(one.clone()))
        .await
        .unwrap();
    b.run().await;
    assert_eq!(*b.core(&one).killed.lock().unwrap(), ["dot-ssuk"]);
    assert_eq!(*b.sessions.stopped.lock().unwrap(), [one.session()]);
    assert!(b.floor(&one).floor.closed);
    assert_eq!(b.floor(&one).name, "도토리");
    assert_eq!(b.b.view().here.unwrap().0, two);
    // 문 닫은 층은 앱을 다시 켜도 켜지지 않음
    let mut b = b.restart().await;
    assert_eq!(b.sessions.cores.lock().unwrap().len(), 1);
    b.b.order(BuildingOrder::Reopen(one.clone())).await.unwrap();
    b.run().await;
    let (here, view) = b.b.view().here.unwrap();
    assert_eq!(here, one);
    assert_eq!(b.floor(&one).floor.number, 1);
    assert_eq!(view.desks[0].chat.items.len(), 1);
    assert_eq!(view.desks[0].presence, Presence::Out);
}

#[tokio::test(start_paused = true)]
async fn slow_floor_does_not_stop_others() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    let two = b.move_in("밤나무").await;
    b.ssuk(&one, "idle").await;
    *b.sessions.stuck.lock().unwrap() = true;
    let folder = b.folder("참나무");
    let close = BuildingOrder::CloseDoor(two.clone());
    let moves = async {
        b.b.order(close).await.unwrap();
        b.try_move_in("참나무", folder).await.unwrap();
    };
    let second = Duration::from_secs(1);
    tokio::time::timeout(second, moves).await.unwrap();
    let three = b.b.view().at.unwrap();
    assert!(b.floor(&three).opening);
    assert!(b.b.view().here.is_none());
    // 다른 층은 그대로 일함
    b.b.order(BuildingOrder::GoTo(one.clone())).await.unwrap();
    let (to, text) = (id("ssuk"), "안녕".into());
    b.on_floor(&one, Order::Say { to, text }).await.unwrap();
    assert_eq!(*b.core(&one).sent.lock().unwrap(), ["안녕"]);
}

#[tokio::test(start_paused = true)]
async fn floor_without_file_does_not_block_new_companies() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    let dir = b.dir.path().join("data/floors").join(one.as_str());
    std::fs::remove_file(dir.join("company.json")).unwrap();
    let mut b = b.restart().await;
    let folder = b.folder("밤나무");
    assert_eq!(b.try_move_in("밤나무", folder).await, Ok(()));
}

// ---------------------------------------------------------------- 도구실

impl Bench {
    async fn tool(&mut self, o: ToolOrder) -> Result<(), Refused> {
        let r = self.b.order(BuildingOrder::Tool(o)).await;
        self.run().await;
        r
    }

    fn tools(&self) -> ToolsView {
        self.b.view().tools
    }
}

#[tokio::test]
async fn tools_are_checked_when_the_building_opens() {
    let b = Bench::new().await;
    let t = b.tools();
    assert!(!t.checking);
    let login = |id| t.states.tools[&id].login;
    assert_eq!(login(ToolId::Claude), Some(true));
    assert_eq!(login(ToolId::Codex), Some(false));
}

fn used(t: &ToolsView) -> Option<u32> {
    let seen = t.accounts[&ToolId::Claude].seen.as_ref();
    seen.map(|(all, _)| all[0].used)
}

#[tokio::test]
async fn limits_and_models_are_read_when_the_building_opens() {
    let b = Bench::new().await;
    let t = b.tools();
    assert!(t.reading.is_empty());
    assert_eq!(used(&t), Some(39));
    let claude = &t.accounts[&ToolId::Claude];
    assert_eq!(claude.models.len(), 2);
    assert!(claude.asked > 1_700_000_000);
    // 답하지 않은 것을 0%로 보이지 않음
    let codex = &t.accounts[&ToolId::Codex];
    assert!(matches!(codex.limits, Limits::Unknown(_)));
    assert_eq!(codex.seen, None);
    let talks = b.pc.talks.lock().unwrap().clone();
    let claude = talks.iter().find(|t| t.starts_with("claude")).unwrap();
    // 사용자의 훅과 플러그인을 돌리지 않고 대화도 남기지 않음
    for part in ["--safe-mode", "--no-session-persistence", "--tools"] {
        assert!(claude.contains(part), "{claude}");
    }
}

/// 환경 변수의 토큰으로 일하면 Claude Code가 한도를 말하지 않음.
#[tokio::test]
async fn limits_of_the_login_are_shown_as_such_when_a_token_is_used() {
    let mut b = Bench::new().await;
    assert!(!b.tools().accounts[&ToolId::Claude].by_login);
    *b.pc.token.lock().unwrap() = Some(true);
    b.tool(ToolOrder::Limits).await.unwrap();
    let t = b.tools();
    assert_eq!(used(&t), Some(39));
    assert!(t.accounts[&ToolId::Claude].by_login);
    // 답을 듣지 못해 옛 값이 남아도 누구의 것인지는 그대로임
    *b.pc.silent.lock().unwrap() = true;
    b.tool(ToolOrder::Limits).await.unwrap();
    assert!(b.tools().accounts[&ToolId::Claude].by_login);
}

#[tokio::test]
async fn token_without_a_login_says_why_there_are_no_limits() {
    let mut b = Bench::new().await;
    *b.pc.token.lock().unwrap() = Some(false);
    let tool = ToolId::Claude;
    b.tool(ToolOrder::Open { tool, login: true }).await.unwrap();
    b.tool(ToolOrder::Close).await.unwrap();
    let t = b.tools();
    let Limits::Unknown(why) = &t.accounts[&ToolId::Claude].limits else {
        panic!()
    };
    assert!(why.contains(TOKEN), "{why}");
    assert_eq!(used(&t), None);
}

#[tokio::test]
async fn failing_to_ask_again_keeps_the_old_limits() {
    let mut b = Bench::new().await;
    *b.pc.silent.lock().unwrap() = true;
    b.tool(ToolOrder::Limits).await.unwrap();
    let t = b.tools();
    assert_eq!(used(&t), Some(39));
    let claude = &t.accounts[&ToolId::Claude];
    assert!(matches!(claude.limits, Limits::Unknown(_)));
    // 다시 로그인했으면 다른 계정일 수 있음
    let tool = ToolId::Claude;
    b.tool(ToolOrder::Open { tool, login: true }).await.unwrap();
    b.tool(ToolOrder::Close).await.unwrap();
    assert_eq!(used(&b.tools()), None);
}

#[tokio::test(start_paused = true)]
async fn commands_are_asked_in_the_folder_of_someone_at_work() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    let two = b.move_in("밤나무").await;
    let places = |b: &Bench| b.pc.places.lock().unwrap().clone();
    let list = |f: &FloorId| BuildingOrder::Commands(f.clone(), ToolId::Claude);
    let knows = |b: &Bench, f: &FloorId| {
        let all = &b.b.rooms[f].company.view().desks[0].commands;
        all.iter().any(|c| c.name == "/release-note")
    };
    // 폴더를 믿을지 아직 답하지 않았을 수 있음
    b.on_floor(&one, hire("ssuk")).await.unwrap();
    b.on_floor(&one, Order::ClockIn(id("ssuk"))).await.unwrap();
    b.b.order(list(&one)).await.unwrap();
    b.run().await;
    assert!(places(&b).is_empty());
    b.event(&one, CoreEvent::Started(terminal("dot-ssuk", Some("idle"))))
        .await;
    b.ssuk(&two, "idle").await;
    b.b.order(list(&one)).await.unwrap();
    b.run().await;
    assert_eq!(places(&b), [b.folder("도토리")]);
    assert!(knows(&b, &one));
    // 다른 회사의 명령이 섞이지 않음
    assert!(!knows(&b, &two));
    let talks = b.pc.talks.lock().unwrap().clone();
    let last = talks.last().unwrap();
    for part in [
        "disableAllHooks",
        "--strict-mcp-config",
        "--no-session-persistence",
    ] {
        assert!(last.contains(part), "{last}");
    }
    // 글자를 칠 때마다 묻지 않음
    b.b.order(list(&one)).await.unwrap();
    b.run().await;
    assert_eq!(places(&b).len(), 1);
    tokio::time::advance(Duration::from_secs(61)).await;
    // 답이 없으면 아는 것을 그대로 둠
    *b.pc.silent.lock().unwrap() = true;
    b.b.order(list(&one)).await.unwrap();
    b.run().await;
    assert_eq!(places(&b).len(), 2);
    assert!(knows(&b, &one));
}

#[tokio::test]
async fn limits_are_not_asked_twice_at_once_or_for_other_settings() {
    let mut b = Bench::new().await;
    let count = |b: &Bench| b.pc.talks.lock().unwrap().len();
    assert_eq!(count(&b), 2);
    let mut setup = Setup {
        ask_always: true,
        ..Setup::default()
    };
    let set = |s: &Setup| ToolOrder::Setup(ToolId::Claude, s.clone());
    b.tool(set(&setup)).await.unwrap();
    assert_eq!(count(&b), 2);
    // 프로그램이 바뀌면 다른 계정일 수 있음
    setup.program = Some("claude2".into());
    b.tool(set(&setup)).await.unwrap();
    assert_eq!(count(&b), 3);
    *b.pc.slow.lock().unwrap() = true;
    b.tool(ToolOrder::Limits).await.unwrap();
    b.tool(ToolOrder::Limits).await.unwrap();
    b.tool(ToolOrder::Check).await.unwrap();
    assert_eq!(count(&b), 5);
    assert_eq!(b.tools().reading.len(), 2);
}

#[tokio::test]
async fn setup_is_kept_and_reaches_open_floors() {
    let mut b = Bench::new().await;
    let f = b.move_in("a").await;
    let setup = Setup {
        model: Some("opus".into()),
        ..Setup::default()
    };
    b.tool(ToolOrder::Setup(ToolId::Claude, setup.clone()))
        .await
        .unwrap();
    b.ssuk(&f, "idle").await;
    let argv = b.core(&f).runs.lock().unwrap()[0].argv.clone();
    assert!(argv.windows(2).any(|w| w == ["--model", "opus"]));
    let b = b.restart().await;
    assert_eq!(b.tools().tools.claude, setup);
}

#[tokio::test]
async fn model_in_use_on_any_floor_cannot_be_removed() {
    let mut b = Bench::new().await;
    let f = b.move_in("a").await;
    b.tool(ToolOrder::AddModel {
        name: "집 서버".into(),
        address: "http://localhost:1".into(),
        model: "qwen".into(),
    })
    .await
    .unwrap();
    // 등록하면 바로 확인함
    let m = b.tools().tools.models[0].clone();
    assert_eq!(m.checked.unwrap().claude, Fit::Works);
    let hired = hire_with("ssuk", ToolId::Claude, Some(&m.id));
    b.on_floor(&f, hired).await.unwrap();
    let user = b.tools().users.remove(0);
    assert_eq!((user.floor, user.model), (1, Some(m.id.clone())));
    // 문 닫은 층의 직원도 셈
    b.b.order(BuildingOrder::CloseDoor(f)).await.unwrap();
    b.run().await;
    let gone = b.tool(ToolOrder::RemoveModel(m.id)).await;
    assert_eq!(gone, Err(Refused::ToolInUse));
    assert_eq!(b.tools().tools.models.len(), 1);
}

#[tokio::test]
async fn model_an_employee_will_move_to_cannot_be_removed() {
    let mut b = Bench::new().await;
    let f = b.move_in("a").await;
    b.tool(ToolOrder::AddModel {
        name: "집 서버".into(),
        address: "http://localhost:1".into(),
        model: "qwen".into(),
    })
    .await
    .unwrap();
    let m = b.tools().tools.models[0].id.clone();
    b.ssuk(&f, "idle").await;
    // 일하는 중에 고치면 다음 출근부터 그 모델을 씀
    let edit = Order::Edit {
        id: id("ssuk"),
        profile: profile(ToolId::Claude, Some(m.clone())),
    };
    b.on_floor(&f, edit).await.unwrap();
    assert_eq!(b.tools().users[0].model, None);
    let gone = b.tool(ToolOrder::RemoveModel(m)).await;
    assert_eq!(gone, Err(Refused::ToolInUse));
}

#[tokio::test]
async fn own_tool_can_be_added_and_removed() {
    let mut b = Bench::new().await;
    let add = ToolOrder::AddOwn {
        name: "내 도구".into(),
        command: "mine --go".into(),
    };
    b.tool(add).await.unwrap();
    let own = b.tools().tools.own[0].clone();
    assert_eq!(own.command, "mine --go");
    b.tool(ToolOrder::RemoveOwn(own.id)).await.unwrap();
    assert!(b.tools().tools.own.is_empty());
}

#[tokio::test]
async fn login_opens_a_terminal_without_any_company() {
    let mut b = Bench::new().await;
    let open = ToolOrder::Open {
        tool: ToolId::Codex,
        login: true,
    };
    b.tool(open).await.unwrap();
    let t = b.tools().terminal.unwrap();
    assert_eq!(
        (t.tool, t.login, t.stage),
        (ToolId::Codex, true, Stage::Open)
    );
    assert!(b.b.tool_screen(80, 24).is_some());
    let (core, events) = {
        let cores = b.sessions.cores.lock().unwrap();
        let (core, tx) = &cores["dot-tools"];
        (core.clone(), tx.clone())
    };
    assert_eq!(core.runs.lock().unwrap()[0].argv, ["codex", "login"]);
    events
        .send(CoreEvent::Finished {
            address: "t1".into(),
        })
        .unwrap();
    b.run().await;
    assert_eq!(b.tools().terminal.unwrap().stage, Stage::Ended);
    b.tool(ToolOrder::Close).await.unwrap();
    assert_eq!(b.tools().terminal, None);
    assert_eq!(*b.sessions.stopped.lock().unwrap(), ["dot-tools"]);
}

#[tokio::test]
async fn unreadable_tools_file_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("data")).unwrap();
    let path = dir.path().join("data/tools.json");
    std::fs::write(&path, "{깨짐").unwrap();
    let opened = Building::open(
        dir.path().join("data"),
        Arc::new(FakeSessions::default()),
        FakePc::default(),
        |_| None,
    )
    .await;
    assert!(matches!(opened, Err(StoreError::Broken { .. })));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{깨짐");
}

#[tokio::test]
async fn closing_the_app_ends_the_tool_terminal_but_not_the_companies() {
    let mut b = Bench::new().await;
    b.move_in("하나").await;
    let open = ToolOrder::Open {
        tool: ToolId::Claude,
        login: false,
    };
    b.tool(open).await.unwrap();
    b.b.leave().await;
    assert_eq!(*b.sessions.stopped.lock().unwrap(), ["dot-tools"]);
}

// ---------------------------------------------------------------- 테마

impl Bench {
    async fn theme(&mut self, o: ThemeOrder) {
        self.b.order(BuildingOrder::Theme(o)).await.unwrap();
        self.run().await;
    }

    fn themes(&self) -> Vec<Arc<Theme>> {
        self.b.view().themes
    }
}

#[tokio::test(start_paused = true)]
async fn each_company_wears_its_own_theme() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    let two = b.move_in("밤나무").await;
    b.on_floor(&one, Order::Wear("forest".into()))
        .await
        .unwrap();
    b.on_floor(&two, Order::Wear("space".into())).await.unwrap();
    assert_eq!(b.floor(&one).theme, "forest");
    assert_eq!(b.floor(&two).theme, "space");
    // 문을 닫아도, 껐다 켜도 그대로임
    b.b.order(BuildingOrder::CloseDoor(two.clone()))
        .await
        .unwrap();
    assert_eq!(b.floor(&two).theme, "space");
    let b = b.restart().await;
    assert_eq!(b.floor(&one).theme, "forest");
    assert_eq!(b.floor(&two).theme, "space");
}

#[tokio::test(start_paused = true)]
async fn floor_knows_its_theme_while_it_opens() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    b.on_floor(&one, Order::Wear("forest".into()))
        .await
        .unwrap();
    let Bench { dir, b, .. } = b;
    drop(b);
    let sessions = Arc::new(FakeSessions::default());
    *sessions.stuck.lock().unwrap() = true;
    let b = Building::open(dir.path().join("data"), sessions, FakePc::default(), |_| {
        None
    })
    .await;
    let v = b.unwrap().view();
    assert!(v.floors[0].opening);
    assert_eq!(v.floors[0].theme, "forest");
}

#[tokio::test(start_paused = true)]
async fn old_company_file_wears_the_base() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    assert_eq!(b.floor(&one).theme, "");
    let path = b.dir.path().join("data/floors").join(one.as_str());
    let path = path.join("company.json");
    let mut v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    v.as_object_mut().unwrap().remove("theme");
    std::fs::write(&path, v.to_string()).unwrap();
    let b = b.restart().await;
    assert_eq!(b.floor(&one).name, "도토리");
}

#[tokio::test(start_paused = true)]
async fn copy_is_worn_only_here_and_file_changes_show_up() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    let two = b.move_in("밤나무").await;
    let copy = ThemeOrder::Copy {
        from: "forest".into(),
        name: "우리 숲".into(),
        floor: Some(two.clone()),
    };
    b.theme(copy).await;
    let id = b.floor(&two).theme;
    let mine = |b: &Bench| b.themes().into_iter().find(|t| t.id == id).unwrap();
    assert_eq!(mine(&b).name, "우리 숲");
    assert_eq!(b.floor(&one).theme, "");
    // 도구나 메모장이 고친 것
    let file = b
        .dir
        .path()
        .join("data/themes")
        .join(&id)
        .join("theme.json");
    std::fs::write(
        file,
        r##"{"name": "가을", "office": {"floor": "#aa5522"}}"##,
    )
    .unwrap();
    b.run().await;
    assert_eq!(mine(&b).name, "가을");
    b.theme(ThemeOrder::Undo(id.clone())).await;
    assert_eq!(mine(&b).name, "우리 숲");
    // 지운 테마를 입던 층은 기본 테마로 돌아감
    b.theme(ThemeOrder::Remove(id.clone())).await;
    assert!(b.themes().iter().all(|t| t.id != id));
    assert_eq!(b.floor(&two).theme, "");
}

#[tokio::test(start_paused = true)]
async fn concept_and_references_go_to_the_chosen_employee_only() {
    let mut b = Bench::new().await;
    let one = b.move_in("도토리").await;
    b.ssuk(&one, "idle").await;
    let picture = b.dir.path().join("참고 그림.png");
    std::fs::write(&picture, b"png").unwrap();
    let make = |by| ThemeOrder::Make {
        name: "버섯 마을".into(),
        concept: "버섯 지붕과 밝은 풀밭".into(),
        colors: vec![[90, 170, 230], [70, 160, 80], [120, 80, 50]],
        references: vec![picture.clone()],
        floor: one.clone(),
        by,
    };
    // 색만 바꿔 입을 때는 아무에게도 보내지 않음
    b.theme(make(None)).await;
    let sent = |b: &Bench| b.core(&one).sent.lock().unwrap().len();
    assert_eq!(sent(&b), 0);
    let first = b.floor(&one).theme;
    let theme = b.themes().into_iter().find(|t| t.id == first).unwrap();
    assert_eq!(theme.name, "버섯 마을");
    assert_ne!(theme.office("floor"), crate::themes::base().office("floor"));
    b.theme(make(Some(id("ssuk")))).await;
    let id = b.floor(&one).theme;
    assert_ne!(id, first);
    let folder = b.dir.path().join("data/themes").join(&id);
    assert!(folder.join("GUIDE.md").is_file());
    let copied = std::fs::read_dir(folder.join("references")).unwrap();
    assert_eq!(copied.count(), 1);
    let said = b.core(&one).sent.lock().unwrap().clone();
    assert_eq!(said.len(), 1);
    let text = format!("{:?}", said[0]);
    for word in [
        "버섯 지붕과 밝은 풀밭",
        "GUIDE.md",
        "theme.json",
        "references",
    ] {
        assert!(text.contains(word), "{word}: {text}");
    }
}
