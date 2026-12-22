//! 앱 화면 전체: 위 띠, 층, 사무실, 오른쪽의 목록이나 채팅.

use crate::{
    chat_view::{self, ChatAction, Talk, chat},
    inbox_view::{self, About, Inbox, InboxAction, Key, inbox, papers},
    office_view::{self, Click, Office, Sign, brings_report, portrait, waits},
    room_view::{self, Room, RoomAction, room},
    staff_view::{self, Staff, StaffAction, staff_room},
    theme::{
        self, BRIGHT, CARD, GREEN, INK, MIST, MUTED, NIGHT, PAPER, RED, SAND, SHADE, TEAL, Tint,
        YELLOW, small,
    },
    themes_view::{ThemeRoom, theme_room, worn},
    tool_screen::ToolScreen,
    tools_view::{self, Pick, ToolRoom, tool_room},
};
use dot_core::{
    building::{BuildingOrder, BuildingView, FloorId, FloorView, Stage, ToolsView},
    company::{CoreState, Desk, Order, Presence, ScreenWish, View, Wait},
    employee::{EmployeeId, Profile},
    meeting::{Meeting, Pause},
};
use eframe::egui::{
    Align, Align2, FontId, Frame, Id, Label, Layout, Margin, Modal, Panel, Rect, Response, Role,
    ScrollArea, Sense, Stroke, TextEdit, Ui, UiBuilder, WidgetInfo, vec2,
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{Receiver, channel},
};

/// 층과 직원. 같은 아이디라도 층이 다르면 다른 사람임.
pub type Who = (FloorId, EmployeeId);

/// 앱 안의 터미널이 보여 주는 것.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Desk(Who),
    /// 도구실에서 연 것의 번호.
    ToolRoom(u64),
}

#[derive(Default)]
struct MoveIn {
    name: String,
    folder: String,
    picking: Option<Receiver<Option<PathBuf>>>,
}

/// 오른쪽 칸의 너비.
const LIST: f32 = 350.0;
const WELCOME: f32 = 440.0;
const CHAT: f32 = 540.0;

pub(crate) struct HireForm {
    floor: FloorId,
    profile: Profile,
}

impl HireForm {
    fn new(floor: &FloorId, view: &View) -> Self {
        Self {
            floor: floor.clone(),
            profile: staff_view::newcomer(view),
        }
    }
}

struct EditCompany {
    floor: FloorId,
    name: String,
    notes: String,
}

struct Announce {
    floor: FloorId,
    text: String,
    later: bool,
}

/// 위 띠에서 고르는 방.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Place {
    #[default]
    Office,
    Staff,
    Inbox,
    Tools,
    /// 사무실을 옆에 두고 이 층의 설정을 봄.
    Settings,
}

#[derive(Default)]
pub struct Shell {
    pub(crate) place: Place,
    talks: HashMap<Who, Talk>,
    /// 층마다 채팅을 열어 둔 직원. 없으면 사무실만 보임.
    pub(crate) chosen: HashMap<FloorId, EmployeeId>,
    office: Office,
    /// 채팅을 크게 보는 중.
    large: bool,
    /// 회사가 하나도 없을 때 오른쪽 칸에 쓰던 것. 버튼으로 여는 창과 섞지 않음.
    first_company: MoveIn,
    first_hire: Option<HireForm>,
    move_in: Option<MoveIn>,
    pub(crate) hire: Option<HireForm>,
    edit: Option<EditCompany>,
    announce: Option<Announce>,
    pub(crate) rooms: HashMap<FloorId, Room>,
    pub(crate) staff: HashMap<FloorId, Staff>,
    inboxes: HashMap<FloorId, Inbox>,
    tools: ToolRoom,
    pub(crate) themes: ThemeRoom,
    /// 붙어 있는 도구 화면. 앱이 채움.
    pub tool: Option<(Screen, ToolScreen)>,
    /// 거절된 명령의 까닭.
    pub refused: Option<String>,
}

impl Shell {
    /// 지금 보고 있는 도구 화면.
    pub fn wants_screen(&self, v: &BuildingView) -> Option<Screen> {
        if self.place == Place::Tools {
            let t = v.tools.terminal.as_ref()?;
            let ready = matches!(t.stage, Stage::Open | Stage::Ended);
            return ready.then_some(Screen::ToolRoom(t.number));
        }
        if self.place != Place::Office {
            return None;
        }
        let (floor, view) = v.here.as_ref()?;
        let desk = self.desk(floor, view)?;
        let open = desk.screen != ScreenWish::Closed;
        open.then(|| Screen::Desk((floor.clone(), desk.employee.id.clone())))
    }

