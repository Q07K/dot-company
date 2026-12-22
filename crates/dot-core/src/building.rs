//! 건물. 층마다 herdr 세션, 훅 서버, 저장 폴더를 따로 두고 회사 하나씩 엶. 화면은 이것만 부름.

use crate::{
    company::{Company, Core, Order, Refused, View},
    employee::EmployeeId,
    herdr::{
        Attached, CoreEvent, HerdrError, Line, find_hc, pipe_for, start_session, stop_session,
        watch,
    },
    hooks::{HookServer, Incoming, Tokens},
    store::{CompanyFile, Store, StoreError, load_json, save_json},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloorView {
    pub floor: Floor,
    pub name: String,
    pub waiting: usize,
    pub working: usize,
    pub staff: usize,
    /// 열지 못한 까닭.
    pub broken: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildingView {
    pub floors: Vec<FloorView>,
    /// 들어가 있는 층. 열지 못한 층일 수도 있음.
    pub at: Option<FloorId>,
    /// 그 층의 속. 열지 못했으면 없음.
    pub here: Option<(FloorId, View)>,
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

enum Event {
    Core(CoreEvent),
    Hook(Incoming),
}

/// 다음에 처리할 일.
pub struct Next(Option<(FloorId, u64, Event)>);

struct Room {
    company: Company,
    /// 층을 열 때마다 새 번호. 닫기 전에 온 이벤트를 다시 연 층에 넣지 않게 함.
    opened: u64,
    pipes: [JoinHandle<()>; 2],
}

impl Drop for Room {
    fn drop(&mut self) {
        self.pipes.iter().for_each(JoinHandle::abort);
    }
}

pub struct Building {
    root: PathBuf,
    sessions: Arc<dyn Sessions>,
    file: BuildingFile,
    rooms: HashMap<FloorId, Room>,
    /// 열지 못한 층과 까닭.
    broken: HashMap<FloorId, String>,
    /// 문 닫거나 열지 못한 층의 이름.
    names: HashMap<FloorId, String>,
    opened: u64,
    tx: UnboundedSender<(FloorId, u64, Event)>,
    rx: UnboundedReceiver<(FloorId, u64, Event)>,
    ticker: Interval,
}

impl Building {
    pub async fn open(
        root: PathBuf,
        sessions: impl Sessions + 'static,
    ) -> Result<Building, StoreError> {
        std::fs::create_dir_all(&root)?;
        let path = root.join("building.json");
        let file: BuildingFile = load_json(&path)?.unwrap_or_default();
        if file.version != VERSION {
            return Err(StoreError::Broken { path });
        }
        let (tx, rx) = unbounded_channel();
        let mut ticker = interval(TICK);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut b = Building {
            root,
            sessions: Arc::new(sessions),
            file,
            rooms: HashMap::new(),
            broken: HashMap::new(),
            names: HashMap::new(),
            opened: 0,
            tx,
            rx,
            ticker,
        };
        // 세션을 켜는 데 시간이 걸려 층마다 한꺼번에 켬
        let mut starting = vec![];
        for f in &b.file.floors {
            if let Ok(c) = b.company_file(&f.id) {
                b.names.insert(f.id.clone(), c.name);
            }
            if !f.closed {
                let (sessions, id) = (b.sessions.clone(), f.id.clone());
                starting.push(tokio::spawn(async move {
                    let started = sessions.start(&id.session()).await;
                    (id, started)
                }));
            }
        }
        for s in starting {
            if let Ok((id, started)) = s.await {
                b.open_room(&id, started).await;
            }
        }
        if !b.file.last.as_ref().is_some_and(|l| b.is_open(l)) {
            b.file.last = b.any_open();
        }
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

    async fn start_room(&mut self, id: &FloorId) {
        let started = self.sessions.start(&id.session()).await;
        self.open_room(id, started).await;
    }

    async fn open_room(
        &mut self,
        id: &FloorId,
        started: Result<(Arc<dyn Core>, UnboundedReceiver<CoreEvent>), HerdrError>,
    ) {
        self.opened += 1;
        let made = match started {
            Ok((core, events)) => self
                .make_room(id, core, events)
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
        core: Arc<dyn Core>,
        events: UnboundedReceiver<CoreEvent>,
    ) -> Result<Room, StoreError> {
        let store = Store::open(self.dir(id))?;
        let port = store.load()?.hook_port;
        let tokens = Tokens::default();
        let (tx, hooks) = unbounded_channel();
        let server = HookServer::start(port, tokens.clone(), tx).await?;
        let company = Company::new(core, store, server, tokens)?;
        Ok(Room {
            company,
            opened: self.opened,
            pipes: [
                self.forward(id, events, Event::Core),
                self.forward(id, hooks, Event::Hook),
            ],
        })
    }

    fn forward<T: Send + 'static>(
        &self,
        id: &FloorId,
        mut from: UnboundedReceiver<T>,
        wrap: fn(T) -> Event,
    ) -> JoinHandle<()> {
        let (tx, id, opened) = (self.tx.clone(), id.clone(), self.opened);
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
            BuildingOrder::MoveIn { name, folder } => self.move_in(name, folder).await?,
            BuildingOrder::CloseDoor(id) => self.close_door(&id).await?,
            BuildingOrder::Reopen(id) => {
                let floor = self.file.floors.iter_mut().find(|f| f.id == id && f.closed);
                if let Some(f) = floor {
                    f.closed = false;
                    self.start_room(&id).await;
                    self.file.last = Some(id);
                    self.save();
                }
            }
            BuildingOrder::GoTo(id) => {
                if self.is_open(&id) {
                    if !self.rooms.contains_key(&id) {
                        self.start_room(&id).await;
                    }
                    self.file.last = Some(id);
                    self.save();
                }
            }
            BuildingOrder::On(id, o) => {
                if let Some(r) = self.rooms.get_mut(&id) {
                    r.company.order(o).await?;
                }
            }
        }
        Ok(())
    }

    async fn move_in(&mut self, name: String, folder: PathBuf) -> Result<(), Refused> {
        if !folder.is_dir() {
            return Err(Refused::FolderMissing);
        }
        let mine = same_form(&folder);
        for f in &self.file.floors {
            let Ok(c) = self.company_file(&f.id) else {
                continue;
            };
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
        self.start_room(&id).await;
        Ok(())
    }

    async fn close_door(&mut self, id: &FloorId) -> Result<(), Refused> {
        if !self.is_open(id) {
            return Ok(());
        }
        if let Some(room) = self.rooms.get_mut(id) {
            if room.company.is_busy() {
                return Err(Refused::SomeoneIsWorking);
            }
            room.company.close().await;
            self.names.insert(id.clone(), room.company.counts().name);
        }
        self.rooms.remove(id);
        self.broken.remove(id);
        // 끄지 못해도 직원은 이미 퇴근했음. 다시 열 때 그 세션을 그대로 씀
        let _ = self.sessions.stop(&id.session()).await;
        if let Some(f) = self.file.floors.iter_mut().find(|f| f.id == *id) {
            f.closed = true;
        }
        if self.file.last.as_ref() == Some(id) {
            self.file.last = self.any_open();
        }
        self.save();
        Ok(())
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
            Some(e) = self.rx.recv() => Next(Some(e)),
            _ = self.ticker.tick() => Next(None),
        }
    }

    pub async fn handle(&mut self, n: Next) {
        let Some((id, opened, event)) = n.0 else {
            let now = Instant::now();
            for r in self.rooms.values_mut() {
                r.company.tick(now).await;
            }
            return;
        };
        let room = self.rooms.get_mut(&id).filter(|r| r.opened == opened);
        if let Some(r) = room {
            match event {
                Event::Core(e) => r.company.on_core(e).await,
                Event::Hook(i) => r.company.on_hook(i).await,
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
            let name = match self.rooms.contains_key(&f.id) {
                true => counts.name,
                false => self.names.get(&f.id).cloned().unwrap_or_default(),
            };
            FloorView {
                floor: f.clone(),
                name,
                waiting: counts.waiting,
                working: counts.working,
                staff: counts.staff,
                broken: self.broken.get(&f.id).cloned(),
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
