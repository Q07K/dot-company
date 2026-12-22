//! 인사팀. 명부에서 고르거나 새로 채용하고, 직원의 정보와 직무의 지시 글을 고침.

use crate::{
    chat_view,
    office_view::{one_line, portrait},
    shell::rule,
    theme::{self, CARD, EDGE, GREEN, INK, MUTED, NIGHT, PAPER, RED, SAND, STONE, Tint, small},
    tools_view,
};
use dot_core::{
    building::ToolsView,
    company::{Desk, Order, Presence, View},
    employee::{EmployeeId, Job, Profile},
    themes::LOOKS,
    tools::ToolId,
};
use eframe::egui::{
    Align, Frame, Label, Layout, Margin, Panel, Rect, Role, ScrollArea, Sense, TextEdit, Ui,
    UiBuilder, WidgetInfo, pos2, vec2,
};
use std::collections::{BTreeSet, HashMap};

const GAP: f32 = 14.0;
/// 이보다 좁으면 직무 칸을 가운데 칸의 맨 아래에 둠.
const THREE: f32 = 1080.0;

/// 채용한 차례로 권하는 이름. 얼굴의 차례와 같음.
const NAMES: [&str; LOOKS] = [
    "민트", "팥", "메밀", "콩", "호두", "보리", "두부", "수수", "율무", "참깨", "쑥", "귀리",
];

/// 새로 올 직원에게 권하는 것. 아무도 쓰지 않는 모습과 이름부터 권함.
pub fn newcomer(view: &View) -> Profile {
    let desks = &view.desks;
    let worn = |n: &usize| desks.iter().any(|d| d.employee.look() % LOOKS == *n);
    let next = (desks.len()..desks.len() + LOOKS).map(|n| n % LOOKS);
    let look = next.clone().find(|n| !worn(n));
    let look = look.unwrap_or(desks.len() % LOOKS);
    let taken = |n: &&&str| desks.iter().any(|d| d.employee.name == **n);
    let mut names = NAMES.iter().skip(look).chain(&NAMES);
    let name = names.find(|n| !taken(n)).copied().unwrap_or_default();
    Profile {
        name: name.into(),
        look,
        role: view
            .jobs
            .first()
            .map(|j| j.name.clone())
            .unwrap_or_default(),
        ..Profile::default()
    }
}

/// 아직 아무도 쓰지 않은 아이디. 화면에는 보이지 않음.
pub fn free_id(view: &View) -> EmployeeId {
    let taken = |id: &EmployeeId| {
        let here = view.desks.iter().any(|d| d.employee.id == *id);
        here || view.former.contains(id)
    };
    let mut ids = (1..).filter_map(|n| EmployeeId::new(&format!("staff-{n}")));
    ids.find(|id| !taken(id)).expect("번호는 끝이 없음")
}

pub enum StaffAction {
    Order(Order),
    /// 직원의 채팅을 엶.
    Visit(EmployeeId),
    /// 채팅의 입력 칸에 남겨 둘 말.
    Draft(EmployeeId, String),
    ToolRoom(ToolId),
}

/// 되묻는 중인 것.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asking {
    Leave,
    Fire,
}

/// 한 층의 인사팀에서 쓰던 것.
#[derive(Default)]
pub struct Staff {
    /// 고른 직원. 없거나 명부에 없으면 채용 지원서를 보임.
    pick: Option<EmployeeId>,
    at_work_only: bool,
    new: Option<Profile>,
    /// 새 직원의 첫 업무.
    task: String,
    /// 아직 저장하지 않은 것.
    edits: HashMap<EmployeeId, Profile>,
    asking: Option<Asking>,
    jobs: Jobs,
}

/// 직무 칸에서 쓰던 것.
#[derive(Default)]
struct Jobs {
    /// 고치는 중인 지시 글.
    texts: HashMap<String, String>,
    new: Option<Job>,
    /// 방금 지운 직무.
    dropped: Option<String>,
}