    fn desk<'v>(&self, floor: &FloorId, view: &'v View) -> Option<&'v Desk> {
        let chosen = self.chosen.get(floor);
        view.desks.iter().find(|d| Some(&d.employee.id) == chosen)
    }

    pub fn ui(&mut self, ui: &mut Ui, v: &BuildingView) -> Vec<BuildingOrder> {
        theme::wear(ui, &worn(v));
        theme::background(ui);
        let mut out = vec![];
        top(ui, v, &mut self.place);
        if self.place == Place::Tools {
            self.tool_room(ui, v, &mut out);
            return out;
        }
        if !v.floors.is_empty() {
            self.floors(ui, v, &mut out);
        }
        match &v.here {
            Some((floor, view)) if self.place == Place::Inbox => {
                self.inbox(ui, v, floor, view, &mut out)
            }
            Some((floor, view)) if self.place == Place::Staff => {
                self.staff(ui, v, floor, view, &mut out)
            }
            Some((floor, view)) => self.here(ui, v, floor, view, &mut out),
            None => self.nobody(ui, v, &mut out),
        }
        self.notes(ui, v);
        self.dialogs(ui, v, &mut out);
        out
    }

    fn tool_room(&mut self, ui: &mut Ui, v: &BuildingView, out: &mut Vec<BuildingOrder>) {
        let area = ui.available_rect_before_wrap();
        let number = v
            .tools
            .terminal
            .as_ref()
            .map(|t| Screen::ToolRoom(t.number));
        let screen = self
            .tool
            .as_mut()
            .filter(|(s, _)| Some(s) == number.as_ref());
        let orders = tool_room(ui, &v.tools, &mut self.tools, screen.map(|(_, s)| s));
        out.extend(orders.into_iter().map(BuildingOrder::Tool));
        ui.scope_builder(UiBuilder::new().id_salt("notes").max_rect(area), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            self.refusal(ui);
            if let Some(e) = &v.tools.unsaved {
                strip(ui, SAND, |ui| {
                    ui.add(Label::new(small(format!("저장하지 못했어요: {e}"))).wrap());
                });
            }
        });
    }

    /// 방금 거절된 까닭.
    fn refusal(&mut self, ui: &mut Ui) {
        let Some(why) = self.refused.clone() else {
            return;
        };
        strip(ui, RED, |ui| {
            if theme::button(ui, "알겠어요", CARD).clicked() {
                self.refused = None;
            }
            ui.add(Label::new(small(why).color(CARD)).wrap());
        });
    }

    /// 알릴 것. 사무실을 밀어내지 않고 그 위에 띄움.
    fn notes(&mut self, ui: &mut Ui, v: &BuildingView) {
        let Some(area) = self.office.area else {
            return;
        };
        let place = UiBuilder::new().id_salt("notes").max_rect(area);
        ui.scope_builder(place, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            self.refusal(ui);
            let Some((_, view)) = &v.here else { return };
            let trouble = match view.core {
                CoreState::Ready => None,
                CoreState::Connecting => Some("직원들이 있는 곳과 잇는 중이에요".to_string()),
                CoreState::Missing => {
                    Some("herdr-core와 끊겼어요. 다시 이어질 때까지 말을 보낼 수 없어요".into())
                }
            };
            let unsaved = view.save_error.as_ref();
            let unsaved = unsaved.map(|e| format!("저장하지 못했어요: {e}"));
            for text in [trouble, unsaved].into_iter().flatten() {
                strip(ui, SAND, |ui| {
                    ui.add(Label::new(small(text)).wrap());
                });
            }
        });
    }

    // ------------------------------------------------ 위쪽

    /// 지금 층의 이름과 엘리베이터.
    fn floors(&mut self, ui: &mut Ui, v: &BuildingView, out: &mut Vec<BuildingOrder>) {
        let bar = Frame::new()
            .fill(TEAL.into())
            .inner_margin(Margin::symmetric(14, 9));
        let shown = Panel::top("floors")
            .exact_size(62.0)
            .show_separator_line(false)
            .frame(bar);
        shown.show(ui, |ui| {
            under_line(ui, vec2(14.0, 9.0));
            let at = v.floors.iter().find(|f| Some(&f.floor.id) == v.at.as_ref());
            ui.horizontal(|ui| {
                if let Some(f) = at {
                    let text = format!("{}층", f.floor.number);
                    let text = theme::title(text).color(SAND);
                    let plate = Frame::new()
                        .fill(INK.into())
                        .inner_margin(Margin::symmetric(12, 6));
                    plate.show(ui, |ui| ui.label(text));
                    let name = Label::new(theme::title(&f.name).color(BRIGHT)).truncate();
                    let wide = (ui.available_width() * 0.35).max(80.0);
                    ui.scope(|ui| {
                        ui.set_max_width(wide);
                        ui.add(name);
                    });
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some((floor, view)) = &v.here
                        && theme::button(ui, "회사 정보", CARD).clicked()
                    {
                        self.edit = Some(EditCompany {
                            floor: floor.clone(),
                            name: view.name.clone(),
                            notes: view.notes.clone(),
                        });
                    }
                    if let Some((floor, _)) = &v.here
                        && theme::button(ui, "전체 공지", CARD).clicked()
                    {
                        self.announce = Some(Announce {
                            floor: floor.clone(),
                            text: String::new(),
                            later: false,
                        });
                    }
                    if let Some((floor, _)) = v.here.as_ref().filter(|(_, v)| !v.desks.is_empty())
                        && theme::button(ui, "회의실", CARD).clicked()
                    {
                        self.enter_room(floor);
                    }
                    if theme::button(ui, "회사 들이기", CARD).clicked() {
                        self.move_in = Some(MoveIn::default());
                    }
                    ui.add_space(8.0);
                    let mut floors: Vec<_> = v.floors.iter().collect();
                    floors.sort_by_key(|f| f.floor.number);
                    // 높은 층이 왼쪽에 옴
                    for f in floors {
                        lift(ui, f, v.at.as_ref() == Some(&f.floor.id), out);
                    }
                    if ui.available_width() > 90.0 {
                        ui.label(small("엘리베이터").color(MIST));
                    }
                });
            });
        });
    }

    // ------------------------------------------------ 사무실

    fn here(
        &mut self,
        ui: &mut Ui,
        v: &BuildingView,
        floor: &FloorId,
        view: &View,
        out: &mut Vec<BuildingOrder>,
    ) {
        let whole = ui.available_width();
        let chosen = self.desk(floor, view);
        let look = chosen.and_then(|c| view.desks.iter().position(|d| std::ptr::eq(d, c)));
        let meeting = room_view::current(view).map(|m| &**m);
        let inside = self.rooms.get(floor).is_some_and(|r| r.open);
        if self.place == Place::Settings {
            let mut visit = None;
            side(ui, CHAT, Stroke::NONE, |ui| {
                theme::sheet(ui, |ui| {
                    visit = theme_room(ui, v, floor, view, &mut self.themes, out);
                });
            });
            if let Some(id) = visit {
                self.place = Place::Office;
                self.chosen.insert(floor.clone(), id);
            }
        } else if inside && chosen.is_none() && !view.desks.is_empty() {
            side(ui, CHAT, theme::line(), |ui| {
                self.room(ui, floor, view, out)
            });
        } else if let Some(desk) = chosen {
            let wide = if self.large { f32::INFINITY } else { CHAT };
            side(ui, wide, theme::line(), |ui| {
                self.talk(ui, floor, desk, out)
            });
        } else if view.desks.is_empty() {
            let new = || HireForm::new(floor, view);
            let mut form = self
                .first_hire
                .take()
                .filter(|h| h.floor == *floor)
                .unwrap_or_else(new);
            side(ui, WELCOME, Stroke::NONE, |ui| {
                theme::sheet(ui, |ui| {
                    ui.label(theme::title("첫 직원을 뽑아요"));
                    ui.label(small("채용하면 바로 출근해서 인사해요").color(MUTED));
                    rule(ui);
                    if self.hire_form(ui, &mut form, view, &v.tools, out) {
                        form = new();
                    }
                });
            });
            self.first_hire = Some(form);
        } else {
            side(ui, LIST, Stroke::NONE, |ui| {
                theme::sheet(ui, |ui| self.list(ui, v, floor, view));
            });
        }
        let first = view.desks.is_empty();
        let sign = Sign {
            me: first.then_some("첫 직원을 뽑아 볼까요?"),
            first_desk: first,
            dark: false,
            meeting,
        };
        let look = look.filter(|_| self.place != Place::Settings);
        let click = self.office.ui(ui, whole, &view.desks, look, sign);
        if click.is_some() {
            self.place = Place::Office;
        }
        match click {
            Some(Click::Person(n)) if meeting.is_some_and(|m| brings_report(m, &view.desks[n])) => {
                self.enter_room(floor);
            }
            Some(Click::MeetingRoom) => self.enter_room(floor),
            Some(Click::Person(n)) if view.desks[n].report().is_some() => {
                self.show_paper(floor, inbox_view::key(&view.desks[n], Wait::Done));
            }
            Some(Click::Person(n)) => {
                let id = view.desks[n].employee.id.clone();
                self.chosen.insert(floor.clone(), id);
            }
            Some(Click::EmptyDesk) => {
                self.hire = Some(HireForm::new(floor, view));
            }
            None => {}
        }
    }

    fn talk(&mut self, ui: &mut Ui, floor: &FloorId, desk: &Desk, out: &mut Vec<BuildingOrder>) {
        let look = desk.employee.look();
        let large = self.large;
        let id = desk.employee.id.clone();
        let who = (floor.clone(), id.clone());
        let screen = self
            .tool
            .as_mut()
            .filter(|(s, _)| *s == Screen::Desk(who.clone()))
            .map(|(_, s)| s);
        let talk = self.talks.entry(who).or_default();
        let action = ui
            .push_id((floor.as_str(), id.as_str()), |ui| {
                chat(ui, desk, look, large, talk, screen)
            })
            .inner;
        let order = match action {
            ChatAction::None => return,
            ChatAction::Resize => {
                self.large = !large;
                return;
            }
            ChatAction::Leave => {
                self.chosen.remove(floor);
                return;
            }
            ChatAction::Say(text) => Order::Say { to: id, text },
            ChatAction::Answer(ask, answer) => Order::Answer {
                to: id,
                ask,
                answer,
            },
            ChatAction::OpenScreen => Order::OpenScreen(id),
            ChatAction::CloseScreen => Order::CloseScreen(id),
            ChatAction::ClockIn => Order::ClockIn(id),
            ChatAction::ClockOut => Order::ClockOut(id),
            ChatAction::StartFresh => Order::StartFresh(id),
            ChatAction::Commands => {
                let tool = desk.employee.tool.clone();
                out.push(BuildingOrder::Commands(floor.clone(), tool));
                return;
            }
            ChatAction::Paper => {
                if let Some(w) = desk.waits() {
                    self.show_paper(floor, inbox_view::key(desk, w));
                }
                return;
            }
        };
        out.push(BuildingOrder::On(floor.clone(), order));
    }

    fn inbox(
        &mut self,
        ui: &mut Ui,
        v: &BuildingView,
        floor: &FloorId,
        view: &View,
        out: &mut Vec<BuildingOrder>,
    ) {
        let meeting = room_view::current(view).map(|m| &**m);
        self.office.behind(ui, &view.desks, meeting);
        let i = self.inboxes.entry(floor.clone()).or_default();
        let action = ui
            .push_id(("inbox", floor.as_str()), |ui| {
                inbox(ui, view, &v.tools.tools, i)
            })
            .inner;
        match action {
            InboxAction::None => {}
            InboxAction::Order(o) => out.push(BuildingOrder::On(floor.clone(), o)),
            InboxAction::Visit(id) => {
                self.place = Place::Office;
                self.chosen.insert(floor.clone(), id);
            }
            InboxAction::MeetingRoom => self.enter_room(floor),
        }
    }

    fn staff(
        &mut self,
        ui: &mut Ui,
        v: &BuildingView,
        floor: &FloorId,
        view: &View,
        out: &mut Vec<BuildingOrder>,
    ) {
        // 알릴 것은 이 자리 위에 띄움
        self.office.area = Some(ui.available_rect_before_wrap());
        let s = self.staff.entry(floor.clone()).or_default();
        let actions = ui
            .push_id(("staff", floor.as_str()), |ui| {
                staff_room(ui, view, &v.tools, s)
            })
            .inner;
        for a in actions {
            match a {
                StaffAction::Order(o) => out.push(BuildingOrder::On(floor.clone(), o)),
                StaffAction::Visit(id) => {
                    self.place = Place::Office;
                    self.chosen.insert(floor.clone(), id);
                }
                StaffAction::Draft(id, text) => {
                    self.talks.entry((floor.clone(), id)).or_default().draft = text;
                }
                StaffAction::ToolRoom(tool) => {
                    self.tools.go(Pick::Tool(tool));
                    self.place = Place::Tools;
                }
            }
        }
    }

    /// 결재함에서 이 서류부터 봄.
    fn show_paper(&mut self, floor: &FloorId, key: Key) {
        self.place = Place::Inbox;
        let i = self.inboxes.entry(floor.clone()).or_default();
        i.put_first(key);
    }

    fn enter_room(&mut self, floor: &FloorId) {
        self.place = Place::Office;
        self.chosen.remove(floor);
        self.rooms.entry(floor.clone()).or_default().open = true;
    }

    fn room(&mut self, ui: &mut Ui, floor: &FloorId, view: &View, out: &mut Vec<BuildingOrder>) {
        let r = self.rooms.entry(floor.clone()).or_default();
        match ui
            .push_id(("room", floor.as_str()), |ui| room(ui, view, r))
            .inner
        {
            RoomAction::None => {}
            RoomAction::Leave => r.open = false,
            RoomAction::Order(o) => out.push(BuildingOrder::On(floor.clone(), o)),
            RoomAction::Paper(id) => {
                let desk = view.desks.iter().find(|d| d.employee.id == id);
                if let Some((d, w)) = desk.and_then(|d| Some((d, d.waits()?))) {
                    self.show_paper(floor, inbox_view::key(d, w));
                }
            }
        }
    }

    /// 나를 기다리는 일과 직원들.
    fn list(&mut self, ui: &mut Ui, v: &BuildingView, floor: &FloorId, view: &View) {
        Panel::bottom("list foot")
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin {
                top: 10,
                ..Margin::ZERO
            }))
            .show(ui, |ui| {
                let others = v.floors.iter().filter(|f| f.floor.id != *floor);
                for f in others.filter(|f| f.waiting > 0) {
                    let text = format!("{}층에서 {}건 기다려요", f.floor.number, f.waiting);
                    ui.label(small(text).color(MUTED));
                }
                if theme::button(ui, "새 직원 채용", GREEN).clicked() {
                    self.hire = Some(HireForm::new(floor, view));
                }
            });
        let mut open = None;
        let mut enter = false;
        let mut paper = None;
        let meeting = room_view::current(view);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            theme::keep_bar_room(ui);
            let waiting = inbox_view::papers(view);
            heading(ui, "나를 기다리는 일", waiting.len());
            if waiting.is_empty() {
                ui.label(small("지금은 없어요").color(MUTED));
            }
            for p in waiting {
                match p.about {
                    About::Staff(_, d, w) if ask_card(ui, d, w) => match w {
                        Wait::Approval | Wait::Done => paper = Some(p.key),
                        Wait::Question | Wait::Trouble => open = Some(d),
                    },
                    About::Meeting(m) => enter |= meeting_card(ui, view, m),
                    About::Staff(..) => {}
                }
            }
            type Is = fn(&Presence) -> bool;
            let meets = |d: &Desk| meeting.is_some_and(|m| m.is_open() && m.has(&d.employee.id));
            let groups: [(&str, Is); 4] = [
                ("회의 중", |_| true),
                ("일하는 중", |p| {
                    !matches!(p, Presence::Idle | Presence::Out)
                }),
                ("쉬는 중", |p| *p == Presence::Idle),
                ("퇴근", |p| *p == Presence::Out),
            ];
            for (name, is) in groups {
                let here = view.desks.iter();
                let here: Vec<_> = here
                    .filter(|d| waits(d).is_none() && is(&d.presence))
                    .filter(|d| meets(d) == (name == "회의 중"))
                    .collect();
                if here.is_empty() {
                    continue;
                }
                ui.add_space(8.0);
                heading(ui, name, here.len());
                for d in here {
                    if row(ui, d).clicked() {
                        open = Some(d);
                    }
                }
            }
        });
        if let Some(d) = open {
            self.chosen.insert(floor.clone(), d.employee.id.clone());
        }
        if enter {
            self.enter_room(floor);
        }
        if let Some(key) = paper {
            self.show_paper(floor, key);
        }
    }

    /// 열지 못한 층이거나 아직 회사가 없음.
    fn nobody(&mut self, ui: &mut Ui, v: &BuildingView, out: &mut Vec<BuildingOrder>) {
        let at = v.floors.iter().find(|f| Some(&f.floor.id) == v.at.as_ref());
        let whole = ui.available_width();
        let Some(f) = at else {
            let mut form = std::mem::take(&mut self.first_company);
            side(ui, WELCOME, Stroke::NONE, |ui| {
                theme::sheet(ui, |ui| {
                    ui.label(theme::title("회사 문을 열어요"));
                    let text = "일할 폴더 하나가 회사 하나예요. 층마다 다른 회사가 들어와요";
                    ui.add(Label::new(small(text).color(MUTED)).wrap());
                    rule(ui);
                    if move_in_form(ui, &mut form, out) {
                        form = MoveIn::default();
                    }
                });
            });
            self.first_company = form;
            let sign = Sign {
                me: Some("어떤 회사를 들일까요?"),
                ..Sign::default()
            };
            self.office.ui(ui, whole, &[], None, sign);
            return;
        };
        let area = ui.available_rect_before_wrap();
        let sign = Sign {
            dark: true,
            ..Sign::default()
        };
        self.office.ui(ui, whole, &[], None, sign);
        let why = f.broken.clone().unwrap_or_default();
        let font = FontId::proportional(theme::SMALL);
        let text = ui
            .painter()
            .layout(why.clone(), font, RED.into(), 360.0)
            .size()
            .y;
        let size = vec2(
            400.0,
            if f.opening {
                66.0
            } else {
                118.0 + text.min(120.0)
            },
        );
        let place = Rect::from_center_size(area.center().round(), size);
        ui.scope_builder(UiBuilder::new().max_rect(place), |ui| {
            theme::sheet(ui, |ui| {
                if f.opening {
                    ui.label(theme::title("문을 여는 중이에요"));
                    return;
                }
                ui.label(theme::title("이 층을 열지 못했어요"));
                ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                    theme::keep_bar_room(ui);
                    ui.add(Label::new(small(why).color(RED)).wrap());
                });
                if theme::button(ui, "다시 열기", GREEN).clicked() {
                    out.push(BuildingOrder::GoTo(f.floor.id.clone()));
                }
            });
        });
    }

    /// 채용했으면 true.
    fn hire_form(
        &mut self,
        ui: &mut Ui,
        h: &mut HireForm,
        view: &View,
        tools: &ToolsView,
        out: &mut Vec<BuildingOrder>,
    ) -> bool {
        let p = &mut h.profile;
        ui.horizontal_top(|ui| {
            portrait(ui, p.look, 4.0);
            ui.vertical(|ui| {
                field(ui, "이름", &mut p.name);
                field(ui, "맡을 일", &mut p.role);
                ui.horizontal_wrapped(|ui| {
                    for job in &view.jobs {
                        let fill = if p.role == job.name { SAND } else { CARD };
                        if theme::button(ui, &job.name, fill).clicked() {
                            p.role = job.name.clone();
                        }
                    }
                });
            });
        });
        ui.add_space(8.0);
        let trouble = tools_view::choose(ui, tools, p);
        ui.add_space(4.0);
        let ready = !p.name.trim().is_empty() && !p.role.trim().is_empty() && trouble.is_none();
        let hired = ui.horizontal(|ui| {
            let hired = go(ui, "채용하고 출근", ready);
            // 채용 창을 닫지 않고 두어, 돌아오면 쓰던 것이 남아 있음
            if theme::button(ui, "도구실에서 보기", CARD).clicked() {
                self.tools.go(Pick::Tool(p.tool.clone()));
                self.place = Place::Tools;
            }
            hired
        });
        if !hired.inner {
            return false;
        }
        let id = staff_view::free_id(view);
        (p.name, p.role) = (p.name.trim().into(), p.role.trim().into());
        let hire = Order::Hire {
            id: id.clone(),
            profile: p.clone(),
        };
        for o in [hire, Order::ClockIn(id.clone())] {
            out.push(BuildingOrder::On(h.floor.clone(), o));
        }
        self.chosen.insert(h.floor.clone(), id);
        true
    }

    // ------------------------------------------------ 창

    fn dialogs(&mut self, ui: &mut Ui, v: &BuildingView, out: &mut Vec<BuildingOrder>) {
        // 회사나 직원이 하나도 없으면 오른쪽 칸에서 바로 적음
        if !v.floors.is_empty()
            && let Some(mut m) = self.move_in.take()
        {
            let mut keep = true;
            dialog(ui, "move in", "회사 들이기", &mut keep, |ui, keep| {
                *keep &= !move_in_form(ui, &mut m, out);
            });
            self.move_in = keep.then_some(m);
        }
        let Some((floor, view)) = &v.here else {
            (self.hire, self.edit, self.announce) = (None, None, None);
            return;
        };
        if !view.desks.is_empty()
            && let Some(mut h) = self.hire.take().filter(|h| h.floor == *floor)
        {
            let mut keep = true;
            dialog(ui, "hire", "새 직원 채용", &mut keep, |ui, keep| {
                *keep &= !self.hire_form(ui, &mut h, view, &v.tools, out);
            });
            self.hire = keep.then_some(h);
        }
        if let Some(mut a) = self.announce.take().filter(|a| a.floor == *floor) {
            let mut keep = true;
            dialog(ui, "announce", "전체 공지", &mut keep, |ui, keep| {
                let here = |d: &&Desk| d.presence != Presence::Out;
                let here = view.desks.iter().filter(here).count();
                let away = view.desks.len() - here;
                let label = ui.label(small("공지할 말").color(MUTED));
                ui.add(
                    TextEdit::multiline(&mut a.text)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(label.id);
                let text = format!("출근한 직원 {here}명에게 지금 채팅으로 전해요");
                ui.label(small(text).color(MUTED));
                let font = FontId::proportional(theme::SMALL);
                theme::check(ui, &mut a.later, "다음에 출근하는 직원에게도 알리기", font);
                let text = if a.later {
                    format!("퇴근한 직원 {away}명은 출근할 때 받아요. 회사 정보에서 지울 수 있어요")
                } else {
                    format!("퇴근한 직원 {away}명은 받지 못해요")
                };
                ui.label(small(text).color(MUTED));
                let ready = !a.text.trim().is_empty() && (a.later || here > 0);
                if go(ui, "공지하기", ready) {
                    let o = Order::Announce {
                        text: a.text.trim().into(),
                        later: a.later,
                    };
                    out.push(BuildingOrder::On(floor.clone(), o));
                    *keep = false;
                }
            });
            self.announce = keep.then_some(a);
        }
        // 다른 층으로 갔으면 고치던 것을 그 층에 저장하지 않음
        if let Some(mut e) = self.edit.take().filter(|e| e.floor == *floor) {
            let mut keep = true;
            dialog(ui, "company", "회사 정보", &mut keep, |ui, keep| {
                ui.add(Label::new(small(view.folder.display().to_string()).color(MUTED)).wrap());
                field(ui, "회사 이름", &mut e.name);
                ui.label(small("모두에게 알릴 것 (다음 출근부터)"));
                ui.add(
                    TextEdit::multiline(&mut e.notes)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );
                if go(ui, "저장", !e.name.trim().is_empty()) {
                    let o = Order::EditCompany {
                        name: e.name.trim().into(),
                        notes: e.notes.clone(),
                    };
                    out.push(BuildingOrder::On(floor.clone(), o));
                    *keep = false;
                }
                ui.separator();
                let text = "문을 닫으면 직원이 모두 퇴근해요. 대화와 파일은 남아요";
                ui.label(small(text).color(MUTED));
                if theme::button(ui, "이 층 문 닫기", CARD).clicked() {
                    out.push(BuildingOrder::CloseDoor(floor.clone()));
                    *keep = false;
                }
            });
            self.edit = keep.then_some(e);
        }
    }
}

