//! 건물. 층마다 herdr 세션, 훅 서버, 저장 폴더를 따로 두고 회사 하나씩 엶. 화면은 이것만 부름.

use crate::{
    account::{self, Account, Answer},
    commands::{self, Command},
    company::{Company, Core, Order, Presence, Refused, View},
    employee::{Employee, EmployeeId, Work},
    herdr::{
        Attached, CoreEvent, HerdrError, Line, Run, find_hc, pipe_for, start_session, stop_session,
        watch,
    },
    hooks::{HookServer, Incoming, Tokens},
    store::{CompanyFile, Store, StoreError, load_json, save_json},
    themes::{self, Closet, Decode, Rgb, Slot, Theme},
    tools::{
        LocalModel, ModelState, OwnTool, Probe, States, ToolId, ToolOrder, Tools, check,
        check_model,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    task::JoinHandle,
    time::{Interval, MissedTickBehavior, interval},
};
use uuid::Uuid;

const VERSION: u32 = 1;
const TICK: Duration = Duration::from_millis(200);
/// 이만큼의 틱마다 테마 폴더를 다시 봄.
const LOOK: u32 = 4;

/// 무작위 16진수 8자. 폴더와 herdr 세션 이름에 쓰이고 다시 쓰지 않음.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct FloorId(String);

impl FloorId {
    fn random() -> Self {
        Self(Uuid::new_v4().simple().to_string()[..8].into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn session(&self) -> String {
        format!("dot-{}", self.0)
    }
}

impl TryFrom<String> for FloorId {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        let ok = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        if s.len() == 8 && s.bytes().all(ok) {
            Ok(Self(s))
        } else {
            Err(format!("층 아이디가 아님: {s}"))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Floor {
    pub id: FloorId,
    pub number: u32,
    pub closed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildingFile {
    pub version: u32,
    pub floors: Vec<Floor>,
    /// 마지막에 있던 층.
    pub last: Option<FloorId>,
}

impl Default for BuildingFile {
    fn default() -> Self {
        Self {
            version: VERSION,
            floors: vec![],
            last: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildingOrder {
    MoveIn {
        name: String,
        folder: PathBuf,
    },
    CloseDoor(FloorId),
    Reopen(FloorId),
    /// 열지 못했던 층이면 다시 열어 봄.
    GoTo(FloorId),
    On(FloorId, Order),
    /// 그 층에서 이 도구로 쓸 수 있는 명령을 다시 물어봄.
    Commands(FloorId, ToolId),
    /// 도구실에서 하는 것.
    Tool(ToolOrder),
    /// 테마 관리에서 하는 것.
    Theme(ThemeOrder),
}

/// 층이 있으면 그 층이 새 테마를 입음.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeOrder {
    Copy {
        from: String,
        name: String,
        floor: Option<FloorId>,
    },
    Make {
        name: String,
        concept: String,
        /// 참고 그림에서 뽑은 색. 많이 쓰인 것부터.
        colors: Vec<Rgb>,
        references: Vec<PathBuf>,
        floor: FloorId,
        /// 그림을 그려 달라고 맡길 직원. 없으면 색만 바꿈.
        by: Option<EmployeeId>,
    },
    Paint(String, Slot, Rgb),
    PaintOffice(String, String, Rgb),
    Rename(String, String),
    Undo(String),
    Remove(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloorView {
    pub floor: Floor,
    pub name: String,
    /// 입은 테마의 아이디. 비었으면 기본 테마.
    pub theme: String,
    pub waiting: usize,
    pub working: usize,
    pub staff: usize,
    /// 열지 못한 까닭.
    pub broken: Option<String>,
    /// 문을 여는 중.
    pub opening: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildingView {
    pub floors: Vec<FloorView>,
    /// 들어가 있는 층. 열지 못한 층일 수도 있음.
    pub at: Option<FloorId>,
    /// 그 층의 속. 열지 못했으면 없음.
    pub here: Option<(FloorId, View)>,
    pub tools: ToolsView,
    /// 고를 수 있는 테마. 첫 번째가 기본 테마.
    pub themes: Vec<Arc<Theme>>,
    /// 테마 폴더가 있는 곳.
    pub closet: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolsView {
    pub tools: Arc<Tools>,
    pub states: Arc<States>,
    /// 도구를 확인하는 중.
    pub checking: bool,
    /// 도구마다 고를 수 있는 모델과 사용 한도. 아직 답을 듣지 못한 도구는 없음.
    pub accounts: Arc<HashMap<ToolId, Account>>,
    /// 모델과 한도를 물어보는 중인 도구.
    pub reading: BTreeSet<ToolId>,
    /// 확인하는 중인 모델.
    pub asking: BTreeSet<String>,
    /// 문을 연 층의 직원.
    pub users: Vec<User>,
    pub terminal: Option<ToolTerminal>,
    /// 저장하지 못한 까닭.
    pub unsaved: Option<String>,
}

/// 도구를 쓰는 직원 한 명.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub tool: ToolId,
    pub model: Option<String>,
    pub floor: u32,
    /// 그 층에서 몇 번째 직원인지. 얼굴을 정함.
    pub look: usize,
    pub name: String,
    pub role: String,
    pub presence: Presence,
}

/// 도구실에서 연 터미널.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolTerminal {
    /// 열 때마다 새 번호.
    pub number: u64,
    pub tool: ToolId,
    pub login: bool,
    pub stage: Stage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    Opening,
    Open,
    Ended,
    Failed(String),
}

// ---------------------------------------------------------------- 세션

/// 층마다 하나씩 쓰는 herdr 세션을 켜고 끔. 시험에서 바꿔 끼움.
#[async_trait::async_trait]
pub trait Sessions: Send + Sync {
    async fn start(
        &self,
        session: &str,
    ) -> Result<(Arc<dyn Core>, UnboundedReceiver<CoreEvent>), HerdrError>;
    async fn stop(&self, session: &str) -> Result<(), HerdrError>;
}

/// 이 컴퓨터의 herdr-core.
pub struct HerdrSessions;

impl HerdrSessions {
    fn hc() -> Result<PathBuf, HerdrError> {
        find_hc()
            .ok_or_else(|| HerdrError::Session("herdr-core가 이 컴퓨터에 설치되지 않았어요".into()))
    }
}

#[async_trait::async_trait]
impl Sessions for HerdrSessions {
    async fn start(
        &self,
        session: &str,
    ) -> Result<(Arc<dyn Core>, UnboundedReceiver<CoreEvent>), HerdrError> {
        start_session(&Self::hc()?, session).await?;
        let (tx, rx) = unbounded_channel();
        tokio::spawn(watch(pipe_for(session), tx));
        Ok((Arc::new(Line::new(pipe_for(session))), rx))
    }

    async fn stop(&self, session: &str) -> Result<(), HerdrError> {
        stop_session(&Self::hc()?, session).await
    }
}

// ---------------------------------------------------------------- 건물

type Opened = Result<(Arc<dyn Core>, UnboundedReceiver<CoreEvent>), HerdrError>;

enum Event {
    Opened(Opened),
    Core(CoreEvent),
    Hook(Incoming),
}

/// 도구실에서 뒤에 돌린 일의 결과.
enum News {
    Checked(u64, States),
    Read(u64, ToolId, Option<Answer>),
    /// 층을 연 번호와 그 층의 명령.
    Listed(FloorId, u64, ToolId, Vec<Command>),
    Asked(String, ModelState),
    /// 연 터미널의 주소.
    Opened(u64, Result<(Arc<dyn Core>, String), String>),
    Ended(u64, String),
}

/// 다음에 처리할 일.
pub struct Next(What);

enum What {
    Tick,
    Floor(FloorId, u64, Event),
    News(News),
}

/// 도구를 여는 herdr 세션. 회사가 없어도 로그인할 수 있게 층과 따로 둠.
const TOOL_SESSION: &str = "dot-tools";
const TOOL_TERMINAL: &str = "dot-tool";

struct Terminal {
    shown: ToolTerminal,
    at: Option<(Arc<dyn Core>, String)>,
}

struct Room {
    company: Company,
    /// 층을 열 때마다 새 번호. 닫기 전에 온 이벤트를 다시 연 층에 넣지 않게 함.
    opened: u64,
    /// 명령을 마지막으로 물어본 때.
    asked: HashMap<ToolId, tokio::time::Instant>,
    pipes: [JoinHandle<()>; 2],
}

impl Drop for Room {
    fn drop(&mut self) {
        self.pipes.iter().for_each(JoinHandle::abort);
    }
}

pub struct Building {
    root: PathBuf,
    tools: Arc<Tools>,
    probe: Arc<dyn Probe>,
    states: Arc<States>,
    /// 마지막으로 시작한 확인의 번호. 끝나면 None.
    checking: Option<u64>,
    tools_unsaved: Option<String>,
    accounts: Arc<HashMap<ToolId, Account>>,
    /// 물어보는 중인 도구와 마지막으로 시작한 물음의 번호.
    reading: HashMap<ToolId, u64>,
    asking: BTreeSet<String>,
    terminal: Option<Terminal>,
    /// 도구 세션을 켜고 끄는 일. 앞의 일이 끝나야 다음 일을 함.
    tool_door: Option<JoinHandle<()>>,
    news: (UnboundedSender<News>, UnboundedReceiver<News>),
    sessions: Arc<dyn Sessions>,
    file: BuildingFile,
    rooms: HashMap<FloorId, Room>,
    /// 열지 못한 층과 까닭.
    broken: HashMap<FloorId, String>,
    /// 문 닫거나 열지 못한 층의 이름.
    names: HashMap<FloorId, String>,
    /// 그 층이 입은 테마.
    worn: HashMap<FloorId, String>,
    closet: Closet,
    /// 테마 폴더를 다시 볼 때까지 남은 틱.
    look_in: u32,
    opened: u64,
    /// 여는 중인 층과 그 번호.
    opening: HashMap<FloorId, u64>,
    /// 층마다 뒤에서 켜고 끄는 일. 앞의 일이 끝나야 다음 일을 함.
    doors: HashMap<FloorId, JoinHandle<()>>,
    tx: UnboundedSender<(FloorId, u64, Event)>,
    rx: UnboundedReceiver<(FloorId, u64, Event)>,
    ticker: Interval,
}

impl Building {
    pub async fn open(
        root: PathBuf,
        sessions: impl Sessions + 'static,
        probe: impl Probe + 'static,
        decode: Decode,
    ) -> Result<Building, StoreError> {
        std::fs::create_dir_all(&root)?;
        let path = root.join("building.json");
        let file: BuildingFile = load_json(&path)?.unwrap_or_default();
        if file.version != VERSION {
            return Err(StoreError::Broken { path });
        }
        let path = root.join("tools.json");
        let tools: Tools = load_json(&path)?.unwrap_or_default();
        if !tools.is_readable() {
            return Err(StoreError::Broken { path });
        }
        let (tx, rx) = unbounded_channel();
        let mut ticker = interval(TICK);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut b = Building {
            closet: Closet::open(root.join("themes"), decode),
            look_in: LOOK,
            worn: HashMap::new(),
            root,
            tools: Arc::new(tools),
            probe: Arc::new(probe),
            states: Arc::default(),
            checking: None,
            tools_unsaved: None,
            accounts: Arc::default(),
            reading: HashMap::new(),
            asking: BTreeSet::new(),
            terminal: None,
            tool_door: None,
            news: unbounded_channel(),
            sessions: Arc::new(sessions),
            file,
            rooms: HashMap::new(),
            broken: HashMap::new(),
            names: HashMap::new(),
            opened: 0,
            opening: HashMap::new(),
            doors: HashMap::new(),
            tx,
            rx,
            ticker,
        };
        for f in b.file.floors.clone() {
            if let Ok(c) = b.company_file(&f.id) {
                b.names.insert(f.id.clone(), c.name);
                b.worn.insert(f.id.clone(), c.theme);
            }
            if !f.closed {
                b.start_room(&f.id);
            }
        }
        if !b.file.last.as_ref().is_some_and(|l| b.is_open(l)) {
            b.file.last = b.any_open();
        }
        b.check_tools();
        b.read_idle_accounts();
        Ok(b)
    }

    // ------------------------------------------------ 층 열기

    fn is_open(&self, id: &FloorId) -> bool {
        self.file.floors.iter().any(|f| f.id == *id && !f.closed)
    }

    fn any_open(&self) -> Option<FloorId> {
        let open = self.file.floors.iter().find(|f| !f.closed);
        open.map(|f| f.id.clone())
    }

    fn dir(&self, id: &FloorId) -> PathBuf {
        self.root.join("floors").join(id.as_str())
    }

    fn company_file(&self, id: &FloorId) -> Result<CompanyFile, StoreError> {
        Store::open(self.dir(id))?.load()
    }

    /// 층마다 뒤에서 차례대로 함. 한 층이 느려도 다른 층은 기다리지 않음.
    fn at_door(&mut self, id: &FloorId, work: impl Future<Output = ()> + Send + 'static) {
        let before = self.doors.remove(id);
        let work = tokio::spawn(async move {
            if let Some(b) = before {
                let _ = b.await;
            }
            work.await;
        });
        self.doors.insert(id.clone(), work);
    }

    /// 다 켜지면 `Event::Opened`가 옴.
    fn start_room(&mut self, id: &FloorId) {
        if self.opening.contains_key(id) || self.rooms.contains_key(id) {
            return;
        }
        self.opened += 1;
        let opened = self.opened;
        self.opening.insert(id.clone(), opened);
        self.broken.remove(id);
        let (sessions, tx, floor) = (self.sessions.clone(), self.tx.clone(), id.clone());
        self.at_door(id, async move {
            let started = sessions.start(&floor.session()).await;
            let _ = tx.send((floor, opened, Event::Opened(started)));
        });
    }

    async fn open_room(&mut self, id: &FloorId, opened: u64, started: Opened) {
        let made = match started {
            Ok((core, events)) => self
                .make_room(id, opened, core, events)
                .await
                .map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        match made {
            Ok(room) => {
                self.broken.remove(id);
                self.rooms.insert(id.clone(), room);
            }
            Err(why) => {
                self.broken.insert(id.clone(), why);
            }
        }
    }

    async fn make_room(
        &self,
        id: &FloorId,
        opened: u64,
        core: Arc<dyn Core>,
        events: UnboundedReceiver<CoreEvent>,
    ) -> Result<Room, StoreError> {
        let store = Store::open(self.dir(id))?;
        let port = store.load()?.hook_port;
        let tokens = Tokens::default();
        let (tx, hooks) = unbounded_channel();
        let server = HookServer::start(port, tokens.clone(), tx).await?;
        let mut company = Company::new(core, store, server, tokens)?;
        company.equip(self.tools.clone());
        Ok(Room {
            company,
            opened,
            asked: HashMap::new(),
            pipes: [
                self.forward(id, opened, events, Event::Core),
                self.forward(id, opened, hooks, Event::Hook),
            ],
        })
    }

    fn forward<T: Send + 'static>(
        &self,
        id: &FloorId,
        opened: u64,
        mut from: UnboundedReceiver<T>,
        wrap: fn(T) -> Event,
    ) -> JoinHandle<()> {
        let (tx, id) = (self.tx.clone(), id.clone());
        tokio::spawn(async move {
            while let Some(e) = from.recv().await {
                if tx.send((id.clone(), opened, wrap(e))).is_err() {
                    break;
                }
            }
        })
    }

    // ------------------------------------------------ 명령

    pub async fn order(&mut self, o: BuildingOrder) -> Result<(), Refused> {
        match o {
            BuildingOrder::MoveIn { name, folder } => self.move_in(name, folder)?,
            BuildingOrder::CloseDoor(id) => self.close_door(&id)?,
            BuildingOrder::Reopen(id) => {
                let floor = self.file.floors.iter_mut().find(|f| f.id == id && f.closed);
                if let Some(f) = floor {
                    f.closed = false;
                    self.start_room(&id);
                    self.file.last = Some(id);
                    self.save();
                }
            }
            BuildingOrder::GoTo(id) => {
                if self.is_open(&id) {
                    self.start_room(&id);
                    self.file.last = Some(id);
                    self.save();
                }
            }
            BuildingOrder::On(id, o) => {
                if let Some(r) = self.rooms.get_mut(&id) {
                    r.company.order(o).await?;
                }
            }
            BuildingOrder::Commands(id, tool) => self.list_commands(id, tool),
            BuildingOrder::Tool(o) => self.tool_order(o)?,
            BuildingOrder::Theme(o) => self.theme_order(o).await?,
        }
        Ok(())
    }

    /// 폴더의 설정을 읽게 되므로 그 폴더에서 일하는 직원이 있을 때만 물어봄.
    fn list_commands(&mut self, id: FloorId, tool: ToolId) {
        const AGAIN: Duration = Duration::from_secs(60);
        let Some(room) = self.rooms.get_mut(&id) else {
            return;
        };
        let lately = room.asked.get(&tool).is_some_and(|t| t.elapsed() < AGAIN);
        if lately || !room.company.is_at_work(&tool) {
            return;
        }
        room.asked.insert(tool.clone(), tokio::time::Instant::now());
        let (opened, folder) = (room.opened, room.company.folder().to_path_buf());
        let (probe, tools, tx) = (self.probe.clone(), self.tools.clone(), self.news.0.clone());
        tokio::spawn(async move {
            if let Some(all) = commands::read(&*probe, &tools, &tool, &folder).await {
                let _ = tx.send(News::Listed(id, opened, tool, all));
            }
        });
    }

    fn move_in(&mut self, name: String, folder: PathBuf) -> Result<(), Refused> {
        if !folder.is_dir() {
            return Err(Refused::FolderMissing);
        }
        let mine = same_form(&folder);
        for f in &self.file.floors {
            let Ok(c) = self.company_file(&f.id) else {
                continue;
            };
            if c.folder.as_os_str().is_empty() {
                continue;
            }
            let other = same_form(&c.folder);
            if mine.starts_with(&other) || other.starts_with(&mine) {
                return Err(Refused::FolderInUse);
            }
        }
        let floor = Floor {
            id: FloorId::random(),
            number: self.file.floors.iter().map(|f| f.number).max().unwrap_or(0) + 1,
            closed: false,
        };
        let id = floor.id.clone();
        self.file.floors.push(floor);
        self.file.last = Some(id.clone());
        self.names.insert(id.clone(), name.clone());
        let file = CompanyFile {
            name,
            folder: std::path::absolute(&folder).unwrap_or(folder),
            ..CompanyFile::default()
        };
        let saved = Store::open(self.dir(&id)).and_then(|s| s.save(&file));
        if let Err(e) = saved {
            self.broken.insert(id, e.to_string());
            return Ok(());
        }
        self.save();
        self.start_room(&id);
        Ok(())
    }

    fn close_door(&mut self, id: &FloorId) -> Result<(), Refused> {
        if !self.is_open(id) {
            return Ok(());
        }
        if self.rooms.get(id).is_some_and(|r| r.company.is_busy()) {
            return Err(Refused::SomeoneIsWorking);
        }
        let leaving = self.rooms.remove(id).map(|room| {
            let counts = room.company.counts();
            self.names.insert(id.clone(), counts.name);
            self.worn.insert(id.clone(), counts.theme);
            room.company.close()
        });
        self.opening.remove(id);
        self.broken.remove(id);
        let (sessions, session) = (self.sessions.clone(), id.session());
        self.at_door(id, async move {
            if let Some(l) = leaving {
                l.await;
            }
            // 끄지 못해도 직원은 이미 퇴근했음. 다시 열 때 그 세션을 그대로 씀
            let _ = sessions.stop(&session).await;
        });
        if let Some(f) = self.file.floors.iter_mut().find(|f| f.id == *id) {
            f.closed = true;
        }
        if self.file.last.as_ref() == Some(id) {
            self.file.last = self.any_open();
        }
        self.save();
        Ok(())
    }

    // ------------------------------------------------ 테마

    async fn theme_order(&mut self, o: ThemeOrder) -> Result<(), Refused> {
        let failed = |_| Refused::ThemeNotSaved;
        match o {
            ThemeOrder::Copy { from, name, floor } => {
                let id = self.closet.copy(&from, &name).map_err(failed)?;
                if let Some(f) = floor {
                    self.wear(&f, id).await?;
                }
            }
            ThemeOrder::Make {
                name,
                concept,
                colors,
                references,
                floor,
                by,
            } => {
                let made = self.closet.make_from(&name, &concept, &colors, &references);
                let id = made.map_err(failed)?;
                let folder = self.closet.folder(&id);
                self.wear(&floor, id).await?;
                if let (Some(to), Some(folder)) = (by, folder)
                    && let Some(r) = self.rooms.get_mut(&floor)
                {
                    let text = themes::ask(&folder, &name, &concept, references.len());
                    r.company.order(Order::Say { to, text }).await?;
                }
            }
            ThemeOrder::Paint(id, slot, c) => self.closet.paint(&id, slot, c).map_err(failed)?,
            ThemeOrder::PaintOffice(id, name, c) => {
                self.closet.paint_office(&id, &name, c).map_err(failed)?;
            }
            ThemeOrder::Rename(id, name) => self.closet.rename(&id, &name).map_err(failed)?,
            ThemeOrder::Undo(id) => self.closet.undo(&id).map_err(failed)?,
            ThemeOrder::Remove(id) => {
                self.closet.remove(&id).map_err(failed)?;
                // 문 닫은 층은 다시 열 때 기본 테마로 보임
                for r in self.rooms.values_mut() {
                    if r.company.counts().theme == id {
                        r.company.order(Order::Wear(String::new())).await?;
                    }
                }
            }
        }
        Ok(())
    }

    async fn wear(&mut self, floor: &FloorId, theme: String) -> Result<(), Refused> {
        match self.rooms.get_mut(floor) {
            Some(r) => r.company.order(Order::Wear(theme)).await,
            None => Ok(()),
        }
    }

    // ------------------------------------------------ 도구실

    fn tool_order(&mut self, o: ToolOrder) -> Result<(), Refused> {
        match o {
            ToolOrder::Check => {
                self.check_tools();
                self.read_idle_accounts();
            }
            ToolOrder::Limits => self.read_idle_accounts(),
            ToolOrder::Setup(tool, setup) => {
                let program = |t: &Tools| t.setup(&tool).and_then(|s| s.program.clone());
                let old = program(&self.tools);
                self.change_tools(|t| match tool {
                    ToolId::Claude => t.claude = setup,
                    ToolId::Codex => t.codex = setup,
                    ToolId::Own(_) => {}
                });
                self.check_tools();
                if program(&self.tools) != old {
                    self.forget_account(&tool);
                    self.read_account(tool);
                }
            }
            ToolOrder::AddOwn { name, command } => {
                let own = OwnTool::new(&name, &command);
                self.change_tools(|t| t.own.push(own));
                self.check_tools();
            }
            ToolOrder::RemoveOwn(id) => {
                if self.is_used(|w| w.tool == ToolId::Own(id.clone())) {
                    return Err(Refused::ToolInUse);
                }
                self.change_tools(|t| t.own.retain(|o| o.id != id));
            }
            ToolOrder::AddModel {
                name,
                address,
                model,
            } => {
                let m = LocalModel::new(&name, &address, &model)?;
                let id = m.id.clone();
                self.change_tools(|t| t.models.push(m));
                self.ask_model(&id);
            }
            ToolOrder::RemoveModel(id) => {
                if self.is_used(|w| w.model.as_ref() == Some(&id)) {
                    return Err(Refused::ToolInUse);
                }
                self.change_tools(|t| t.models.retain(|m| m.id != id));
            }
            ToolOrder::CheckModel(id) => self.ask_model(&id),
            ToolOrder::Open { tool, login } => self.open_tool(tool, login),
            ToolOrder::Close => self.close_tool(),
        }
        Ok(())
    }

    fn change_tools(&mut self, f: impl FnOnce(&mut Tools)) {
        f(Arc::make_mut(&mut self.tools));
        let saved = save_json(&self.root.join("tools.json"), &*self.tools);
        self.tools_unsaved = saved.err().map(|e| e.to_string());
        for r in self.rooms.values_mut() {
            r.company.equip(self.tools.clone());
        }
    }

    /// 문 닫은 층까지 모두 봄. 읽지 못한 층이 있으면 쓰는 것으로 봄.
    fn is_used(&self, by: impl Fn(&Work) -> bool) -> bool {
        self.file.floors.iter().any(|f| {
            let file = self.company_file(&f.id);
            file.map_or(true, |c| {
                let mut works = c.employees.iter().flat_map(Employee::works);
                works.any(|w| by(&w))
            })
        })
    }

    fn check_tools(&mut self) {
        self.opened += 1;
        let number = self.opened;
        self.checking = Some(number);
        let (probe, tools, tx) = (self.probe.clone(), self.tools.clone(), self.news.0.clone());
        tokio::spawn(async move {
            let states = check(&*probe, &tools).await;
            let _ = tx.send(News::Checked(number, states));
        });
    }

    /// 물어보는 중이 아닌 도구에만 물어봄.
    fn read_idle_accounts(&mut self) {
        for tool in [ToolId::Claude, ToolId::Codex] {
            if !self.reading.contains_key(&tool) {
                self.read_account(tool);
            }
        }
    }

    /// 앞서 물어본 것의 답은 버림.
    fn read_account(&mut self, tool: ToolId) {
        self.opened += 1;
        let number = self.opened;
        self.reading.insert(tool.clone(), number);
        let (probe, tools, tx) = (self.probe.clone(), self.tools.clone(), self.news.0.clone());
        tokio::spawn(async move {
            let answer = account::read(&*probe, &tools, &tool).await;
            let _ = tx.send(News::Read(number, tool, answer));
        });
    }

    /// 다른 계정이 되었을 수 있을 때 부름.
    fn forget_account(&mut self, tool: &ToolId) {
        Arc::make_mut(&mut self.accounts).remove(tool);
    }

    fn ask_model(&mut self, id: &str) {
        let Some(m) = self.tools.model(id).cloned() else {
            return;
        };
        if !self.asking.insert(id.into()) {
            return;
        }
        let (probe, tx) = (self.probe.clone(), self.news.0.clone());
        tokio::spawn(async move {
            let state = check_model(&*probe, &m).await;
            let _ = tx.send(News::Asked(m.id, state));
        });
    }

    fn at_tool_door(&mut self, work: impl Future<Output = ()> + Send + 'static) {
        let before = self.tool_door.take();
        self.tool_door = Some(tokio::spawn(async move {
            if let Some(b) = before {
                let _ = b.await;
            }
            work.await;
        }));
    }

    fn open_tool(&mut self, tool: ToolId, login: bool) {
        self.close_tool();
        let mut argv = self.tools.command(&tool);
        if argv.is_empty() {
            return;
        }
        if login {
            let words: &[&str] = match tool {
                ToolId::Claude => &["auth", "login"],
                ToolId::Codex => &["login"],
                ToolId::Own(_) => &[],
            };
            argv.extend(words.iter().map(|w| w.to_string()));
        }
        self.opened += 1;
        let number = self.opened;
        self.terminal = Some(Terminal {
            shown: ToolTerminal {
                number,
                tool,
                login,
                stage: Stage::Opening,
            },
            at: None,
        });
        let run = Run {
            argv,
            name: TOOL_TERMINAL.into(),
            cwd: std::env::home_dir().unwrap_or_else(|| self.root.clone()),
            labels: BTreeMap::new(),
            env: BTreeMap::new(),
            cols: 100,
            rows: 30,
        };
        let (sessions, tx) = (self.sessions.clone(), self.news.0.clone());
        self.at_tool_door(async move {
            let opening = async {
                let (core, events) = sessions.start(TOOL_SESSION).await?;
                // 앱이 갑자기 꺼져 남은 것이 있으면 치움
                let _ = core.kill(TOOL_TERMINAL).await;
                let _ = core.remove(TOOL_TERMINAL).await;
                let address = core.run(run).await?;
                Ok::<_, HerdrError>((core, events, address))
            };
            match opening.await {
                Ok((core, mut events, address)) => {
                    let _ = tx.send(News::Opened(number, Ok((core, address))));
                    tokio::spawn(async move {
                        while let Some(e) = events.recv().await {
                            if let CoreEvent::Finished { address } = e
                                && tx.send(News::Ended(number, address)).is_err()
                            {
                                break;
                            }
                        }
                    });
                }
                Err(e) => {
                    let _ = tx.send(News::Opened(number, Err(e.to_string())));
                }
            }
        });
    }

    /// 앱을 닫기 전에 부름. 도구실의 터미널만 끝내고 직원은 계속 일하게 둠.
    pub async fn leave(&mut self) {
        self.close_tool();
        if let Some(door) = self.tool_door.take() {
            let _ = door.await;
        }
    }

    fn close_tool(&mut self) {
        let Some(t) = self.terminal.take() else {
            return;
        };
        let sessions = self.sessions.clone();
        self.at_tool_door(async move {
            let _ = sessions.stop(TOOL_SESSION).await;
        });
        self.look_again(t.shown.tool, t.shown.login);
    }

    /// 도구의 터미널에서 로그인했거나 설정을 바꿨을 수 있음.
    fn look_again(&mut self, tool: ToolId, login: bool) {
        self.check_tools();
        if login {
            self.forget_account(&tool);
        }
        if tool.answers() {
            self.read_account(tool);
        }
    }

    fn news(&mut self, n: News) {
        match n {
            News::Checked(number, states) => {
                if self.checking == Some(number) {
                    self.checking = None;
                    self.states = Arc::new(states);
                }
            }
            News::Read(number, tool, answer) => {
                if self.reading.get(&tool) != Some(&number) {
                    return;
                }
                self.reading.remove(&tool);
                let accounts = Arc::make_mut(&mut self.accounts);
                let old = accounts.remove(&tool);
                // 프로그램이 없으면 아는 것도 없음
                if let Some(a) = answer {
                    let new = Account::new(a, account::now(), old.as_ref());
                    accounts.insert(tool, new);
                }
            }
            News::Listed(floor, opened, tool, all) => {
                let room = self.rooms.get_mut(&floor);
                if let Some(r) = room.filter(|r| r.opened == opened) {
                    r.company.learn(&tool, all);
                }
            }
            News::Asked(id, state) => {
                self.asking.remove(&id);
                self.change_tools(|t| {
                    if let Some(m) = t.models.iter_mut().find(|m| m.id == id) {
                        m.checked = Some(state);
                    }
                });
            }
            News::Opened(number, opened) => {
                if let Some(t) = self.terminal.as_mut().filter(|t| t.shown.number == number) {
                    match opened {
                        Ok(at) => {
                            t.shown.stage = Stage::Open;
                            t.at = Some(at);
                        }
                        Err(why) => t.shown.stage = Stage::Failed(why),
                    }
                }
            }
            News::Ended(number, address) => {
                let mine = |t: &&mut Terminal| {
                    let at = t.at.as_ref().map(|(_, a)| a);
                    t.shown.number == number && at == Some(&address)
                };
                if let Some(t) = self.terminal.as_mut().filter(mine) {
                    t.shown.stage = Stage::Ended;
                    let (tool, login) = (t.shown.tool.clone(), t.shown.login);
                    self.look_again(tool, login);
                }
            }
        }
    }

    fn tools_view(&self) -> ToolsView {
        let mut users = vec![];
        for f in &self.file.floors {
            let Some(room) = self.rooms.get(&f.id) else {
                continue;
            };
            users.extend(room.company.staff().map(|(e, p)| User {
                tool: e.tool.clone(),
                model: e.model.clone(),
                floor: f.number,
                look: e.look(),
                name: e.name.clone(),
                role: e.role.clone(),
                presence: p,
            }));
        }
        ToolsView {
            tools: self.tools.clone(),
            states: self.states.clone(),
            checking: self.checking.is_some(),
            accounts: self.accounts.clone(),
            reading: self.reading.keys().cloned().collect(),
            asking: self.asking.clone(),
            users,
            terminal: self.terminal.as_ref().map(|t| t.shown.clone()),
            unsaved: self.tools_unsaved.clone(),
        }
    }

    /// 도구실에서 연 터미널에 붙음. 끝난 뒤에도 마지막 화면을 볼 수 있음.
    pub fn tool_screen(
        &self,
        cols: u16,
        rows: u16,
    ) -> Option<impl Future<Output = Result<Attached, HerdrError>> + Send + 'static> {
        let (core, address) = self.terminal.as_ref()?.at.clone()?;
        Some(async move { core.attach(&address, cols, rows).await })
    }

    fn save(&mut self) {
        if let Err(e) = save_json(&self.root.join("building.json"), &self.file) {
            // 층 목록을 잃으면 다시 켤 때 회사가 안 보이므로 지금 층에 알림
            if let Some(id) = &self.file.last {
                self.broken.insert(id.clone(), e.to_string());
            }
        }
    }

    // ------------------------------------------------ 이벤트

    /// 기다리다 그만둬도 이벤트를 잃지 않음.
    pub async fn next(&mut self) -> Next {
        tokio::select! {
            Some((id, opened, e)) = self.rx.recv() => Next(What::Floor(id, opened, e)),
            Some(n) = self.news.1.recv() => Next(What::News(n)),
            _ = self.ticker.tick() => Next(What::Tick),
        }
    }

    pub async fn handle(&mut self, n: Next) {
        let (id, opened, event) = match n.0 {
            What::Floor(id, opened, event) => (id, opened, event),
            What::News(n) => return self.news(n),
            What::Tick => {
                self.look_in -= 1;
                if self.look_in == 0 {
                    self.look_in = LOOK;
                    self.closet.look();
                }
                let now = Instant::now();
                for r in self.rooms.values_mut() {
                    r.company.tick(now).await;
                }
                return;
            }
        };
        if let Event::Opened(started) = event {
            // 여는 사이에 문을 닫았으면 버림
            if self.opening.get(&id) == Some(&opened) {
                self.opening.remove(&id);
                self.open_room(&id, opened, started).await;
            }
            return;
        }
        let room = self.rooms.get_mut(&id).filter(|r| r.opened == opened);
        if let Some(r) = room {
            match event {
                Event::Core(e) => r.company.on_core(e).await,
                Event::Hook(i) => r.company.on_hook(i).await,
                Event::Opened(_) => {}
            }
        }
    }

    /// 어느 층의 이벤트든 하나 처리하고 돌아옴.
    pub async fn step(&mut self) {
        let n = self.next().await;
        self.handle(n).await;
    }

    // ------------------------------------------------ 보기

    pub fn view(&self) -> BuildingView {
        let floors = self.file.floors.iter().map(|f| {
            let counts = self.rooms.get(&f.id).map(|r| r.company.counts());
            let counts = counts.unwrap_or_default();
            let last = |all: &HashMap<FloorId, String>| all.get(&f.id).cloned().unwrap_or_default();
            let (name, theme) = match self.rooms.contains_key(&f.id) {
                true => (counts.name, counts.theme),
                false => (last(&self.names), last(&self.worn)),
            };
            FloorView {
                floor: f.clone(),
                name,
                theme,
                waiting: counts.waiting,
                working: counts.working,
                staff: counts.staff,
                broken: self.broken.get(&f.id).cloned(),
                opening: self.opening.contains_key(&f.id),
            }
        });
        let here = self.file.last.as_ref().and_then(|id| {
            let room = self.rooms.get(id)?;
            Some((id.clone(), room.company.view()))
        });
        BuildingView {
            floors: floors.collect(),
            at: self.file.last.clone(),
            here,
            tools: self.tools_view(),
            themes: self.closet.all().to_vec(),
            closet: self.root.join("themes"),
        }
    }

    /// 들어가 있는 층.
    pub fn at(&self) -> Option<&FloorId> {
        self.file.last.as_ref()
    }

    /// 들어가 있는 층의 직원만. 기다리는 동안 건물을 붙잡지 않게 따로 돌릴 것을 돌려줌.
    pub fn screen(
        &self,
        id: &EmployeeId,
        cols: u16,
        rows: u16,
    ) -> Option<impl Future<Output = Result<Attached, HerdrError>> + Send + 'static> {
        let room = self.rooms.get(self.file.last.as_ref()?)?;
        Some(room.company.screen(id, cols, rows))
    }
}

/// 같은 폴더면 같은 값이 되게 함. 대소문자, `..`, 링크를 풂.
fn same_form(p: &Path) -> PathBuf {
    let full = std::fs::canonicalize(p).or_else(|_| std::path::absolute(p));
    let text = full.as_deref().unwrap_or(p).to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    PathBuf::from(text.to_lowercase())
}

#[cfg(test)]
mod tests;