impl Staff {
    fn go(&mut self, pick: Option<EmployeeId>) {
        self.pick = pick;
        self.asking = None;
    }

    /// 가운데 칸에 보이는 것.
    fn profile(&self, view: &View, desk: Option<&Desk>) -> Profile {
        match desk {
            Some(d) => {
                let edit = self.edits.get(&d.employee.id).cloned();
                edit.unwrap_or_else(|| d.employee.profile())
            }
            None => self.new.clone().unwrap_or_else(|| newcomer(view)),
        }
    }

    /// 지운 직무로 채용하거나 저장해 되살리지 않게 함.
    fn let_go_of_dropped(&mut self, view: &View) {
        let Some(gone) = self.jobs.dropped.take() else {
            return;
        };
        let mut left = view.jobs.iter().filter(|j| j.name != gone);
        let first = left.next().map(|j| j.name.clone()).unwrap_or_default();
        if let Some(p) = self.new.as_mut().filter(|p| p.role == gone) {
            p.role = first;
        }
        for d in &view.desks {
            let edit = self.edits.get_mut(&d.employee.id);
            if let Some(p) = edit.filter(|p| p.role == gone) {
                p.role = d.employee.role.clone();
            }
        }
    }

    #[cfg(test)]
    pub fn is_dirty(&self, id: &EmployeeId) -> bool {
        self.edits.contains_key(id)
    }
}

pub fn staff_room(ui: &mut Ui, view: &View, tools: &ToolsView, s: &mut Staff) -> Vec<StaffAction> {
    let mut out = vec![];
    let whole = ui.available_rect_before_wrap();
    ui.painter().rect_filled(whole, 0.0, NIGHT);
    let r = whole.shrink(GAP);
    let three = r.width() >= THREE;
    let left = if three {
        (r.width() * 0.26).clamp(290.0, 380.0)
    } else {
        262.0
    };
    let right = (r.width() * 0.28).clamp(300.0, 440.0).round();
    let left = left.round();
    let list = Rect::from_min_max(r.min, pos2(r.left() + left, r.bottom()));
    let job = Rect::from_min_max(pos2(r.right() - right, r.top()), r.max);
    let end = if three { job.left() - GAP } else { r.right() };
    let form = Rect::from_min_max(pos2(list.right() + GAP, r.top()), pos2(end, r.bottom()));
    let sheet = |ui: &mut Ui, name: &str, at: Rect, body: &mut dyn FnMut(&mut Ui)| {
        let place = UiBuilder::new().id_salt(name).max_rect(at);
        ui.scope_builder(place, |ui| theme::sheet(ui, body));
    };
    sheet(ui, "roster", list, &mut |ui| roster(ui, view, tools, s));
    let desk = view
        .desks
        .iter()
        .find(|d| Some(&d.employee.id) == s.pick.as_ref());
    let id = desk.map_or("", |d| d.employee.id.as_str());
    // 되돌리기 기록이 다른 직원과 섞이지 않게 직원마다 다른 범위를 씀
    sheet(ui, "form", form, &mut |ui| {
        ui.push_id(id, |ui| match desk {
            Some(d) => employee(ui, view, d, tools, !three, s, &mut out),
            None => application(ui, view, tools, !three, s, &mut out),
        });
    });
    if three {
        let mut p = s.profile(view, desk);
        let role = p.role.clone();
        sheet(ui, "job", job, &mut |ui| {
            job_part(ui, view, &mut p.role, true, &mut s.jobs, &mut out);
        });
        if p.role != role {
            match desk {
                Some(d) => {
                    s.edits.insert(d.employee.id.clone(), p);
                }
                None => s.new = Some(p),
            }
        }
    }
    s.let_go_of_dropped(view);
    out
}

// ---------------------------------------------------------------- 명부

fn in_meeting(view: &View, d: &Desk) -> bool {
    let open = view.meetings.iter().filter(|m| m.is_open());
    open.into_iter().any(|m| m.has(&d.employee.id))
}

