//! 한 층, 곧 회사 하나의 규칙. 다른 층이 있다는 것을 모름.
//!
//! 터미널에 시키는 일은 뒤에서 돌리고 결과를 `tick`에서 받음. 느린 터미널 하나가 다른 것을 막지 않게 함.

use crate::{
    chat::{AWAY, Answered, Chat, Entry, Item, Seen},
    claude::{Change, Hook, HookCall},
    commands::{self, Command},
    employee::{Employee, EmployeeId, Former, Job, Profile, role_text},
    herdr::{Attached, CoreEvent, HerdrError, Line, Run, Sent, Status, Terminal},
    hooks::{Answer, AskId, HookServer, Incoming, Tokens},
    meeting::{self, Meeting, Person, is_meeting},
    report::{Reply, WorkReport},
    store::{CompanyFile, Store, StoreError},
    tools::{ToolId, Tools},
};
use std::{
    collections::{HashMap, VecDeque},
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{
    sync::{
        mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
        oneshot,
    },
    task::JoinSet,
};
use uuid::Uuid;

/// 출근하고 이만큼 상태 보고가 없으면 폴더를 믿는지 묻는 중일 수 있음.
const SILENCE: Duration = Duration::from_secs(10);
/// 결재를 기다린다는데 이만큼 결재 요청이 안 오면 도구 화면에서 답해야 함.
const NO_CARD: Duration = Duration::from_secs(1);
/// 회의에서 말하던 직원이 이만큼 쉬고 있으면 답 없이 멈춘 것임.
const STOPPED: Duration = Duration::from_secs(5);
/// 결재에 답한 뒤 상태가 바뀌지 않아도 밀린 글을 보내기까지.
const ANSWERED: Duration = Duration::from_secs(2);
const COLS: u16 = 120;
const ROWS: u16 = 40;

const PASSED: &str =
    "직원이 그 사이에 다른 일을 해서 전하지 않았어요. 보고를 다시 보고 보내 주세요";
const ENDED: &str = "직원이 말을 받기 전에 퇴근했어요";
const UNHEARD_NOTICE: &str = "Codex의 답을 채팅으로 받지 못했어요. 도구 화면에서 답을 볼 수 있어요. 채팅으로 받으려면 다시 출근시키고, Codex가 훅(hooks)을 물으면 확인한 뒤 신뢰해 주세요";
/// Codex가 대화의 제목을 지으려고 스스로 하는 말.
const TITLE_TALK: &str = "Generate a concise, single-line task title";
const FRESH_NOTICE: &str = "새 대화로 시작했어요";
const MOVED_NOTICE: &str =
    "도구나 모델이 바뀌어 다음 말부터는 새 대화예요. 직원은 앞의 대화를 기억하지 못해요";

// ---------------------------------------------------------------- 화면과 주고받는 것

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    EditCompany {
        name: String,
        notes: String,
    },
    /// 테마의 아이디. 비었으면 기본 테마.
    Wear(String),
    Hire {
        id: EmployeeId,
        profile: Profile,
    },
    /// 직원의 정보를 고침. 도구에는 다음 출근부터 알림.
    Edit {
        id: EmployeeId,
        profile: Profile,
    },
    /// 명부에서 뺌. 출근해 있으면 퇴근시킨 뒤에 뺌.
    Fire(EmployeeId),
    /// 직무를 더하거나, 이름이 같은 직무의 지시 글을 고침.
    SaveJob(Job),
    DropJob(String),
    ClockIn(EmployeeId),
    ClockOut(EmployeeId),
    /// 지난 대화를 잇지 않고 출근시킴.
    StartFresh(EmployeeId),
    /// 출근한 직원 모두에게 말함. `later`면 다음에 출근할 때도 알림.
    Announce {
        text: String,
        later: bool,
    },
    Say {
        to: EmployeeId,
        text: String,
    },
    Answer {
        to: EmployeeId,
        ask: AskId,
        answer: Answer,
    },
    /// 보고를 받음. 다음 일을 끝낼 때까지 기다리지 않음.
    TakeReport {
        from: EmployeeId,
        /// 사람이 본 보고. `Chat::turns`의 수.
        turn: u64,
        /// 직원에게 할 말. 없으면 아무 말도 가지 않음.
        reply: Option<Reply>,
    },
    OpenScreen(EmployeeId),
    CloseScreen(EmployeeId),
    /// 회의를 소집함. 퇴근한 사람은 출근시킴.
    Meet {
        topic: String,
        people: Vec<EmployeeId>,
        limit: usize,
    },
    /// 열린 회의에 하는 것.
    Chair(Chair),
    /// 보고서를 봄.
    ReadReport(u32),
    /// 보고서에 의견을 주고 더 논의하게 함.
    MeetAgain {
        number: u32,
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chair {
    Say(String),
    Pause,
    Resume,
    /// 지금까지 나온 말로 보고서를 받음.
    Conclude,
    /// 보고서 없이 끝냄.
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Presence {
    Out,
    Starting,
    Idle,
    Working {
        doing: Option<String>,
    },
    /// 결재나 답을 기다림.
    Waiting,
    Done,
    Trouble,
    Unknown,
}

impl Presence {
    /// 지금 끝내면 하던 일이나 답을 잃을 수 있는지.
    pub fn is_busy(&self) -> bool {
        use Presence::*;
        matches!(self, Starting | Working { .. } | Waiting | Unknown)
    }
}

/// 나를 기다리는 까닭.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    Approval,
    /// 도구 화면에서만 답할 수 있음.
    Question,
    Done,
    Trouble,
}

/// `asked`는 버튼으로 답할 수 있는 결재가 있는지.
fn waits(failed: bool, asked: bool, screen: ScreenWish, presence: &Presence) -> Option<Wait> {
    if asked && *presence == Presence::Waiting {
        return Some(Wait::Approval);
    }
    if let ScreenWish::Open {
        why: Why::FirstStart | Why::NoButtons,
    } = screen
    {
        return Some(Wait::Question);
    }
    match presence {
        _ if failed => Some(Wait::Trouble),
        Presence::Waiting => Some(Wait::Approval),
        Presence::Done => Some(Wait::Done),
        Presence::Trouble => Some(Wait::Trouble),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenWish {
    Closed,
    Open { why: Why },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// 사람이 엶. 사람이 닫을 때까지 둠.
    Asked,
    Command,
    FirstStart,
    NoButtons,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsent {
    /// 회사 안에서 겹치지 않음. 화면이 같은 글을 두 번 되돌리지 않게 함.
    pub number: u64,
    pub text: String,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Desk {
    pub employee: Employee,
    pub presence: Presence,
    pub chat: Arc<Chat>,
    /// 보냈지만 도구가 아직 받지 않은 말.
    pub pending: Vec<String>,
    pub screen: ScreenWish,
    /// 가지 못한 말. 오래된 것부터.
    pub unsent: Vec<Unsent>,
    pub needs_restart: bool,
    /// 출근하지 못한 까닭.
    pub failed: Option<String>,
    /// 나를 기다리기 시작한 때. 막 기다리기 시작했으면 아직 없음.
    pub since: Option<Instant>,
    /// 채팅에서 쓸 수 있는 명령. 자주 쓰는 것부터.
    pub commands: Arc<Vec<Command>>,
}

impl Desk {
    pub fn waits(&self) -> Option<Wait> {
        let asked = self.chat.open_ask().is_some();
        waits(self.failed.is_some(), asked, self.screen, &self.presence)
    }

    /// 직원이 들고 온 보고서와 앱이 본 것. 양식 없이 끝냈으면 None.
    pub fn report(&self) -> Option<(&WorkReport, &Seen)> {
        let brings = self.waits() == Some(Wait::Done);
        self.chat.report().filter(|_| brings)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreState {
    Connecting,
    Ready,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub name: String,
    pub folder: PathBuf,
    pub notes: String,
    pub desks: Vec<Desk>,
    pub jobs: Vec<Job>,
    /// 해고한 직원의 아이디. 다시 쓰지 않음.
    pub former: Vec<EmployeeId>,
    /// 나를 기다리는 직원과 회의 수.
    pub waiting: usize,
    pub core: CoreState,
    pub save_error: Option<String>,
    /// 오래된 것부터. 열린 회의는 많아야 하나.
    pub meetings: Vec<Arc<Meeting>>,
}

/// 들어가지 않은 층에서 보이는 것.
#[derive(Debug, Clone, Default)]
pub struct Counts {
    pub name: String,
    pub theme: String,
    pub waiting: usize,
    pub working: usize,
    pub staff: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("폴더를 찾을 수 없어요")]
    FolderMissing,
    #[error("다른 회사가 쓰는 폴더예요")]
    FolderInUse,
    #[error("이미 있는 아이디예요")]
    IdTaken,
    #[error("다른 회의가 아직 끝나지 않았어요")]
    MeetingOpen,
    #[error("회의가 끝난 뒤에 도구와 모델을 바꿀 수 있어요")]
    InMeeting,
    #[error("이 회의에 있던 직원이 지금은 없어요. 회의를 새로 소집해 주세요")]
    SomeoneLeft,
    #[error("일하는 중이거나 회의 중인 직원은 해고할 수 없어요")]
    StaffBusy,
    #[error("이 직무로 일하는 직원이 있어요")]
    JobInUse,
    #[error("일하고 있거나 상태를 알 수 없는 직원이 있어요. 먼저 퇴근시켜 주세요")]
    SomeoneIsWorking,
    #[error("http://로 시작하고 비밀번호나 키가 없는 주소만 쓸 수 있어요")]
    BadAddress,
    #[error("이 도구나 모델을 쓰는 직원이 있어요")]
    ToolInUse,
    #[error("herdr-core와 이어지지 않았어요")]
    CoreMissing,
    #[error("테마를 저장하지 못했어요")]
    ThemeNotSaved,
}

// ---------------------------------------------------------------- core

/// herdr-core에 시키는 일. 시험에서 바꿔 끼움.
#[async_trait::async_trait]
pub trait Core: Send + Sync {
    async fn run(&self, run: Run) -> Result<String, HerdrError>;
    async fn send(&self, name: &str, text: &str) -> Result<Sent, HerdrError>;
    /// 엔터 한 번.
    async fn enter(&self, name: &str) -> Result<(), HerdrError>;
    async fn read(&self, name: &str) -> Result<String, HerdrError>;
    async fn kill(&self, name: &str) -> Result<(), HerdrError>;
    async fn remove(&self, name: &str) -> Result<(), HerdrError>;
    async fn attach(&self, name: &str, cols: u16, rows: u16) -> Result<Attached, HerdrError>;
}

#[async_trait::async_trait]
impl Core for Line {
    async fn run(&self, run: Run) -> Result<String, HerdrError> {
        self.get().await?.run(run).await
    }
    async fn send(&self, name: &str, text: &str) -> Result<Sent, HerdrError> {
        self.get().await?.send(name, text).await
    }
    async fn enter(&self, name: &str) -> Result<(), HerdrError> {
        self.get().await?.enter(name).await
    }
    async fn read(&self, name: &str) -> Result<String, HerdrError> {
        self.get().await?.read(name).await
    }
    async fn kill(&self, name: &str) -> Result<(), HerdrError> {
        self.get().await?.kill(name).await
    }
    async fn remove(&self, name: &str) -> Result<(), HerdrError> {
        self.get().await?.remove(name).await
    }
    async fn attach(&self, name: &str, cols: u16, rows: u16) -> Result<Attached, HerdrError> {
        self.get().await?.attach(name, cols, rows).await
    }
}

/// 뒤에서 돌린 일의 결과.
enum Signal {
    NotStarted {
        who: EmployeeId,
        why: String,
    },
    /// `failed`가 있으면 가지 않은 것임.
    Sent {
        who: EmployeeId,
        text: String,
        failed: Option<String>,
    },
    NotKilled {
        who: EmployeeId,
        why: String,
    },
}

// ---------------------------------------------------------------- 자리

/// 살아 있는 터미널.
struct Live {
    /// 아직 이벤트가 오지 않았으면 None.
    address: Option<String>,
    since: Instant,
    /// 상태를 한 번이라도 말했는지.
    reported: bool,
    status: Option<Status>,
    /// 기다리기 시작한 때. 도구 화면을 연 뒤에는 None.
    blocked: Option<Instant>,
    /// 처음 여는 화면을 이미 열어 봤는지.
    looked: bool,
    leaving: bool,
    /// 말을 보냈는지, 훅이 하나라도 왔는지.
    told: bool,
    heard: bool,
}

impl Live {
    fn new(address: Option<String>, now: Instant) -> Self {
        Self {
            address,
            since: now,
            reported: false,
            status: None,
            blocked: None,
            looked: false,
            leaving: false,
            told: false,
            heard: false,
        }
    }

    fn is_blocked(&self) -> bool {
        self.status.as_ref().is_some_and(|s| s.state == "blocked")
    }
}

struct Seat {
    tool: ToolId,
    /// 도구가 스스로 하는 대화. 직원의 말이 아님.
    stray: Option<Uuid>,
    /// 화면에 준 것과 나눠 가짐. 바뀔 때만 복사됨.
    chat: Arc<Chat>,
    live: Option<Live>,
    screen: ScreenWish,
    pending: Vec<String>,
    unsent: Vec<Unsent>,
    needs_restart: bool,
    failed: Option<String>,
    /// 답을 기다리는 결재와 그것이 온 때.
    replies: HashMap<AskId, (Instant, oneshot::Sender<Answer>)>,
    waiting: Option<(Wait, Instant)>,
    /// 차례를 기다리는 말. 한 직원에게는 하나씩 보냄.
    outbox: VecDeque<String>,
    /// 방금 결재에 답함. 묻던 화면이 닫힐 때까지 글을 보내지 않음.
    answered: Option<Instant>,
    sending: Option<String>,
    /// 마지막으로 받은 말이 회의 차례임. 끝나도 나에게 보고하러 오지 않음.
    met: bool,
    /// 지금의 "다 했음"을 사람이 이미 봤음. 도구가 다시 일한다고 할 때까지 남음.
    taken: bool,
    /// 퇴근하면 명부에서 뺌.
    firing: bool,
}

impl Seat {
    fn new(chat: Chat, tool: ToolId) -> Self {
        Self {
            tool,
            stray: None,
            chat: Arc::new(chat),
            live: None,
            screen: ScreenWish::Closed,
            pending: vec![],
            unsent: vec![],
            needs_restart: false,
            failed: None,
            replies: HashMap::new(),
            waiting: None,
            outbox: VecDeque::new(),
            answered: None,
            sending: None,
            met: false,
            taken: false,
            firing: false,
        }
    }

    /// 사람이 연 화면은 건드리지 않음.
    fn open(&mut self, why: Why) {
        if self.screen != (ScreenWish::Open { why: Why::Asked }) {
            self.screen = ScreenWish::Open { why };
        }
    }

    fn close(&mut self, why: Why) {
        if self.screen == (ScreenWish::Open { why }) {
            self.screen = ScreenWish::Closed;
        }
    }

    /// 도구가 끝내 받지 않은 말을 돌려줌. 보내는 중인 말과 그 뒤의 말은 보내기가 실패하며 따로 돌아옴.
    fn end(&mut self) -> Vec<String> {
        self.live = None;
        self.screen = ScreenWish::Closed;
        self.needs_restart = false;
        let queued = self.sending.iter().chain(&self.outbox);
        let queued = queued.filter(|t| !is_command(t) && !is_meeting(t)).count();
        let taken = self.pending.len().saturating_sub(queued);
        let mut left: Vec<_> = self.pending.drain(..taken).collect();
        if self.sending.is_none() {
            left.extend(self.outbox.drain(..));
        }
        left
    }

    fn presence(&self, core: CoreState) -> Presence {
        if self.failed.is_some() {
            return Presence::Trouble;
        }
        let Some(live) = &self.live else {
            return Presence::Out;
        };
        if core != CoreState::Ready {
            return Presence::Unknown;
        }
        if !self.replies.is_empty() {
            return Presence::Waiting;
        }
        let Some(status) = &live.status else {
            return if live.reported || (live.looked && !self.tool.answers()) {
                Presence::Unknown
            } else {
                Presence::Starting
            };
        };
        match status.state.as_str() {
            // Codex는 일을 마쳐도 쉰다고만 함. 받지 않은 보고서가 있으면 마친 것임
            "idle" | "done" if self.chat.report().is_some() => Presence::Done,
            "idle" => Presence::Idle,
            "working" => Presence::Working {
                doing: self.doing(),
            },
            "blocked" => Presence::Waiting,
            "done" if self.met || self.taken => Presence::Idle,
            "done" => Presence::Done,
            "error" => Presence::Trouble,
            _ => Presence::Unknown,
        }
    }

    fn is_busy(&self, core: CoreState) -> bool {
        self.presence(core).is_busy() || self.sending.is_some()
    }

    fn waits(&self, core: CoreState) -> Option<Wait> {
        let asked = !self.replies.is_empty();
        let presence = self.presence(core);
        waits(self.failed.is_some(), asked, self.screen, &presence)
    }

    fn since(&self, core: CoreState) -> Option<Instant> {
        let wait = self.waits(core)?;
        let asked = self.replies.values().map(|(at, _)| *at).min();
        if wait == Wait::Approval && asked.is_some() {
            return asked;
        }
        self.waiting.filter(|(w, _)| *w == wait).map(|(_, at)| at)
    }

    /// 상태를 말하기 전에는 폴더를 믿을지 묻는 화면일 수 있음. 글과 엔터가 그 답이 되면 안 됨.
    /// 상태를 말하지 않는 도구에는 화면을 보여 준 뒤에 보냄.
    fn can_hear(&self) -> bool {
        let ready = |l: &Live| l.reported || (l.looked && !self.tool.answers());
        self.live.as_ref().is_none_or(ready)
    }

    /// 도구가 스스로 하는 대화의 훅인지.
    fn is_stray(&mut self, call: &HookCall) -> bool {
        if let Hook::Prompt { text } = &call.hook
            && self.tool == ToolId::Codex
            && text.starts_with(TITLE_TALK)
        {
            self.stray = Some(call.session);
        }
        self.stray == Some(call.session)
    }

    fn doing(&self) -> Option<String> {
        let Some(Item::Did { steps }) = self.chat.items.last() else {
            return None;
        };
        let step = steps.iter().rev().find(|s| !s.done)?;
        Some(format!("{} {}", step.tool, step.target).trim().into())
    }

    fn set_status(&mut self, status: Option<Status>, now: Instant) {
        let Some(live) = &mut self.live else { return };
        let was_blocked = live.is_blocked();
        self.taken &= status.as_ref().is_none_or(|s| s.state == "done");
        live.reported |= status.is_some();
        live.status = status;
        self.answered = None;
        let blocked = live.is_blocked();
        if live.reported {
            self.close(Why::FirstStart);
        }
        if was_blocked && !blocked {
            self.close(Why::NoButtons);
        }
        if let Some(live) = &mut self.live
            && blocked != was_blocked
        {
            live.blocked = blocked.then_some(now);
        }
    }
}

// ---------------------------------------------------------------- 회사

pub struct Company {
    core: Arc<dyn Core>,
    state: CoreState,
    store: Store,
    file: CompanyFile,
    tools: Arc<Tools>,
    /// 도구마다 채팅에서 쓸 수 있는 명령.
    commands: HashMap<ToolId, Arc<Vec<Command>>>,
    hooks: HookServer,
    tokens: Tokens,
    seats: HashMap<EmployeeId, Seat>,
    /// 앱을 켜고 첫 목록을 받았는지.
    met: bool,
    now: Instant,
    save_error: Option<String>,
    meetings: Vec<Arc<Meeting>>,
    next_meeting: u32,
    /// 회의에서 말하던 사람이 답 없이 멈춘 때.
    quiet: Option<Instant>,
    tx: UnboundedSender<Signal>,
    rx: UnboundedReceiver<Signal>,
}

impl Company {
    /// `hooks`는 저장된 `hook_port`로 먼저 연 서버임.
    pub fn new(
        core: Arc<dyn Core>,
        store: Store,
        hooks: HookServer,
        tokens: Tokens,
    ) -> Result<Company, StoreError> {
        let file = store.load()?;
        let (mut meetings, next_meeting) = store.meetings()?;
        for m in &mut meetings {
            m.trouble("앱을 껐다 켰어요".into());
        }
        let (tx, rx) = unbounded_channel();
        let mut c = Company {
            core,
            state: CoreState::Connecting,
            store,
            file,
            tools: Arc::default(),
            commands: [ToolId::Claude, ToolId::Codex]
                .map(|t| (t.clone(), Arc::new(commands::known(&t))))
                .into(),
            hooks,
            tokens,
            seats: HashMap::new(),
            met: false,
            now: Instant::now(),
            save_error: None,
            meetings: meetings.into_iter().map(Arc::new).collect(),
            next_meeting,
            quiet: None,
            tx,
            rx,
        };
        if c.file.hook_port != Some(c.hooks.port) {
            c.file.hook_port = Some(c.hooks.port);
            c.store.save(&c.file)?;
        }
        for e in c.file.employees.clone() {
            let mut chat = Chat::default();
            let entries = c.store.entries(&e.id)?;
            entries.iter().for_each(|x| chat.apply(x));
            let mut seat = Seat::new(chat, e.tool.clone());
            let last = entries.iter().rev().find_map(|x| match x {
                Entry::Hook(Hook::Prompt { text }) => Some(text),
                _ => None,
            });
            seat.met = last.is_some_and(|t| is_meeting(t));
            seat.taken = seat.chat.is_taken();
            c.seats.insert(e.id.clone(), seat);
            c.keep_token(&e);
            // 답을 돌려줄 연결이 앱과 함께 끊겼음
            while let Some(ask) = c.seats[&e.id].chat.open_ask() {
                c.record(&e.id, answered(ask, Answered::Elsewhere));
            }
        }
        Ok(c)
    }

    /// 도구실이 바뀌면 알려 줌. 다음 출근부터 씀.
    pub fn equip(&mut self, tools: Arc<Tools>) {
        self.tools = tools;
    }

    /// 이 회사의 폴더에서 쓸 수 있는 명령을 알려 줌.
    pub fn learn(&mut self, tool: &ToolId, all: Vec<Command>) {
        self.commands.insert(tool.clone(), Arc::new(all));
    }

    /// 이 도구의 직원이 폴더를 믿을지 묻는 단계를 지나 일하고 있는지.
    pub fn is_at_work(&self, tool: &ToolId) -> bool {
        self.staff().any(|(e, p)| {
            let past = matches!(
                p,
                Presence::Idle | Presence::Working { .. } | Presence::Done
            );
            e.tool == *tool && past
        })
    }

    pub fn folder(&self) -> &Path {
        &self.file.folder
    }

    pub async fn order(&mut self, o: Order) -> Result<(), Refused> {
        match o {
            Order::EditCompany { name, notes } => {
                self.file.name = name;
                self.file.notes = notes;
                self.save();
            }
            Order::Wear(theme) => {
                self.file.theme = theme;
                self.save();
            }
            Order::Hire { id, profile } => {
                let gone = self.file.former.iter().any(|f| f.id == id);
                if gone || self.seats.contains_key(&id) {
                    return Err(Refused::IdTaken);
                }
                self.file.add_job(&profile.role);
                let mut e = Employee::new(id.clone(), String::new(), String::new());
                e.set(profile);
                e.move_on();
                self.keep_token(&e);
                let seat = Seat::new(Chat::default(), e.tool.clone());
                self.file.employees.push(e);
                self.seats.insert(id, seat);
                self.save();
            }
            Order::Edit { id, profile } => self.edit(&id, profile)?,
            Order::Fire(id) => self.fire(&id)?,
            Order::SaveJob(job) => {
                self.file.add_job(&job.name);
                let mut jobs = self.file.jobs.iter_mut();
                if let Some(j) = jobs.find(|j| j.name == job.name) {
                    *j = job;
                }
                self.save();
            }
            Order::DropJob(name) => {
                if self.file.employees.iter().any(|e| e.role == name) {
                    return Err(Refused::JobInUse);
                }
                self.file.jobs.retain(|j| j.name != name);
                self.save();
            }
            Order::ClockIn(id) => self.clock_in(&id)?,
            Order::StartFresh(id) => {
                self.can_clock_in()?;
                if self.seats.get(&id).is_none_or(|s| s.live.is_some()) {
                    return Ok(());
                }
                self.change(&id, Employee::start_over);
                let text = FRESH_NOTICE.into();
                self.record(&id, Entry::Notice { text });
                self.with_meeting(|m| m.forget(&id));
                self.clock_in(&id)?;
            }
            Order::ClockOut(id) => self.clock_out(&id),
            Order::Announce { text, later } => self.announce(text.trim(), later),
            Order::Say { to, text } => self.say(&to, text),
            Order::Meet {
                topic,
                people,
                limit,
            } => self.meet(topic, &people, limit)?,
            Order::Chair(c) => self.chair(c)?,
            Order::ReadReport(number) => self.with_number(number, |m| m.read = true),
            Order::MeetAgain { number, text } => self.meet_again(number, text)?,
            Order::Answer { to, ask, answer } => self.answer(&to, ask, answer),
            Order::TakeReport { from, turn, reply } => self.take_report(&from, turn, reply),
            Order::OpenScreen(id) => {
                if let Some(s) = self.seats.get_mut(&id).filter(|s| s.live.is_some()) {
                    s.screen = ScreenWish::Open { why: Why::Asked };
                }
            }
            Order::CloseScreen(id) => {
                if let Some(s) = self.seats.get_mut(&id) {
                    s.screen = ScreenWish::Closed;
                }
            }
        }
        Ok(())
    }

    // ------------------------------------------------ 인사

    fn in_meeting(&self, id: &EmployeeId) -> bool {
        self.meetings.iter().any(|m| m.is_open() && m.has(id))
    }

    fn edit(&mut self, id: &EmployeeId, profile: Profile) -> Result<(), Refused> {
        let Some(e) = self.file.employees.iter().find(|e| e.id == *id) else {
            return Ok(());
        };
        let moves = !e.profile().work().same_talk(&profile.work());
        if moves && self.in_meeting(id) {
            return Err(Refused::InMeeting);
        }
        self.file.add_job(&profile.role);
        self.change(id, |e| e.set(profile));
        self.move_on(id);
        Ok(())
    }

    /// 퇴근해 있으면 바꾼 도구, 모델, 사고 수준으로 넘어감.
    fn move_on(&mut self, id: &EmployeeId) {
        // 앱을 막 켰으면 퇴근한 것처럼 보여도 옛 도구로 일하는 중일 수 있음
        if !self.met || self.seats.get(id).is_none_or(|s| s.live.is_some()) {
            return;
        }
        let mut forgets = false;
        self.change(id, |e| {
            let moves = e.next.as_ref().is_some_and(|w| !w.same_talk(&e.work()));
            forgets = moves && e.has_talked;
            e.move_on();
        });
        let tool = self.file.employees.iter().find(|e| e.id == *id);
        let tool = tool.map(|e| e.tool.clone());
        if let (Some(seat), Some(tool)) = (self.seats.get_mut(id), tool) {
            seat.tool = tool;
        }
        if forgets {
            let text = MOVED_NOTICE.into();
            self.record(id, Entry::Notice { text });
            self.with_meeting(|m| m.forget(id));
        }
    }

    fn fire(&mut self, id: &EmployeeId) -> Result<(), Refused> {
        // 첫 목록을 받기 전에는 퇴근한 것처럼 보여도 터미널이 남아 있을 수 있음
        if !self.met {
            return Err(Refused::CoreMissing);
        }
        let meets = self.in_meeting(id);
        let Some(seat) = self.seats.get_mut(id) else {
            return Ok(());
        };
        if meets || seat.is_busy(self.state) {
            return Err(Refused::StaffBusy);
        }
        seat.firing = true;
        if seat.live.is_some() {
            self.clock_out(id);
        } else {
            self.let_go(id);
        }
        Ok(())
    }

    /// 퇴근한 직원을 명부에서 뺌.
    fn let_go(&mut self, id: &EmployeeId) {
        // 퇴근하는 사이에 회의에 불렸으면 해고하지 않음
        if self.in_meeting(id) {
            if let Some(seat) = self.seats.get_mut(id) {
                seat.firing = false;
            }
            return;
        }
        let Some(at) = self.file.employees.iter().position(|e| e.id == *id) else {
            return;
        };
        let Employee { id, name, .. } = self.file.employees.remove(at);
        self.seats.remove(&id);
        let mut tokens = self.tokens.write().unwrap_or_else(|e| e.into_inner());
        tokens.remove(&id);
        drop(tokens);
        self.file.former.push(Former {
            id: id.clone(),
            name,
        });
        self.save();
        if self.save_error.is_none() {
            let done = self.store.remove_desk(&id);
            self.saved(done);
        }
    }

    // ------------------------------------------------ 출근과 퇴근

    fn can_clock_in(&self) -> Result<(), Refused> {
        if self.state != CoreState::Ready {
            return Err(Refused::CoreMissing);
        }
        if !self.file.folder.is_dir() {
            return Err(Refused::FolderMissing);
        }
        Ok(())
    }

    fn clock_in(&mut self, id: &EmployeeId) -> Result<(), Refused> {
        self.can_clock_in()?;
        if self.seats.get(id).is_none_or(|s| s.live.is_some()) {
            return Ok(());
        }
        self.move_on(id);
        let port = self.hooks.port;
        self.change(id, |e| e.hook_port = Some(port));
        let Some(e) = self.file.employees.iter().find(|e| e.id == *id) else {
            return Ok(());
        };
        let Some(seat) = self.seats.get_mut(id) else {
            return Ok(());
        };
        seat.failed = None;
        let dir = self.store.hook_dir(id);
        let job = self.file.jobs.iter().find(|j| j.name == e.role);
        let role = role_text(e, job.map_or("", |j| &j.text), &self.file.notes);
        let how = self.tools.launch(e, &role, &dir, self.hooks.port);
        let how = match how {
            Ok(h) => h,
            Err(why) => {
                seat.failed = Some(why);
                return Ok(());
            }
        };
        seat.live = Some(Live::new(None, self.now));
        let run = Run {
            argv: how.argv,
            env: how.env,
            name: id.terminal_name(),
            cwd: self.file.folder.clone(),
            labels: [("dot".to_string(), id.to_string())].into(),
            cols: COLS,
            rows: ROWS,
        };
        let (core, tx, who) = (self.core.clone(), self.tx.clone(), id.clone());
        tokio::spawn(async move {
            if let Err(e) = core.run(run).await {
                let why = e.to_string();
                let _ = tx.send(Signal::NotStarted { who, why });
            }
        });
        Ok(())
    }

    fn clock_out(&mut self, id: &EmployeeId) {
        let Some(seat) = self.seats.get_mut(id) else {
            return;
        };
        let Some(live) = &mut seat.live else {
            // 출근하지 못한 까닭을 치움
            seat.failed = None;
            return;
        };
        live.leaving = true;
        let (core, tx, who) = (self.core.clone(), self.tx.clone(), id.clone());
        tokio::spawn(async move {
            if let Err(e) = core.kill(&who.terminal_name()).await {
                let why = e.to_string();
                let _ = tx.send(Signal::NotKilled { who, why });
            }
        });
    }

    /// 모두 퇴근시키고 끝날 때까지 기다리는 일. 다른 층을 붙잡지 않게 따로 돌릴 것을 돌려줌.
    pub fn close(&self) -> impl Future<Output = ()> + Send + use<> {
        let here = self.seats.iter().filter(|(_, s)| s.live.is_some());
        let names: Vec<_> = here.map(|(id, _)| id.terminal_name()).collect();
        let core = self.core.clone();
        async move {
            let mut all = JoinSet::new();
            for name in names {
                let core = core.clone();
                // 이미 끝났으면 오류가 오지만 바라던 상태임
                all.spawn(async move { core.kill(&name).await });
            }
            while all.join_next().await.is_some() {}
        }
    }

    /// 지금 닫으면 하던 일이나 답을 잃는 직원이 있는지.
    pub fn is_busy(&self) -> bool {
        self.seats.values().any(|s| s.is_busy(self.state))
    }

    // ------------------------------------------------ 회의

    fn meet(&mut self, topic: String, ids: &[EmployeeId], limit: usize) -> Result<(), Refused> {
        let staff = self.file.employees.iter();
        let people: Vec<_> = staff
            // 답을 받을 길이 없는 도구는 차례가 끝난 것을 알 수 없음
            .filter(|e| ids.contains(&e.id) && e.tool.answers())
            .map(|e| Person::new(e.id.clone(), e.name.clone(), e.role.clone()))
            .collect();
        if topic.trim().is_empty() || !(2..=meeting::SEATS).contains(&people.len()) {
            return Ok(());
        }
        if self.meetings.iter().any(|m| m.is_open()) {
            return Err(Refused::MeetingOpen);
        }
        self.can_clock_in()?;
        let m = Meeting::new(self.next_meeting, topic.trim().into(), people, limit);
        self.next_meeting += 1;
        let done = self.store.save_meeting(&m);
        self.saved(done);
        self.meetings.push(Arc::new(m));
        self.gather()
    }

    /// 자리에 없는 사람을 출근시키고 다음 차례를 줌.
    fn gather(&mut self) -> Result<(), Refused> {
        let open = self.meetings.iter().find(|m| m.is_open());
        let ids = open.map(|m| m.people.iter().map(|p| p.id.clone()).collect::<Vec<_>>());
        for id in ids.unwrap_or_default() {
            self.clock_in(&id)?;
        }
        self.advance();
        Ok(())
    }

    fn chair(&mut self, c: Chair) -> Result<(), Refused> {
        match c {
            Chair::Say(text) => self.with_meeting(|m| m.say(text)),
            Chair::Pause => self.with_meeting(Meeting::pause),
            Chair::Resume => {
                self.can_clock_in()?;
                self.with_meeting(Meeting::resume);
                return self.gather();
            }
            Chair::Conclude => {
                self.can_clock_in()?;
                self.with_meeting(Meeting::conclude);
                return self.gather();
            }
            Chair::End => {
                self.with_meeting(Meeting::end);
                self.drop_turn();
            }
        }
        Ok(())
    }

    fn meet_again(&mut self, number: u32, text: String) -> Result<(), Refused> {
        if self.meetings.iter().any(|m| m.is_open()) {
            return Err(Refused::MeetingOpen);
        }
        let m = self.meetings.iter().find(|m| m.number == number);
        if m.is_some_and(|m| m.people.iter().any(|p| !self.seats.contains_key(&p.id))) {
            return Err(Refused::SomeoneLeft);
        }
        self.can_clock_in()?;
        self.with_number(number, |m| m.again(text));
        self.gather()
    }

    fn with_meeting(&mut self, f: impl FnOnce(&mut Meeting)) {
        if let Some(number) = self.meetings.iter().find(|m| m.is_open()).map(|m| m.number) {
            self.with_number(number, f);
        }
    }

    fn with_number(&mut self, number: u32, f: impl FnOnce(&mut Meeting)) {
        let Some(m) = self.meetings.iter_mut().find(|m| m.number == number) else {
            return;
        };
        let before = m.clone();
        f(Arc::make_mut(m));
        if *m != before {
            let done = self.store.save_meeting(m);
            self.saved(done);
        }
    }

    fn advance(&mut self) {
        let mut turn = None;
        self.with_meeting(|m| turn = m.give());
        let Some((to, text)) = turn else { return };
        self.quiet = None;
        match self.seats.get_mut(&to).filter(|s| s.live.is_some()) {
            Some(seat) => {
                seat.outbox.push_back(text);
                self.send_next(&to);
            }
            None => self.stuck(&to, "직원이 출근하지 않았어요"),
        }
    }

    /// 아직 보내지 않은 차례를 거둠.
    fn drop_turn(&mut self) {
        for seat in self.seats.values_mut() {
            seat.outbox.retain(|t| !is_meeting(t));
        }
    }

    fn stuck(&mut self, id: &EmployeeId, why: &str) {
        self.with_meeting(|m| {
            if m.speaker() == Some(id) {
                m.trouble(format!("{} {why}", m.name(Some(id))));
            }
        });
        self.drop_turn();
    }

    /// 말하던 사람이 나갔거나 답 없이 멈췄는지 봄.
    fn watch_meeting(&mut self) {
        let open = self.meetings.iter().find(|m| m.is_open());
        let Some((id, busy)) = open.and_then(|m| Some((m.speaker()?.clone(), m.busy().is_some())))
        else {
            return;
        };
        let live = self.seats.get(&id).and_then(|s| s.live.as_ref());
        let Some(live) = live else {
            return self.stuck(&id, "직원이 퇴근했어요");
        };
        let state = live.status.as_ref().map(|s| s.state.as_str());
        if !busy || !matches!(state, Some("idle" | "done")) {
            self.quiet = None;
        } else if self.now >= *self.quiet.get_or_insert(self.now) + STOPPED {
            self.quiet = None;
            self.stuck(&id, "직원이 말하다 멈췄어요");
        }
    }

    // ------------------------------------------------ 말과 답

    fn announce(&mut self, text: &str, later: bool) {
        if text.is_empty() {
            return;
        }
        if later {
            let notes = self.file.notes.trim_end();
            let gap = if notes.is_empty() { "" } else { "\n" };
            self.file.notes = format!("{notes}{gap}{text}");
            self.save();
        }
        let here = self.seats.iter().filter(|(_, s)| s.live.is_some());
        let here: Vec<_> = here.map(|(id, _)| id.clone()).collect();
        for id in here {
            self.say(&id, format!("[전체 공지] {text}"));
        }
    }

    fn take_report(&mut self, id: &EmployeeId, turn: u64, reply: Option<Reply>) {
        let state = self.state;
        let Some(seat) = self.seats.get_mut(id) else {
            return;
        };
        let text = reply.map(|r| r.text());
        if seat.presence(state) != Presence::Done || seat.chat.turns() != turn {
            if let Some(text) = text {
                self.not_sent(id, text, PASSED.into());
            }
            return;
        }
        seat.taken = true;
        self.record(id, Entry::Taken);
        if let Some(text) = text {
            self.say(id, text);
        }
    }

    fn say(&mut self, id: &EmployeeId, text: String) {
        let Some(seat) = self.seats.get_mut(id) else {
            return;
        };
        if text.trim().is_empty() {
            return;
        }
        if seat.live.is_none() {
            return self.not_sent(id, text, "아직 출근하지 않았어요".into());
        }
        if is_command(&text) {
            self.record(id, Entry::Command { text: text.clone() });
        } else {
            seat.pending.push(text.clone());
        }
        if let Some(seat) = self.seats.get_mut(id) {
            seat.outbox.push_back(text);
        }
        self.send_next(id);
    }

    fn send_next(&mut self, id: &EmployeeId) {
        let Some(seat) = self.seats.get_mut(id).filter(|s| s.sending.is_none()) else {
            return;
        };
        if !seat.can_hear() {
            return;
        }
        // 결재를 기다리는 동안에는 글과 엔터가 허용이나 거절이 될 수 있음. 답한 뒤 상태가 바뀌면 보냄
        if !seat.replies.is_empty()
            || seat.answered.is_some()
            || seat.live.as_ref().is_some_and(Live::is_blocked)
        {
            return;
        }
        let Some(text) = seat.outbox.pop_front() else {
            return;
        };
        if is_command(&text) {
            let all = self.commands.get(&seat.tool);
            let known = all.and_then(|all| commands::named(all, &text));
            if known.is_none_or(|c| c.screen) {
                seat.open(Why::Command);
            }
        }
        seat.sending = Some(text.clone());
        let codex = seat.tool == ToolId::Codex;
        let (core, tx, who) = (self.core.clone(), self.tx.clone(), id.clone());
        tokio::spawn(async move {
            let failed = match core.send(&who.terminal_name(), &text).await {
                // 고르는 화면이 열리는 명령은 일을 시작하지 않음
                Ok(s) if s.started || is_command(&text) => None,
                // Codex는 긴 글을 입력 칸에 두고 시작하지 않을 때가 있음.
                // 쉬고 있지 않으면 엔터가 다른 물음의 답이 될 수 있어 누르지 않음
                Ok(s) if codex && s.idle => {
                    let done = core.enter(&who.terminal_name()).await;
                    done.err().map(|e| e.to_string())
                }
                Ok(_) => Some("직원이 말을 받지 않았어요. 도구 화면을 확인해 주세요".into()),
                Err(e) => Some(e.to_string()),
            };
            let _ = tx.send(Signal::Sent { who, text, failed });
        });
    }

    fn not_sent(&mut self, id: &EmployeeId, text: String, why: String) {
        // 층을 닫았다 다시 열어도 화면이 이미 되돌린 번호와 겹치지 않게 함
        static COUNT: AtomicU64 = AtomicU64::new(1);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        if is_meeting(&text) {
            return self.stuck(id, &format!("직원에게 차례가 가지 않았어요. {why}"));
        }
        let Some(seat) = self.seats.get_mut(id) else {
            return;
        };
        if let Some(at) = seat.pending.iter().position(|p| *p == text) {
            seat.pending.remove(at);
        }
        seat.unsent.push(Unsent { number, text, why });
    }

    fn give_back(&mut self, id: &EmployeeId, left: Vec<String>) {
        for text in left {
            self.not_sent(id, text, ENDED.into());
        }
    }

    fn answer(&mut self, id: &EmployeeId, ask: AskId, answer: Answer) {
        let now = self.now;
        let Some(seat) = self.seats.get_mut(id) else {
            return;
        };
        let Some((_, reply)) = seat.replies.remove(&ask) else {
            return;
        };
        if let Some(live) = &mut seat.live
            && live.is_blocked()
        {
            live.blocked = Some(now);
        }
        seat.answered = Some(now);
        let how = match &answer {
            Answer::Allow => Answered::Allowed,
            Answer::Deny { message } => Answered::Denied {
                message: message.clone(),
            },
        };
        let how = match reply.send(answer) {
            Ok(()) => how,
            Err(_) => Answered::Elsewhere,
        };
        self.record(id, answered(ask, how));
    }

    // ------------------------------------------------ 이벤트

    pub async fn on_core(&mut self, e: CoreEvent) {
        match e {
            CoreEvent::Lost => self.state = CoreState::Missing,
            CoreEvent::Snapshot(list) => {
                self.state = CoreState::Ready;
                let ids: Vec<_> = self.seats.keys().cloned().collect();
                for id in ids {
                    let name = id.terminal_name();
                    let found = list
                        .iter()
                        .find(|t| t.live && t.name.as_deref() == Some(&name));
                    match found {
                        Some(t) => self.seated(&id, t),
                        // 주소가 없으면 막 출근하는 중임
                        None => {
                            if let Some(s) = self.seats.get_mut(&id)
                                && s.live.as_ref().is_some_and(|l| l.address.is_some())
                            {
                                let left = s.end();
                                self.give_back(&id, left);
                            }
                        }
                    }
                }
                self.met = true;
            }
            CoreEvent::Started(t) => {
                let id = self
                    .seats
                    .keys()
                    .find(|id| t.name.as_deref() == Some(&id.terminal_name()));
                if let Some(id) = id.cloned() {
                    self.seated(&id, &t);
                }
            }
            CoreEvent::Status { address, status } => {
                let now = self.now;
                if let Some((id, s)) = self.at(&address) {
                    let is = |state| status.as_ref().is_some_and(|s| s.state == state);
                    let (failed, done) = (is("error"), is("done"));
                    s.set_status(status, now);
                    let id = id.clone();
                    if failed {
                        self.stuck(&id, "직원에게 문제가 생겼어요");
                    }
                    if done {
                        self.unheard(&id);
                    }
                    self.send_next(&id);
                }
            }
            CoreEvent::Finished { address } | CoreEvent::Removed { address } => {
                self.finished(&address);
            }
        }
    }

    /// 일을 마쳤는데 훅이 하나도 오지 않음. Codex에서 훅을 신뢰하지 않은 것임.
    fn unheard(&mut self, id: &EmployeeId) {
        let Some(seat) = self.seats.get_mut(id) else {
            return;
        };
        let silent = |l: &Live| l.told && !l.heard;
        if seat.tool != ToolId::Codex || !seat.live.as_ref().is_some_and(silent) {
            return;
        }
        seat.open(Why::NoButtons);
        for text in std::mem::take(&mut seat.pending) {
            self.record(id, Entry::Hook(Hook::Prompt { text }));
        }
        let text = UNHEARD_NOTICE.into();
        self.record(id, Entry::Notice { text });
    }

    fn at(&mut self, address: &str) -> Option<(&EmployeeId, &mut Seat)> {
        self.seats.iter_mut().find(|(_, s)| {
            s.live
                .as_ref()
                .is_some_and(|l| l.address.as_deref() == Some(address))
        })
    }

    fn seated(&mut self, id: &EmployeeId, t: &Terminal) {
        let (now, first) = (self.now, !self.met);
        // 포트를 적지 않던 때에 출근한 직원은 이번에 옮겼는지만 앎
        let told = self.file.employees.iter().find(|e| e.id == *id);
        let told = told.and_then(|e| e.hook_port);
        let moved = told.map_or(self.hooks.moved, |p| p != self.hooks.port);
        let Some(seat) = self.seats.get_mut(id) else {
            return;
        };
        let reconnected = seat.live.is_none() && first;
        let live = seat.live.get_or_insert_with(|| Live::new(None, now));
        live.address = Some(t.address.clone());
        seat.failed = None;
        seat.set_status(t.status.clone(), now);
        if !reconnected {
            return self.send_next(id);
        }
        seat.needs_restart = moved;
        let noticed = matches!(seat.chat.items.last(), Some(Item::Notice { text }) if text == AWAY);
        if !noticed {
            let text = AWAY.into();
            self.record(id, Entry::Notice { text });
        }
    }

    fn finished(&mut self, address: &str) {
        let (core, tx) = (self.core.clone(), self.tx.clone());
        let Some((who, seat)) = self.at(address) else {
            return;
        };
        let failed = seat
            .live
            .as_ref()
            .is_some_and(|l| !l.reported && !l.leaving);
        let (who, address) = (who.clone(), address.to_string());
        let left = seat.end();
        if failed {
            seat.failed = Some("바로 끝났어요".into());
        }
        self.give_back(&who, left);
        // 마지막 화면을 읽은 뒤 끝난 기록을 치움
        tokio::spawn(async move {
            if failed && let Ok(text) = core.read(&address).await {
                let why = text.trim().to_string();
                if !why.is_empty() {
                    let _ = tx.send(Signal::NotStarted { who, why });
                }
            }
            let _ = core.remove(&address).await;
        });
    }

    pub async fn on_hook(&mut self, i: Incoming) {
        match i {
            Incoming::Hook { employee, call } => {
                let Some(seat) = self.seats.get_mut(&employee) else {
                    return;
                };
                if let Some(live) = &mut seat.live {
                    live.heard = true;
                }
                if seat.is_stray(&call) {
                    return;
                }
                self.follow_session(&employee, call.session);
                if matches!(call.hook, Hook::Prompt { .. }) {
                    self.change(&employee, |e| e.has_talked = true);
                }
                let Some(seat) = self.seats.get_mut(&employee) else {
                    return;
                };
                match &call.hook {
                    Hook::Prompt { text } => {
                        seat.close(Why::Command);
                        seat.pending.retain(|p| !text.contains(p.trim()));
                        seat.met = is_meeting(text);
                    }
                    Hook::Said { .. } => seat.close(Why::Command),
                    Hook::Stopped { .. } => seat.taken = false,
                    Hook::Other => return,
                    _ => {}
                }
                let mut said = false;
                self.with_meeting(|m| match &call.hook {
                    Hook::Prompt { text } => m.prompted(&employee, text),
                    Hook::Stopped { last } => said = m.stopped(&employee, last.as_deref()),
                    _ => {}
                });
                self.record(&employee, Entry::Hook(call.hook));
                if said {
                    self.advance();
                }
            }
            Incoming::Ask {
                employee,
                session,
                id,
                ask,
                reply,
            } => {
                self.follow_session(&employee, session);
                let Some(seat) = self.seats.get_mut(&employee) else {
                    return;
                };
                if ask.change == Change::NeedsToolScreen {
                    seat.open(Why::NoButtons);
                    return;
                }
                seat.replies.insert(id, (self.now, reply));
                self.record(&employee, Entry::Asked { id, ask });
            }
            Incoming::AskGone { employee, id } => {
                let now = self.now;
                if let Some(seat) = self.seats.get_mut(&employee)
                    && seat.replies.remove(&id).is_some()
                {
                    seat.answered = Some(now);
                    self.record(&employee, answered(id, Answered::Elsewhere));
                }
            }
        }
    }

    /// `/clear`를 하면 도구가 대화 번호를 바꿈.
    fn follow_session(&mut self, id: &EmployeeId, session: Uuid) {
        self.change(id, |e| {
            if e.session != session {
                e.session = session;
                e.has_talked = false;
            }
        });
    }

    pub async fn tick(&mut self, now: Instant) {
        self.now = now;
        while let Ok(s) = self.rx.try_recv() {
            self.signal(s);
        }
        let mut free = vec![];
        for (id, seat) in &mut self.seats {
            if seat.answered.is_some_and(|a| now >= a + ANSWERED) {
                seat.answered = None;
                free.push(id.clone());
            }
            let asking = !seat.replies.is_empty();
            let Some(live) = &mut seat.live else { continue };
            if !live.reported && !live.looked && now >= live.since + SILENCE {
                live.looked = true;
                if !seat.tool.answers() {
                    free.push(id.clone());
                }
                if live.address.is_some() && seat.screen == ScreenWish::Closed {
                    seat.screen = ScreenWish::Open {
                        why: Why::FirstStart,
                    };
                }
            } else if !asking && live.blocked.is_some_and(|b| now >= b + NO_CARD) {
                live.blocked = None;
                seat.open(Why::NoButtons);
            }
        }
        for id in free {
            self.send_next(&id);
        }
        for seat in self.seats.values_mut() {
            let wait = seat.waits(self.state);
            if seat.waiting.map(|(w, _)| w) != wait {
                seat.waiting = wait.map(|w| (w, now));
            }
        }
        self.watch_meeting();
        let away = self.seats.iter().filter(|(_, s)| s.live.is_none());
        let away: Vec<_> = away.map(|(id, s)| (id.clone(), s.firing)).collect();
        for (id, firing) in away {
            if firing {
                self.let_go(&id);
            } else {
                self.move_on(&id);
            }
        }
    }

    fn signal(&mut self, s: Signal) {
        match s {
            Signal::NotStarted { who, why } => {
                if let Some(seat) = self.seats.get_mut(&who)
                    && seat.live.as_ref().is_none_or(|l| l.address.is_none())
                {
                    let left = seat.end();
                    seat.failed = Some(why);
                    self.give_back(&who, left);
                }
            }
            Signal::Sent { who, text, failed } => {
                let Some(seat) = self.seats.get_mut(&who) else {
                    return;
                };
                seat.sending = None;
                if let Some(live) = &mut seat.live {
                    live.told |= failed.is_none();
                }
                // 받았다고 알려 줄 길이 없는 도구임
                let mute = !seat.tool.answers() && failed.is_none() && !is_command(&text);
                if let Some(at) = seat.pending.iter().position(|p| mute && *p == text) {
                    seat.pending.remove(at);
                    let text = text.clone();
                    self.record(&who, Entry::Hook(Hook::Prompt { text }));
                }
                let Some(seat) = self.seats.get_mut(&who) else {
                    return;
                };
                let gone = seat.live.is_none() && !is_command(&text);
                if let Some(why) = failed.or(gone.then(|| ENDED.into())) {
                    self.not_sent(&who, text, why);
                }
                self.send_next(&who);
            }
            Signal::NotKilled { who, why } => {
                let Some(seat) = self.seats.get_mut(&who) else {
                    return;
                };
                seat.firing = false;
                if let Some(live) = &mut seat.live {
                    live.leaving = false;
                    let text = format!("퇴근시키지 못했어요: {why}");
                    self.record(&who, Entry::Notice { text });
                }
            }
        }
    }

    // ------------------------------------------------ 저장

    fn keep_token(&self, e: &Employee) {
        let mut t = self.tokens.write().unwrap_or_else(|e| e.into_inner());
        t.insert(e.id.clone(), e.hook_token.clone());
    }

    fn change(&mut self, id: &EmployeeId, f: impl FnOnce(&mut Employee)) {
        let Some(e) = self.file.employees.iter_mut().find(|e| e.id == *id) else {
            return;
        };
        let before = e.clone();
        f(e);
        if *e != before {
            self.save();
        }
    }

    fn save(&mut self) {
        let done = self.store.save(&self.file);
        self.saved(done);
    }

    fn record(&mut self, id: &EmployeeId, e: Entry) {
        if let Some(seat) = self.seats.get_mut(id) {
            Arc::make_mut(&mut seat.chat).apply(&e);
            let done = self.store.append(id, &e);
            self.saved(done);
        }
    }

    fn saved(&mut self, done: io::Result<()>) {
        self.save_error = done.err().map(|e| e.to_string());
    }

    // ------------------------------------------------ 보기

    pub fn view(&self) -> View {
        let desks: Vec<Desk> = self
            .file
            .employees
            .iter()
            .filter_map(|e| {
                let s = self.seats.get(&e.id)?;
                Some(Desk {
                    employee: e.clone(),
                    presence: s.presence(self.state),
                    chat: s.chat.clone(),
                    pending: s.pending.clone(),
                    screen: s.screen,
                    unsent: s.unsent.clone(),
                    needs_restart: s.needs_restart,
                    failed: s.failed.clone(),
                    since: s.since(self.state),
                    commands: self.commands.get(&e.tool).cloned().unwrap_or_default(),
                })
            })
            .collect();
        View {
            name: self.file.name.clone(),
            folder: self.file.folder.clone(),
            notes: self.file.notes.clone(),
            waiting: desks.iter().filter(|d| d.waits().is_some()).count() + self.calls(),
            desks,
            jobs: self.file.jobs.clone(),
            former: self.file.former.iter().map(|f| f.id.clone()).collect(),
            core: self.state,
            save_error: self.save_error.clone(),
            meetings: self.meetings.clone(),
        }
    }

    pub fn staff(&self) -> impl Iterator<Item = (&Employee, Presence)> {
        let all = self.file.employees.iter();
        all.filter_map(|e| Some((e, self.seats.get(&e.id)?.presence(self.state))))
    }

    /// 나를 기다리는 회의.
    fn calls(&self) -> usize {
        self.meetings.iter().filter(|m| m.calls_me()).count()
    }

    pub fn counts(&self) -> Counts {
        let seats = || self.seats.values();
        let waiting = seats().filter(|s| s.waits(self.state).is_some()).count();
        let all: Vec<_> = seats().map(|s| s.presence(self.state)).collect();
        let working = |p: &&Presence| matches!(p, Presence::Working { .. });
        Counts {
            name: self.file.name.clone(),
            theme: self.file.theme.clone(),
            waiting: waiting + self.calls(),
            working: all.iter().filter(working).count(),
            staff: all.len(),
        }
    }

    /// 도구 화면에 붙음. 기다리는 동안 회사를 붙잡지 않게 따로 돌릴 수 있는 것을 돌려줌.
    pub fn screen(
        &self,
        id: &EmployeeId,
        cols: u16,
        rows: u16,
    ) -> impl Future<Output = Result<Attached, HerdrError>> + Send + 'static {
        let (core, name) = (self.core.clone(), id.terminal_name());
        async move { core.attach(&name, cols, rows).await }
    }
}

fn is_command(text: &str) -> bool {
    text.starts_with('/')
}

fn answered(id: AskId, answer: Answered) -> Entry {
    Entry::Answered { id, answer }
}

#[cfg(test)]
pub(crate) mod tests;
