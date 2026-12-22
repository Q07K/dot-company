use super::*;
use crate::{
    company::{
        Presence,
        tests::{FakeCore, hire, id, terminal},
    },
    herdr::Status,
};
use serde_json::json;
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

struct Bench {
    dir: tempfile::TempDir,
    sessions: Arc<FakeSessions>,
    b: Building,
}

impl Bench {
    async fn new() -> Self {
        Self::on(tempfile::tempdir().unwrap()).await
    }

    async fn on(dir: tempfile::TempDir) -> Self {
        let sessions = Arc::new(FakeSessions::default());
        let b = Building::open(dir.path().join("data"), sessions.clone())
            .await
            .unwrap();
        let mut b = Self { dir, sessions, b };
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