/// 명부와 정보 칸에 보일 상태.
fn state(view: &View, d: &Desk) -> (&'static str, Tint) {
    let calm = matches!(d.presence, Presence::Idle | Presence::Working { .. });
    if calm && in_meeting(view, d) {
        return ("회의 중", STONE);
    }
    chat_view::presence(&d.presence)
}

fn roster(ui: &mut Ui, view: &View, tools: &ToolsView, s: &mut Staff) {
    let foot = above(10);
    Panel::bottom("roster foot")
        .show_separator_line(false)
        .frame(foot)
        .show(ui, |ui| {
            if theme::button(ui, "새 직원 채용", GREEN).clicked() {
                s.go(None);
            }
        });
    let here = |d: &&Desk| d.presence != Presence::Out;
    let count = view.desks.iter().filter(here).count();
    ui.label(theme::bold("직원 명부").color(MUTED));
    ui.horizontal(|ui| {
        for (word, n, only) in [("전체", view.desks.len(), false), ("출근", count, true)] {
            let fill = if s.at_work_only == only { SAND } else { CARD };
            if theme::button(ui, &format!("{word} {n}"), fill).clicked() {
                s.at_work_only = only;
            }
        }
    });
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        theme::keep_bar_room(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        let only = s.at_work_only;
        let mut shown = view.desks.iter().filter(|d| !only || here(d)).peekable();
        if shown.peek().is_none() {
            let text = if only {
                "출근한 직원이 없어요"
            } else {
                "아직 직원이 없어요"
            };
            ui.label(small(text).color(MUTED));
        }
        for d in shown {
            let on = s.pick.as_ref() == Some(&d.employee.id);
            if row(ui, view, d, tools, on) {
                s.go(Some(d.employee.id.clone()));
            }
        }
    });
}

/// 직원 한 줄. 아무 데나 누르면 고름.
fn row(ui: &mut Ui, view: &View, d: &Desk, tools: &ToolsView, on: bool) -> bool {
    let e = &d.employee;
    let (word, color) = state(view, d);
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
    let label = format!("{} · {word}", e.name);
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &label));
    let p = ui.painter();
    if on {
        p.rect_filled(rect, 0.0, SAND);
    } else if r.hovered() || r.has_focus() {
        p.rect_filled(rect, 0.0, CARD);
    }
    let line = Rect::from_min_max(rect.left_bottom() - vec2(0.0, 2.0), rect.max);
    p.rect_filled(line, 0.0, EDGE);
    if r.hovered() {
        ui.ctx()
            .set_cursor_icon(eframe::egui::CursorIcon::PointingHand);
    }
    let inside = rect.shrink2(vec2(6.0, 5.0));
    // 줄의 자리는 위에서 이미 잡았으므로, 안에 그린 것이 다음 줄을 당기거나 밀지 않게 함
    let mut ui = ui.new_child(UiBuilder::new().max_rect(inside));
    ui.horizontal(|ui| {
        portrait(ui, e.look(), 2.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let tag = Layout::right_to_left(Align::Center);
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 26.0), tag, |ui| {
                theme::badge(ui, word, color);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let away = d.presence == Presence::Out;
                    let name = theme::bold(&e.name).color(if away { MUTED } else { INK });
                    ui.add(Label::new(name).truncate().selectable(false));
                });
            });
            let tool = tools.tools.name(&e.profile().tool).to_string();
            one_line(ui, &format!("{} · {tool}", e.role), MUTED);
        });
    });
    r.clicked()
}

// ---------------------------------------------------------------- 가운데