/// 화면 전체에 한마디만 보임.
pub fn notice(ui: &mut Ui, text: &str) {
    theme::background(ui);
    ui.centered_and_justified(|ui| ui.label(text));
}

/// 앱 이름과 지금 층의 형편.
fn top(ui: &mut Ui, v: &BuildingView, at: &mut Place) {
    let bar = Frame::new()
        .fill(NIGHT.into())
        .inner_margin(Margin::symmetric(16, 8));
    let shown = Panel::top("top")
        .exact_size(48.0)
        .show_separator_line(false)
        .frame(bar);
    shown.show(ui, |ui| {
        under_line(ui, vec2(16.0, 8.0));
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(theme::title("DOT").color(BRIGHT));
            ui.label(theme::title(".").color(theme::spark()));
            ui.label(theme::title("COMPANY").color(BRIGHT));
            ui.add_space(20.0);
            let waiting = v.here.as_ref().map(|(_, here)| papers(here).len());
            // 회사가 있어야 들어갈 수 있는 방
            let needs = |p| matches!(p, Place::Staff | Place::Inbox | Place::Settings);
            if waiting.is_none() && needs(*at) {
                *at = Place::Office;
            }
            for (name, place) in [
                ("사무실", Place::Office),
                ("인사팀", Place::Staff),
                ("결재함", Place::Inbox),
                ("도구실", Place::Tools),
                ("설정", Place::Settings),
            ] {
                let count = waiting.filter(|_| place == Place::Inbox);
                if needs(place) && waiting.is_none() {
                    continue;
                }
                if tab(ui, name, *at == place, count) {
                    *at = place;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let text = match &v.here {
                    None if v.floors.is_empty() => "아직 회사가 없어요".into(),
                    None => String::new(),
                    Some((_, here)) if here.desks.is_empty() => "아직 직원이 없어요".into(),
                    Some((_, here)) => {
                        let busy = |d: &&Desk| matches!(d.presence, Presence::Working { .. });
                        let busy = here.desks.iter().filter(busy).count();
                        let waiting = waiting.unwrap_or(0);
                        format!(
                            "직원 {}명 · 일하는 중 {busy} · 나를 기다리는 일 {waiting}",
                            here.desks.len()
                        )
                    }
                };
                ui.label(small(text).color(MIST));
            });
        });
    });
}