/// 새 직원의 채용 지원서.
fn application(
    ui: &mut Ui,
    view: &View,
    tools: &ToolsView,
    with_job: bool,
    s: &mut Staff,
    out: &mut Vec<StaffAction>,
) {
    let mut p = s.new.take().unwrap_or_else(|| newcomer(view));
    let mut task = std::mem::take(&mut s.task);
    let mut trouble = None;
    ui.horizontal(|ui| {
        ui.set_min_height(30.0);
        ui.label(theme::title("채용 지원서"));
    });
    rule(ui);
    let (mut join, mut start) = (false, false);
    foot(ui, 34.0, |ui| {
        // 도구를 쓸 수 있는지는 위의 칸을 그려야 알지만, 아래 줄을 먼저 그려야 자리가 정해짐
        trouble = tools_view::trouble(tools, &p.tool, p.model.as_deref());
        let ready = trouble.is_none() && filled(&p);
        if theme::button(ui, "도구실에서 보기", CARD).clicked() {
            out.push(StaffAction::ToolRoom(p.tool.clone()));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            start = go(ui, "채용하고 출근", GREEN, ready);
            join = go(ui, "직원만 등록", CARD, ready);
        });
    });
    page(ui, |ui| {
        fields(ui, view, tools, &mut p);
        ui.add_space(6.0);
        let label = ui.label(small("첫 업무").color(MUTED));
        ui.add(
            TextEdit::multiline(&mut task)
                .hint_text(theme::small("비워 두어도 돼요").color(EDGE))
                .margin(Margin::symmetric(10, 7))
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label.id);
        say(ui, "직원만 등록하면 첫 업무는 채팅 입력 칸에 남겨 둬요");
        if with_job {
            job_box(ui, view, &mut p.role, &mut s.jobs, out);
        }
    });
    if !(join || start) {
        // 손대지 않은 것은 두지 않음. 명부가 바뀌면 권하는 것도 바뀌어야 함
        s.new = Some(p).filter(|p| *p != newcomer(view));
        s.task = task;
        return;
    }
    let id = free_id(view);
    let task = task.trim().to_string();
    out.push(StaffAction::Order(Order::Hire {
        id: id.clone(),
        profile: trimmed(p),
    }));
    s.go(Some(id.clone()));
    if !start {
        if !task.is_empty() {
            out.push(StaffAction::Draft(id, task));
        }
        return;
    }
    out.push(StaffAction::Order(Order::ClockIn(id.clone())));
    if !task.is_empty() {
        let to = id.clone();
        out.push(StaffAction::Order(Order::Say { to, text: task }));
    }
    out.push(StaffAction::Visit(id));
}

/// 명부에서 고른 직원의 정보.
fn employee(
    ui: &mut Ui,
    view: &View,
    d: &Desk,
    tools: &ToolsView,
    with_job: bool,
    s: &mut Staff,
    out: &mut Vec<StaffAction>,
) {
    let id = d.employee.id.clone();
    let saved = d.employee.profile();
    let mut p = s.edits.remove(&id).unwrap_or_else(|| saved.clone());
    let (busy, meets) = (d.presence.is_busy(), in_meeting(view, d));
    match s.asking {
        Some(Asking::Leave) if !busy => s.asking = None,
        Some(Asking::Fire) if busy || meets => s.asking = None,
        _ => {}
    }
    ui.horizontal(|ui| {
        ui.set_min_height(30.0);
        let (word, color) = state(view, d);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            theme::badge(ui, word, color);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(theme::title(&d.employee.name)).truncate());
            });
        });
    });
    rule(ui);
    let moves = !p.work().same_talk(&saved.work());
    let trouble = tools_view::trouble(tools, &p.tool, p.model.as_deref()).filter(|_| moves);
    let new = trimmed(p.clone());
    let dirty = new != saved;
    let (text, color) = match s.asking {
        Some(Asking::Leave) => ("지금 퇴근하면 하던 일이 중간에 끊겨요".into(), RED),
        Some(Asking::Fire) => {
            let name = &d.employee.name;
            let text = format!(
                "{name} 직원을 해고할까요? 명부에서 빠지고 되돌릴 수 없어요. 채팅 기록 파일은 남아요"
            );
            (text, RED)
        }
        None => match &d.failed {
            Some(why) if !dirty => (format!("출근하지 못했어요: {why}"), RED),
            _ => {
                let waits = d.employee.next.is_some();
                let same = (&p.engine, &p.effort) == (&saved.engine, &saved.effort);
                let text = match () {
                    () if !moves && !same => {
                        "아직 저장하지 않았어요. 저장하면 다음 출근부터 적용돼요. 하던 대화는 이어 가요"
                    }
                    () if !dirty && waits => {
                        "새로 고른 것은 다음 출근부터 적용돼요. 지금은 전에 고른 것으로 일하고 있어요"
                    }
                    () => note(dirty, moves, busy, meets),
                };
                (text.into(), MUTED)
            }
        },
    };
    foot(ui, 74.0, |ui| {
        ui.vertical(|ui| {
            // 글이 한 줄이든 두 줄이든 버튼의 자리는 같음
            let size = vec2(ui.available_width(), 36.0);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let mut inside = ui.new_child(UiBuilder::new().max_rect(rect));
            inside.set_clip_rect(rect.intersect(inside.clip_rect()));
            inside.add(Label::new(small(text).color(color)).wrap());
            ui.horizontal(|ui| match s.asking {
                Some(a) => {
                    // 두 번 눌러도 답이 되지 않게, 누른 자리에는 그만두는 버튼이 옴
                    let (stay, word, order) = match a {
                        Asking::Leave => (
                            "계속 일하게 두기",
                            "퇴근시키기",
                            Order::ClockOut(id.clone()),
                        ),
                        Asking::Fire => ("그만두기", "해고하기", Order::Fire(id.clone())),
                    };
                    if theme::button(ui, stay, CARD).clicked() {
                        s.asking = None;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::button(ui, word, RED).clicked() {
                            s.asking = None;
                            out.push(StaffAction::Order(order));
                        }
                    });
                }
                None => {
                    if go(ui, "해고", CARD, !busy && !meets) {
                        s.asking = Some(Asking::Fire);
                    }
                    if d.presence == Presence::Out || d.failed.is_some() {
                        // 저장하지 않은 것을 빼고 출근하지 않게 함
                        if go(ui, "출근", CARD, !dirty) {
                            out.push(StaffAction::Order(Order::ClockIn(id.clone())));
                        }
                    } else if theme::button(ui, "퇴근", CARD).clicked() {
                        if busy {
                            s.asking = Some(Asking::Leave);
                        } else {
                            out.push(StaffAction::Order(Order::ClockOut(id.clone())));
                        }
                    }
                    if theme::button(ui, "채팅 열기", CARD).clicked() {
                        out.push(StaffAction::Visit(id.clone()));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if go(ui, "저장", GREEN, dirty && filled(&p) && trouble.is_none()) {
                            p = new.clone();
                            out.push(StaffAction::Order(Order::Edit {
                                id: id.clone(),
                                profile: new,
                            }));
                        }
                        if go(ui, "되돌리기", CARD, dirty) {
                            p = saved.clone();
                        }
                    });
                }
            });
        });
    });
    page(ui, |ui| {
        fields(ui, view, tools, &mut p);
        ui.add_space(6.0);
        if theme::button(ui, "도구실에서 보기", CARD).clicked() {
            out.push(StaffAction::ToolRoom(p.tool.clone()));
        }
        if with_job {
            job_box(ui, view, &mut p.role, &mut s.jobs, out);
        }
    });
    if p != saved {
        s.edits.insert(id, p);
    }
}