/// 위 띠에서 방을 고르는 것. `count`는 0이어도 자리를 비워 둠.
fn tab(ui: &mut Ui, name: &str, on: bool, count: Option<usize>) -> bool {
    const COUNT: f32 = 26.0;
    let more = if count.is_some() { COUNT } else { 0.0 };
    let color = if on { INK } else { MIST }.into();
    let font = FontId::proportional(theme::SMALL);
    let text = ui.painter().layout_no_wrap(name.into(), font, color);
    let size = (text.size() + vec2(24.0 + more, 14.0)).ceil();
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, name));
    if on {
        ui.painter().rect_filled(rect, 0.0, PAPER);
    } else if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, 0.0, TEAL);
    }
    if r.hovered() {
        ui.ctx()
            .set_cursor_icon(eframe::egui::CursorIcon::PointingHand);
    }
    let at = rect.center() - (text.size() + vec2(more, 0.0)) / 2.0;
    ui.painter().galley(at.round(), text, color);
    if let Some(n) = count.filter(|n| *n > 0) {
        let middle = rect.right_center() - vec2(21.0, 0.0);
        let spot = Rect::from_min_size((middle - vec2(12.0, 9.0)).round(), vec2(24.0, 18.0));
        let p = ui.painter();
        p.rect_filled(spot, 0.0, INK);
        p.rect_filled(spot.shrink(2.0), 0.0, RED);
        let font = FontId::proportional(theme::SMALL);
        let n = n.min(99).to_string();
        p.text(spot.center(), Align2::CENTER_CENTER, n, font, CARD.into());
        let id = ui.scope_id().with("papers");
        let label = ui.interact(spot, id, Sense::hover());
        let text = format!("기다리는 서류 {}", count.unwrap_or(0));
        label.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
    }
    r.clicked()
}