fn note(dirty: bool, moves: bool, busy: bool, meets: bool) -> &'static str {
    match () {
        () if moves => {
            "다음 출근부터 새 도구나 모델로 새 대화로 시작해요. 지난 채팅은 그대로 보여요"
        }
        () if dirty => "아직 저장하지 않았어요. 저장하면 다음 출근부터 적용돼요",
        () if meets => "고친 것은 다음 출근부터 적용돼요. 회의가 끝나기 전에는 해고할 수 없어요",
        () if busy => "고친 것은 다음 출근부터 적용돼요. 하던 일이 끝나기 전에는 해고할 수 없어요",
        () => "고친 것은 다음 출근부터 적용돼요",
    }
}

/// 채용할 때와 고칠 때 같이 쓰는 칸.
fn fields(ui: &mut Ui, view: &View, tools: &ToolsView, p: &mut Profile) {
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            portrait(ui, p.look, 5.0);
            if theme::button(ui, "모습 바꾸기", CARD).clicked() {
                p.look = (p.look + 1) % LOOKS;
            }
        });
        ui.add_space(6.0);
        ui.vertical(|ui| {
            field(ui, "이름", &mut p.name, f32::INFINITY);
            ui.label(small("직무").color(MUTED));
            if view.jobs.is_empty() {
                say(ui, "먼저 직무 칸에서 새 직무를 적어 주세요");
            }
            ui.horizontal_wrapped(|ui| {
                for j in &view.jobs {
                    let fill = if p.role == j.name { SAND } else { CARD };
                    if theme::button(ui, &j.name, fill).clicked() {
                        p.role = j.name.clone();
                    }
                }
            });
        });
    });
    ui.add_space(6.0);
    tools_view::choose(ui, tools, p);
    ui.add_space(6.0);
    let label = ui.label(small("부서").color(MUTED));
    let depts: BTreeSet<&str> = view.desks.iter().map(|d| &*d.employee.dept).collect();
    ui.horizontal_wrapped(|ui| {
        ui.add(
            TextEdit::singleline(&mut p.dept)
                .hint_text(small("없음").color(EDGE))
                .margin(Margin::symmetric(10, 6))
                .desired_width(130.0),
        )
        .labelled_by(label.id);
        for name in depts.into_iter().filter(|d| !d.is_empty()) {
            let fill = if p.dept == name { SAND } else { CARD };
            if theme::button(ui, name, fill).clicked() {
                p.dept = name.into();
            }
        }
    });
    ui.add_space(6.0);
    ui.label(small("결재 기준").color(MUTED));
    let setup = tools.tools.setup(&p.tool);
    ui.add_enabled_ui(setup.is_some(), |ui| {
        ui.horizontal(|ui| {
            for (word, always) in [("도구 설정대로", false), ("매번 묻기", true)] {
                let on = setup.is_some() && p.ask_always == always;
                let fill = if on { SAND } else { CARD };
                let r = theme::button(ui, word, fill);
                // 모델에도 같은 이름의 버튼이 있음
                r.widget_info(|| {
                    let name = format!("결재 기준: {word}");
                    WidgetInfo::selected(Role::Button, setup.is_some(), on, name)
                });
                if r.clicked() {
                    p.ask_always = always;
                }
            }
        });
    });
    let text = match setup {
        None => "이 도구의 결재 기준은 앱이 정할 수 없어요",
        Some(_) if p.ask_always => "고치거나 실행할 때마다 나에게 물어요",
        Some(s) if s.ask_always => "도구실에서 매번 묻기로 정해 두었어요",
        Some(_) => "도구에 정해 둔 기준을 따라요",
    };
    ui.add(Label::new(small(text).color(MUTED)).truncate());
}

fn filled(p: &Profile) -> bool {
    !p.name.trim().is_empty() && !p.role.trim().is_empty()
}

fn trimmed(mut p: Profile) -> Profile {
    p.name = p.name.trim().into();
    p.dept = p.dept.trim().into();
    p
}

/// 칸의 맨 아래에 늘 같은 자리로 있는 줄.
fn foot(ui: &mut Ui, tall: f32, body: impl FnOnce(&mut Ui)) {
    Panel::bottom("staff foot")
        .exact_size(tall + 10.0)
        .show_separator_line(false)
        .frame(above(10))
        .show(ui, |ui| {
            ui.horizontal(body);
        });
}

fn page(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    ScrollArea::vertical()
        .id_salt("staff page")
        .auto_shrink(false)
        .show(ui, |ui| {
            theme::keep_bar_room(ui);
            body(ui);
            ui.add_space(4.0);
        });
}

fn field(ui: &mut Ui, name: &str, value: &mut String, wide: f32) {
    let label = ui.label(small(name).color(MUTED));
    ui.add(
        TextEdit::singleline(value)
            .margin(Margin::symmetric(10, 7))
            .desired_width(wide),
    )
    .labelled_by(label.id);
}

fn say(ui: &mut Ui, text: &str) {
    ui.add(Label::new(small(text).color(MUTED)).wrap());
}

fn go(ui: &mut Ui, text: &str, fill: Tint, ready: bool) -> bool {
    ui.add_enabled_ui(ready, |ui| theme::button(ui, text, fill).clicked())
        .inner
}

// ---------------------------------------------------------------- 직무

/// 좁은 창에서 가운데 칸 안에 넣은 직무 칸.
fn job_box(ui: &mut Ui, view: &View, role: &mut String, s: &mut Jobs, out: &mut Vec<StaffAction>) {
    ui.add_space(12.0);
    theme::boxed(PAPER).show(ui, |ui| {
        ui.set_height(220.0);
        ui.set_width(ui.available_width());
        job_part(ui, view, role, false, s, out);
    });
}

/// 고른 직무의 지시 글과 그 직무로 일하는 직원.
fn job_part(
    ui: &mut Ui,
    view: &View,
    role: &mut String,
    tall: bool,
    s: &mut Jobs,
    out: &mut Vec<StaffAction>,
) {
    let users: Vec<_> = view
        .desks
        .iter()
        .filter(|d| d.employee.role == *role)
        .collect();
    Panel::bottom("job foot")
        .show_separator_line(false)
        .frame(above(8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if go(ui, "새 직무", CARD, s.new.is_none()) {
                    s.new = Some(Job {
                        name: String::new(),
                        text: String::new(),
                    });
                }
                let known = view.jobs.iter().any(|j| j.name == *role);
                let free = known && users.is_empty() && s.new.is_none();
                if go(ui, "직무 지우기", CARD, free) {
                    s.texts.remove(role);
                    s.dropped = Some(role.clone());
                    out.push(StaffAction::Order(Order::DropJob(role.clone())));
                }
            });
        });
    if let Some(job) = s.new.take() {
        s.new = new_job(ui, view, job, role, out);
        return;
    }
    let Some(job) = view.jobs.iter().find(|j| j.name == *role) else {
        return;
    };
    let old = s.texts.remove(role);
    let editing = old.is_some();
    let (mut edit, mut save, mut stop) = (false, false, false);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if editing {
                save = named(ui, "저장", "직무 저장", GREEN);
                stop = named(ui, "그만두기", "직무 고치기 그만두기", CARD);
            } else {
                edit = theme::button(ui, "고치기", CARD).clicked();
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let text = theme::bold(format!("직무 · {role}")).color(MUTED);
                ui.add(Label::new(text).truncate());
            });
        });
    });
    let mut text = old.unwrap_or_else(|| job.text.clone());
    if tall {
        let half = (ui.available_height() * 0.45).round();
        ui.allocate_ui(vec2(ui.available_width(), half), |ui| {
            ui.set_min_height(half);
            words(ui, role, editing, &mut text);
        });
        ui.label(theme::bold(format!("이 직무로 일하는 직원 {}", users.len())).color(MUTED));
        ScrollArea::vertical()
            .id_salt("job users")
            .auto_shrink(false)
            .show(ui, |ui| {
                theme::keep_bar_room(ui);
                for d in users {
                    ui.horizontal(|ui| {
                        portrait(ui, d.employee.look(), 1.0);
                        one_line(ui, &d.employee.name, INK);
                    });
                }
            });
    } else {
        Panel::bottom("job users")
            .show_separator_line(false)
            .frame(above(6))
            .show(ui, |ui| one_line(ui, &who(&users), MUTED));
        words(ui, role, editing, &mut text);
    }
    if save {
        out.push(StaffAction::Order(Order::SaveJob(Job {
            name: role.clone(),
            text: text.trim().into(),
        })));
    } else if edit || (editing && !stop) {
        s.texts.insert(role.clone(), text);
    }
}