/// 띠 아래의 굵은 줄.
fn under_line(ui: &Ui, margin: eframe::egui::Vec2) {
    let r = ui.max_rect().expand2(margin);
    let line = Rect::from_min_max(r.left_bottom() - vec2(0.0, 4.0), r.max);
    ui.painter().rect_filled(line, 0.0, INK);
}

/// 알릴 것이 있는 띠.
fn strip(ui: &mut Ui, fill: Tint, body: impl FnOnce(&mut Ui)) {
    let bar = Frame::new()
        .fill(fill.into())
        .inner_margin(Margin::symmetric(16, 8));
    bar.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(body);
    });
}

/// 오른쪽 칸. 창이 좁으면 사무실도 조금은 보이게 줄임.
fn side(ui: &mut Ui, wide: f32, edge: Stroke, body: impl FnOnce(&mut Ui)) {
    let wide = wide.min((ui.available_width() * 0.7).floor());
    Panel::right(Id::unique("side"))
        .exact_size(wide)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(PAPER.into()).stroke(edge))
        .show(ui, body);
}

pub(crate) fn rule(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 11.0), Sense::hover());
    let r = Rect::from_center_size(r.center().round(), vec2(r.width(), 3.0));
    ui.painter().rect_filled(r, 0.0, INK);
}