fn above(top: i8) -> Frame {
    Frame::new().inner_margin(Margin {
        top,
        ..Margin::ZERO
    })
}

fn who(users: &[&Desk]) -> String {
    let names: Vec<_> = users.iter().take(3).map(|d| &*d.employee.name).collect();
    let more = match users.len().saturating_sub(3) {
        0 => String::new(),
        n => format!(" 외 {n}명"),
    };
    match names.is_empty() {
        true => "이 직무로 일하는 직원이 없어요".into(),
        false => format!("이 직무로 일하는 직원: {}{more}", names.join(", ")),
    }
}

/// 보이는 글과 다른 이름을 붙인 버튼. 한 화면에 같은 글의 버튼이 둘일 때 씀.
fn named(ui: &mut Ui, text: &str, name: &str, fill: Tint) -> bool {
    let r = theme::button(ui, text, fill);
    r.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    r.clicked()
}

/// 지시 글. 읽을 때와 고칠 때 자리가 같음.
fn words(ui: &mut Ui, job: &str, editing: bool, text: &mut String) {
    let size = ui.available_size();
    ScrollArea::vertical()
        .id_salt(("job text", job))
        .auto_shrink(false)
        .max_height(size.y)
        .show(ui, |ui| {
            theme::keep_bar_room(ui);
            if editing {
                let edit = TextEdit::multiline(text)
                    .margin(Margin::symmetric(8, 6))
                    .min_size(vec2(0.0, size.y - 8.0))
                    .desired_width(f32::INFINITY);
                let e = ui.add(edit);
                e.widget_info(|| {
                    let mut info = WidgetInfo::labeled(Role::MultilineTextInput, true, "지시 글");
                    info.current_text_value = Some(text.clone());
                    info
                });
            } else if text.trim().is_empty() {
                say(ui, "아직 지시한 것이 없어요. 고치기를 눌러 적어 주세요");
            } else {
                ui.add(Label::new(text.as_str()).wrap());
            }
        });
}

/// 아직 더하지 않은 새 직무. 더하면 지금 보는 사람의 직무로 골라 둠. 저장은 사람이 누름.
fn new_job(
    ui: &mut Ui,
    view: &View,
    mut job: Job,
    role: &mut String,
    out: &mut Vec<StaffAction>,
) -> Option<Job> {
    let name = job.name.trim().to_string();
    let taken = view.jobs.iter().any(|j| j.name == name);
    let (mut add, mut stop) = (false, false);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            add = go(ui, "더하기", GREEN, !name.is_empty() && !taken);
            stop = named(ui, "그만두기", "새 직무 그만두기", CARD);
            let edit = TextEdit::singleline(&mut job.name)
                .hint_text(small("직무 이름").color(EDGE))
                .margin(Margin::symmetric(8, 5))
                .desired_width(f32::INFINITY);
            let e = ui.add(edit);
            e.widget_info(|| {
                let mut info = WidgetInfo::labeled(Role::TextInput, true, "직무 이름");
                info.current_text_value = Some(job.name.clone());
                info
            });
        });
    });
    words(ui, "", true, &mut job.text);
    if add {
        out.push(StaffAction::Order(Order::SaveJob(Job {
            name: name.clone(),
            text: job.text.trim().into(),
        })));
        *role = name;
    }
    (!add && !stop).then_some(job)
}