fn heading(ui: &mut Ui, name: &str, count: usize) {
    ui.label(theme::bold(format!("{name} {count}")).color(MUTED));
}

/// 나를 기다리는 직원 한 명. 버튼을 누르면 true.
fn ask_card(ui: &mut Ui, d: &Desk, w: Wait) -> bool {
    let (kind, text) = office_view::reason(d, w);
    let (word, fill) = match w {
        Wait::Approval => ("서류 보기", RED),
        Wait::Question => ("답하러 가기", RED),
        Wait::Done => ("보고 보기", GREEN),
        Wait::Trouble => ("살펴보기", CARD),
    };
    let card = theme::boxed(CARD).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            portrait(ui, d.employee.look(), 2.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::bold(&d.employee.name));
                    ui.label(small(kind).color(MUTED));
                });
                ui.add(Label::new(text).truncate());
            });
        });
        let right = Layout::right_to_left(Align::Center);
        let size = vec2(ui.available_width(), 32.0);
        ui.allocate_ui_with_layout(size, right, |ui| theme::button(ui, word, fill).clicked())
            .inner
    });
    card.inner
}

/// 온 보고서나 멈춘 회의. 버튼을 누르면 true.
fn meeting_card(ui: &mut Ui, view: &View, m: &Meeting) -> bool {
    let (kind, text, word) = match (&m.report, &m.pause) {
        (Some(r), _) if !r.title.is_empty() => ("검토 보고서", r.title.as_str(), "보고서 보기"),
        (Some(_), _) => ("검토 보고서", m.topic.as_str(), "보고서 보기"),
        (None, Some(Pause::Trouble(why))) => ("회의가 멈췄어요", why.as_str(), "회의실 가기"),
        _ => ("회의", m.topic.as_str(), "회의실 가기"),
    };
    let writer = m.people.first().map(|p| &p.id);
    let look = view
        .desks
        .iter()
        .find(|d| Some(&d.employee.id) == writer)
        .map(|d| d.employee.look());
    let card = theme::boxed(CARD).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            portrait(ui, look.unwrap_or(0), 2.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::bold("회의실"));
                    ui.label(small(kind).color(MUTED));
                });
                let line = text.lines().next().unwrap_or_default();
                ui.add(Label::new(line).truncate());
            });
        });
        let right = Layout::right_to_left(Align::Center);
        let size = vec2(ui.available_width(), 32.0);
        ui.allocate_ui_with_layout(size, right, |ui| theme::button(ui, word, GREEN).clicked())
            .inner
    });
    card.inner
}

/// 직원 한 줄. 아무 데나 누르면 채팅이 열림.
fn row(ui: &mut Ui, d: &Desk) -> Response {
    let (word, color) = chat_view::presence(&d.presence);
    let size = vec2(ui.available_width(), 46.0);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    let label = format!("{} · {word}", d.employee.name);
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, 0.0, CARD);
        ui.ctx()
            .set_cursor_icon(eframe::egui::CursorIcon::PointingHand);
    }
    let inside = UiBuilder::new().max_rect(rect.shrink2(vec2(4.0, 3.0)));
    ui.scope_builder(inside, |ui| {
        ui.horizontal(|ui| {
            portrait(ui, d.employee.look(), 2.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    ui.add(Label::new(theme::bold(&d.employee.name)).selectable(false));
                    if !matches!(
                        d.presence,
                        Presence::Working { .. } | Presence::Idle | Presence::Out
                    ) {
                        theme::badge(ui, word, color);
                    }
                });
                let doing = match &d.presence {
                    Presence::Working { doing: Some(t) } => t,
                    _ => &d.employee.role,
                };
                office_view::one_line(ui, doing, MUTED);
            });
        });
    });
    r
}

/// 층 하나의 엘리베이터 단추.
fn lift(ui: &mut Ui, f: &FloorView, here: bool, out: &mut Vec<BuildingOrder>) {
    let mut label = format!("{}층 {}", f.floor.number, f.name);
    if f.floor.closed {
        label += " · 문 닫음";
    } else if f.broken.is_some() {
        label += " · 열지 못함";
    } else if f.opening {
        label += " · 여는 중";
    } else if f.waiting > 0 {
        label += &format!(" · 기다리는 일 {}", f.waiting);
    }
    let (rect, r) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
    let (fill, color) = match () {
        () if here => (YELLOW, CARD),
        () if f.floor.closed => (TEAL, MIST),
        () => (PAPER, INK),
    };
    let p = ui.painter();
    p.rect_filled(rect, 0.0, INK);
    p.rect_filled(rect.shrink(4.0), 0.0, fill);
    if r.has_focus() || r.hovered() {
        let line = Stroke::new(2.0, CARD);
        p.rect_stroke(rect, 0.0, line, eframe::egui::StrokeKind::Outside);
    }
    let big = theme::thick_font(theme::TITLE);
    let number = f.floor.number.to_string();
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        number,
        big,
        color.into(),
    );
    if f.waiting > 0 && !here {
        let spot = Rect::from_min_size(rect.right_top() - vec2(9.0, 7.0), vec2(18.0, 18.0));
        p.rect_filled(spot, 0.0, INK);
        p.rect_filled(spot.shrink(2.0), 0.0, RED);
        let font = FontId::proportional(theme::SMALL);
        let count = f.waiting.min(9).to_string();
        p.text(
            spot.center(),
            Align2::CENTER_CENTER,
            count,
            font,
            CARD.into(),
        );
    }
    if r.on_hover_text(small(&label)).clicked() {
        let id = f.floor.id.clone();
        out.push(if f.floor.closed {
            BuildingOrder::Reopen(id)
        } else {
            BuildingOrder::GoTo(id)
        });
    }
}

/// 회사를 들였으면 true.
fn move_in_form(ui: &mut Ui, m: &mut MoveIn, out: &mut Vec<BuildingOrder>) -> bool {
    field(ui, "일할 폴더", &mut m.folder);
    if theme::button(ui, "폴더 고르기", SHADE).clicked() && m.picking.is_none() {
        m.picking = Some(pick_folder(ui.ctx().clone()));
    }
    if let Some(rx) = &m.picking
        && let Ok(found) = rx.try_recv()
    {
        m.picking = None;
        if let Some(p) = found {
            m.folder = p.display().to_string();
            if m.name.trim().is_empty()
                && let Some(name) = p.file_name()
            {
                m.name = name.to_string_lossy().into();
            }
        }
    }
    field(ui, "회사 이름", &mut m.name);
    ui.add_space(8.0);
    let ready = !m.name.trim().is_empty() && !m.folder.trim().is_empty();
    if !go(ui, "들이기", ready) {
        return false;
    }
    out.push(BuildingOrder::MoveIn {
        name: m.name.trim().into(),
        folder: m.folder.trim().into(),
    });
    true
}

fn dialog(
    ui: &mut Ui,
    id: &str,
    title: &str,
    keep: &mut bool,
    body: impl FnOnce(&mut Ui, &mut bool),
) {
    let shown = Modal::new(Id::unique(id))
        .frame(theme::boxed(PAPER).inner_margin(Margin::same(18)))
        .show(ui.ctx(), |ui| {
            ui.set_width(380.0);
            ui.horizontal(|ui| {
                ui.label(theme::title(title));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::button(ui, "그만두기", CARD).clicked() {
                        *keep = false;
                    }
                });
            });
            body(ui, keep);
        });
    // 쓰던 것을 잃지 않게 바깥을 눌러서는 닫히지 않음
    let escape = ui.input(|i| i.key_pressed(eframe::egui::Key::Escape));
    // 목록이 펼쳐져 있으면 목록만 닫음
    if escape && shown.is_top_modal && !shown.any_popup_open {
        *keep = false;
    }
}

fn field(ui: &mut Ui, name: &str, value: &mut String) {
    let label = ui.label(small(name).color(MUTED));
    ui.add(
        TextEdit::singleline(value)
            .margin(Margin::symmetric(10, 7))
            .desired_width(f32::INFINITY),
    )
    .labelled_by(label.id);
}

fn go(ui: &mut Ui, text: &str, ready: bool) -> bool {
    ui.add_enabled_ui(ready, |ui| theme::button(ui, text, GREEN).clicked())
        .inner
}

/// 화면이 멈추지 않게 따로 돌림.
fn pick_folder(ctx: eframe::egui::Context) -> Receiver<Option<PathBuf>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(rfd::FileDialog::new().pick_folder());
        ctx.request_repaint();
    });
    rx
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod account_tests;

#[cfg(test)]
mod inbox_tests;

#[cfg(test)]
mod report_tests;

#[cfg(test)]
mod staff_tests;

#[cfg(test)]
mod still_tests;

#[cfg(test)]
mod theme_tests;
