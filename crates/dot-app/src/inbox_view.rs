//! 결재함. 나를 기다리는 일을 서류처럼 한 장씩 봄.

use crate::{
    approval_card,
    art::{self, VISITOR},
    office_view::last_words,
    report_view::{self, Act, Draft, Slip},
    theme::{self, CARD, GREEN, INK, MUTED, RED, SHADE, WOOD, small},
};
use dot_core::{
    chat::Item,
    claude::Ask,
    company::{Desk, Order, View, Wait},
    employee::EmployeeId,
    hooks::{Answer, AskId},
    meeting::Meeting,
    themes::Theme,
    tools::Tools,
};
use eframe::egui::{
    Align, Align2, Color32, FontId, Label, Layout, Margin, Rect, Role, ScrollArea, Sense, Stroke,
    TextEdit, TextureHandle, TextureOptions, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

/// 서류 한 장. 기다리는 까닭이 바뀌면 다른 서류임.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Ask(AskId),
    /// 직원이 몇 번째로 마친 일의 보고인지.
    Report(EmployeeId, u64),
    Staff(EmployeeId, Wait),
    Meeting(u32),
}

#[derive(Clone, Copy)]
pub enum About<'a> {
    /// 직원의 순서, 직원, 까닭.
    Staff(usize, &'a Desk, Wait),
    Meeting(&'a Meeting),
}

pub struct Paper<'a> {
    pub key: Key,
    since: Option<Instant>,
    pub about: About<'a>,
}

/// 이 회사에서 나를 기다리는 것. 오래 기다린 것부터. 직원 한 명에 한 장.
/// 기다리는 일을 세거나 보이는 곳은 모두 이것을 씀.
pub fn papers(view: &View) -> Vec<Paper<'_>> {
    let desks = view.desks.iter();
    let mut all: Vec<_> = desks
        .filter_map(|d| {
            let wait = d.waits()?;
            Some(Paper {
                key: key(d, wait),
                since: d.since,
                about: About::Staff(d.employee.look(), d, wait),
            })
        })
        .collect();
    // 막 기다리기 시작한 직원은 아직 때가 없음
    all.sort_by_key(|p| (p.since.is_none(), p.since));
    let calls = view.meetings.iter().filter(|m| m.calls_me());
    all.extend(calls.map(|m| Paper {
        key: Key::Meeting(m.number),
        since: None,
        about: About::Meeting(m),
    }));
    all
}

/// 직원이 지금 내미는 서류.
pub fn key(d: &Desk, wait: Wait) -> Key {
    if wait == Wait::Done {
        return Key::Report(d.employee.id.clone(), d.chat.turns());
    }
    let ask = d.chat.open_ask().filter(|_| wait == Wait::Approval);
    ask.map_or_else(|| Key::Staff(d.employee.id.clone(), wait), Key::Ask)
}

pub enum InboxAction {
    None,
    Order(Order),
    /// 직원의 채팅을 엶.
    Visit(EmployeeId),
    MeetingRoom,
}

#[derive(Default)]
pub struct Inbox {
    /// 맨 앞에 둔 서류. 다른 서류가 오가도 바뀌지 않음.
    front: Option<Key>,
    /// "나중에"를 누른 차례.
    later: Vec<Key>,
    /// 거절하면서 할 말. 칸을 연 결재만 있음.
    words: HashMap<AskId, String>,
    /// 보고서마다 적던 말.
    drafts: HashMap<(EmployeeId, u64), Draft>,
    /// 지금 서류가 앞에 온 때와 마지막으로 그린 때.
    shown: Option<(Key, f64, u64)>,
    face: Option<(Arc<Theme>, usize, TextureHandle)>,
}

impl Inbox {
    pub fn put_first(&mut self, key: Key) {
        self.front = Some(key);
    }

    /// 볼 차례대로 놓음. 사라진 서류에 남은 것도 버림.
    fn arrange(&mut self, papers: &mut [Paper]) {
        let here = |k: &Key| papers.iter().any(|p| p.key == *k);
        self.later.retain(here);
        self.words.retain(|id, _| here(&Key::Ask(*id)));
        self.drafts
            .retain(|(id, turn), _| here(&Key::Report(id.clone(), *turn)));
        self.front = self.front.take().filter(here);
        let place = |p: &Paper| self.later.iter().position(|k| *k == p.key);
        papers.sort_by_key(|p| (self.front.as_ref() != Some(&p.key), place(p)));
        self.front = papers.first().map(|p| p.key.clone());
    }

    /// 앞 서류가 바뀐 직후의 누름은 앞의 것을 누르려던 것일 수 있음. 방을 나갔다 와도 다시 셈.
    fn settled(&mut self, ui: &Ui, key: &Key) -> bool {
        let (now, frame) = (ui.input(|i| i.time), ui.ctx().cumulative_frame_nr());
        let since = match &self.shown {
            Some((k, since, last)) if k == key && last + 1 >= frame => *since,
            _ => now,
        };
        self.shown = Some((key.clone(), since, frame));
        now - since >= approval_card::SETTLE
    }

    fn unsettle(&mut self) {
        self.shown = None;
    }

    fn draft(&mut self, d: &Desk, turn: u64) -> &mut Draft {
        let key = (d.employee.id.clone(), turn);
        self.drafts.entry(key).or_default()
    }
}

const GAP: f32 = 24.0;
/// 허용과 거절의 높이.
const TALL: f32 = 60.0;
const LATER: f32 = 100.0;

pub fn inbox(ui: &mut Ui, view: &View, tools: &Tools, state: &mut Inbox) -> InboxAction {
    let mut papers = papers(view);
    state.arrange(&mut papers);
    let place = Places::new(ui.available_rect_before_wrap());
    let p = ui.painter();
    p.rect_filled(place.table, 0.0, WOOD);
    p.hline(place.table.x_range(), place.table.top(), theme::line());
    // 뒤에 있는 서류
    for n in (1..papers.len().min(3)).rev() {
        let r = place.paper.translate(vec2(7.0, 6.0) * n as f32);
        p.rect_filled(r, 0.0, INK);
        p.rect_filled(r.shrink(3.0), 0.0, SHADE);
    }
    let Some(front) = papers.first() else {
        state.unsettle();
        ui.scope_builder(UiBuilder::new().max_rect(place.paper), |ui| {
            theme::sheet(ui, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.label(theme::title("기다리는 서류가 없어요"));
                });
            });
        });
        return InboxAction::None;
    };
    let ready = state.settled(ui, &front.key);
    visitor(ui, &place, front, view, state);
    let mut action = InboxAction::None;
    let report = report_of(front).map(|(d, turn)| {
        let slip = Slip {
            desk: d,
            tool: tools.name(&d.employee.tool),
            ago: ago(front.since),
            count: papers.len(),
            ready,
        };
        (slip, turn)
    });
    ui.scope_builder(UiBuilder::new().max_rect(place.paper), |ui| {
        theme::sheet(ui, |ui| match &report {
            Some((slip, turn)) => {
                // 다른 서류의 되돌리기 기록과 섞이지 않게 함
                ui.push_id(id_of(&front.key), |ui| {
                    let act = report_view::sheet(ui, slip, state.draft(slip.desk, *turn));
                    take(ui, slip.desk, *turn, act, state, &mut action);
                });
            }
            None => sheet(ui, front, papers.len(), tools, state, &mut action),
        });
    });
    // 누르는 동안 서류가 바뀌면 다른 서류의 단추로 치지 않음
    ui.push_id(id_of(&front.key), |ui| {
        let row = Row {
            all: place.buttons,
            ready,
        };
        if let Some((slip, turn)) = &report {
            let act = report_view::buttons(ui, row.left(), slip, state.draft(slip.desk, *turn));
            take(ui, slip.desk, *turn, act, state, &mut action);
        }
        buttons(ui, row, front, papers.len() > 1, state, &mut action);
    });
    // "몇 분 전"이 멈춰 있지 않게 함
    ui.ctx().request_repaint_after(Duration::from_secs(20));
    action
}

/// 보고 서류면 그 직원과 몇 번째 보고인지.
fn report_of<'a>(paper: &Paper<'a>) -> Option<(&'a Desk, u64)> {
    match (&paper.key, paper.about) {
        (Key::Report(_, turn), About::Staff(_, d, _)) => Some((d, *turn)),
        _ => None,
    }
}

fn take(ui: &Ui, d: &Desk, turn: u64, act: Act, state: &mut Inbox, action: &mut InboxAction) {
    let from = d.employee.id.clone();
    match act {
        Act::None => {}
        Act::Visit => *action = InboxAction::Visit(from),
        Act::Take(reply) => {
            // 받았다는 것이 앱에 닿기 전에 한 번 더 눌리지 않게 함
            state.unsettle();
            report_view::just_taken(ui);
            *action = InboxAction::Order(Order::TakeReport { from, turn, reply });
        }
    }
}

fn id_of(key: &Key) -> String {
    format!("{key:?}")
}

/// 픽셀 사이에 걸쳐 흐려지지 않게 함.
fn whole(r: Rect) -> Rect {
    Rect::from_min_max(r.min.round(), r.max.round())
}

/// 창의 크기로만 정해지는 자리.
struct Places {
    /// 직원이 서는 곳.
    visitor: Rect,
    paper: Rect,
    buttons: Rect,
    table: Rect,
}

impl Places {
    fn new(area: Rect) -> Self {
        let side = (area.width() * 0.27).clamp(200.0, 340.0);
        let wide = (area.width() - side - GAP * 3.0).min(820.0);
        let tall = (area.height() - GAP * 2.0).min(940.0);
        let left = area.center().x - (side + GAP + wide) / 2.0;
        let top = area.top() + GAP;
        let row = top + tall - TALL;
        let x = left + side + GAP;
        let paper = Rect::from_min_max(pos2(x, top), pos2(x + wide, row - 24.0));
        let line = paper.bottom() - 24.0;
        Self {
            visitor: whole(Rect::from_min_max(pos2(left, top), pos2(left + side, line))),
            paper: whole(paper),
            buttons: whole(Rect::from_min_size(pos2(x, row), vec2(wide, TALL))),
            table: Rect::from_min_max(pos2(area.left(), line.round()), area.max),
        }
    }
}

fn visitor(ui: &mut Ui, place: &Places, paper: &Paper, view: &View, state: &mut Inbox) {
    let (look, name, role, text) = match paper.about {
        About::Staff(n, d, w) => {
            let text = match w {
                Wait::Approval => last_words(d).unwrap_or("결재 부탁드려요!"),
                Wait::Question => "여쭤볼 게 있어요",
                Wait::Done if asks_me(d) => "맡기신 일을 끝냈어요. 하나만 정해 주세요",
                Wait::Done => "맡기신 일을 끝냈어요",
                Wait::Trouble => "문제가 생겼어요",
            };
            (n, d.employee.name.as_str(), d.employee.role.as_str(), text)
        }
        About::Meeting(m) => {
            let first = m.people.first().map(|p| &p.id);
            let first = view.desks.iter().find(|d| Some(&d.employee.id) == first);
            let text = if m.report.is_some() {
                "회의에서 나온 보고서예요"
            } else {
                "회의가 멈췄어요"
            };
            let name = first.map_or("회의실", |d| d.employee.name.as_str());
            let look = first.map_or(0, |d| d.employee.look());
            (look, name, "회의", text)
        }
    };
    let theme = theme::worn();
    let same = |(t, l, _): &(Arc<Theme>, usize, _)| *t == theme && *l == look;
    if !state.face.as_ref().is_some_and(same) {
        let image = art::visitor(&theme, look);
        let ctx = ui.ctx();
        let t = ctx.load_texture("visitor", image, TextureOptions::NEAREST);
        state.face = Some((theme, look, t));
    }
    let Some((_, _, texture)) = &state.face else {
        return;
    };
    const WORDS: f32 = 104.0;
    let r = place.visitor;
    let (w, h) = (VISITOR.0 as f32, VISITOR.1 as f32);
    let scale = (r.width() / w).min((r.height() - WORDS) / h).floor();
    let size = vec2(w, h) * scale.max(1.0);
    let at = pos2(r.center().x - size.x / 2.0, r.bottom() - size.y).round();
    let who = Rect::from_min_size(at, size);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture.id(), who, uv, Color32::WHITE);

    // 말풍선. 길어도 두 줄까지만
    let font = FontId::proportional(theme::SMALL);
    let mut job = eframe::egui::text::LayoutJob::simple(
        text.into(),
        font.clone(),
        INK.into(),
        r.width() - 28.0,
    );
    job.wrap.max_rows = 2;
    let p = ui.painter();
    let said = p.layout_job(job);
    let head = p.layout_no_wrap(format!("{name} · {role}"), font, MUTED.into());
    let tall = said.size().y + head.size().y + 28.0;
    let words = Rect::from_min_size(
        pos2(r.left(), who.top() - 14.0 - tall),
        vec2(r.width(), tall),
    );
    let words = whole(words);
    let tail = Rect::from_min_size(pos2(r.center().x - 8.0, words.bottom()), vec2(16.0, 10.0));
    p.rect_filled(whole(tail), 0.0, INK);
    p.rect_filled(words, 0.0, INK);
    p.rect_filled(words.shrink(3.0), 0.0, CARD);
    let inside = p.with_clip_rect(words.shrink(3.0));
    inside.galley(words.min + vec2(14.0, 11.0), head.clone(), MUTED.into());
    inside.galley(
        (words.min + vec2(14.0, 17.0 + head.size().y)).round(),
        said,
        INK.into(),
    );
    let r = ui.interact(who, ui.scope_id().with("visitor"), Sense::hover());
    let label = format!("{name}의 서류");
    r.widget_info(|| WidgetInfo::labeled(Role::Image, true, &label));
}

fn asks_me(d: &Desk) -> bool {
    d.report().is_some_and(|(r, _)| r.question.is_some())
}

fn ago(since: Option<Instant>) -> String {
    let seconds = since.map_or(0, |s| s.elapsed().as_secs());
    match seconds / 60 {
        0 => "방금".into(),
        m @ 1..=59 => format!("{m}분 전"),
        m => format!("{}시간 전", m / 60),
    }
}

/// 서류 한 장의 글.
fn sheet(
    ui: &mut Ui,
    paper: &Paper,
    count: usize,
    tools: &Tools,
    state: &mut Inbox,
    action: &mut InboxAction,
) {
    let all = ui.max_rect();
    let cut = |top: f32, bottom: f32| {
        let r = Rect::from_x_y_ranges(all.x_range(), top..=bottom);
        UiBuilder::new().max_rect(r).id_salt(top.to_bits())
    };
    const HEAD: f32 = 60.0;
    const FOOT: f32 = 34.0;
    let (title, sub) = match paper.about {
        About::Staff(_, d, w) => {
            let ask = ask_of(paper, d);
            let title = match (w, ask) {
                (Wait::Approval, Some(ask)) => approval_card::title(ask),
                (Wait::Approval, None) => "허락을 기다려요".into(),
                (Wait::Question, _) => "도구가 묻는 것이 있어요".into(),
                _ => "일이 멈췄어요".into(),
            };
            let tool = tools.name(&d.employee.tool);
            (title, format!("{tool} · {}", ago(paper.since)))
        }
        About::Meeting(m) => match &m.report {
            Some(_) => ("검토 보고서가 왔어요".into(), "회의실".into()),
            None => ("회의가 멈췄어요".into(), "회의실".into()),
        },
    };
    ui.scope_builder(cut(all.top(), all.top() + HEAD), |ui| {
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            theme::badge(ui, &format!("남은 서류 {count}"), RED);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.add(Label::new(theme::title(title)).truncate());
                ui.add(Label::new(small(sub).color(MUTED)).truncate());
            });
        });
    });
    let y = all.top() + HEAD;
    let line = Stroke::new(3.0, INK);
    ui.painter().hline(all.x_range(), y, line);
    ui.scope_builder(cut(y + 12.0, all.bottom() - FOOT - 10.0), |ui| {
        body(ui, paper);
    });
    ui.scope_builder(cut(all.bottom() - FOOT, all.bottom()), |ui| {
        foot(ui, paper, count, state, action);
    });
}

fn ask_of<'a>(paper: &Paper, d: &'a Desk) -> Option<&'a Ask> {
    d.chat.items.iter().find_map(|i| match i {
        Item::Asked { id, ask, .. } if Key::Ask(*id) == paper.key => Some(ask),
        _ => None,
    })
}

fn body(ui: &mut Ui, paper: &Paper) {
    let About::Staff(_, d, wait) = paper.about else {
        let About::Meeting(m) = paper.about else {
            return;
        };
        fact(ui, "안건", m.topic.lines().next().unwrap_or_default());
        let text = match (&m.report, &m.pause) {
            (Some(r), _) if !r.title.is_empty() => r.title.clone(),
            (Some(_), _) => "회의실에서 보고서를 봐 주세요".into(),
            (None, Some(dot_core::meeting::Pause::Trouble(why))) => why.clone(),
            _ => "회의실에서 이어서 해 주세요".into(),
        };
        page(ui, &text);
        return;
    };
    let work = d.chat.items.iter().rev().find_map(|i| match i {
        Item::Me { text } => text.lines().find(|l| !l.trim().is_empty()),
        _ => None,
    });
    if let Some(work) = work {
        fact(ui, "맡긴 일", work);
    }
    if let (Key::Ask(id), Some(ask)) = (&paper.key, ask_of(paper, d)) {
        theme::boxed(CARD).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            approval_card::change(ui, *id, ask, None);
        });
        return;
    }
    let text = match wait {
        Wait::Approval => "채팅에서 봐 주세요".into(),
        Wait::Question => {
            "버튼으로 답할 수 없는 질문이에요. 채팅 아래의 도구 화면에서 답해 주세요".into()
        }
        _ => match &d.failed {
            Some(why) => why.clone(),
            None => "채팅에서 마지막 말을 봐 주세요".into(),
        },
    };
    page(ui, &text);
}

fn fact(ui: &mut Ui, name: &str, text: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(58.0, 18.0), Sense::hover());
        let font = FontId::proportional(theme::SMALL);
        let p = ui.painter();
        p.text(
            r.left_center(),
            Align2::LEFT_CENTER,
            name,
            font,
            MUTED.into(),
        );
        ui.add(Label::new(small(text)).truncate());
    });
}

/// 남은 자리를 다 쓰는 글.
fn page(ui: &mut Ui, text: &str) {
    theme::boxed(CARD).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            theme::keep_bar_room(ui);
            ui.add(Label::new(text).wrap());
        });
    });
}

/// 할 말을 적는 칸이 열려도 자리가 바뀌지 않게 늘 같은 줄을 씀.
fn foot(ui: &mut Ui, paper: &Paper, count: usize, state: &mut Inbox, action: &mut InboxAction) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if let About::Staff(_, d, _) = paper.about
            && theme::button(ui, "채팅 열기", CARD).clicked()
        {
            *action = InboxAction::Visit(d.employee.id.clone());
        }
        let word = match &paper.key {
            Key::Ask(id) => state.words.get_mut(id).map(|w| (id, w)),
            _ => None,
        };
        if let Some((id, word)) = word {
            let hint = small("왜 거절하는지 적어 주세요. 비워도 돼요").color(MUTED);
            let field = ui.add(
                TextEdit::singleline(word)
                    .id_salt(("word", id.0))
                    .hint_text(hint)
                    .margin(Margin::symmetric(8, 6))
                    .desired_width(f32::INFINITY),
            );
            let opened = ui.scope_id().with(("word opened", id.0));
            if !ui.data(|d| d.get_temp(opened).unwrap_or(false)) {
                field.request_focus();
                ui.data_mut(|d| d.insert_temp(opened, true));
            }
            return;
        }
        let text = match paper.about {
            About::Staff(_, d, Wait::Approval) if asks(d) > 1 => {
                format!("이 직원의 요청이 {}건 더 있어요", asks(d) - 1)
            }
            About::Staff(_, _, Wait::Approval) => "누르기 전에는 하지 않아요".into(),
            _ if count > 1 => "나중에 볼 서류는 넘겨도 그대로 남아요".into(),
            _ => String::new(),
        };
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(Label::new(small(text).color(MUTED)).truncate());
        });
    });
}

/// 아직 답하지 않은 결재 요청 수.
fn asks(d: &Desk) -> usize {
    let open = |i: &&Item| matches!(i, Item::Asked { answer: None, .. });
    d.chat.items.iter().filter(open).count()
}

struct Row {
    all: Rect,
    /// 누름을 받아도 되는지. 모습은 바꾸지 않음.
    ready: bool,
}

const BETWEEN: f32 = 12.0;

impl Row {
    /// "나중에"를 뺀 자리.
    fn left(&self) -> Rect {
        let right = self.all.right() - LATER - BETWEEN;
        self.all.with_max_x(right)
    }
}

fn buttons(
    ui: &mut Ui,
    row: Row,
    paper: &Paper,
    more: bool,
    state: &mut Inbox,
    action: &mut InboxAction,
) {
    let (r, left) = (row.all, row.left());
    let later = Rect::from_min_max(pos2(r.right() - LATER, r.top()), r.max);
    let press = |ui: &mut Ui, rect: Rect, text: &str, fill| {
        theme::large_button(ui, whole(rect), text, fill).clicked() && row.ready
    };
    match (&paper.key, paper.about) {
        (Key::Ask(id), About::Staff(_, d, _)) => {
            let half = (left.width() - BETWEEN) / 2.0;
            let yes = left.with_max_x(left.left() + half);
            let no = left.with_min_x(left.right() - half);
            let mut answer = None;
            if press(ui, yes, "허용", GREEN) {
                answer = Some(Answer::Allow);
            }
            let open = state.words.contains_key(id);
            if press(ui, no, if open { "이대로 거절" } else { "거절" }, RED) {
                match state.words.get(id) {
                    Some(said) => {
                        let said = said.trim();
                        let message = (!said.is_empty()).then(|| said.to_string());
                        answer = Some(Answer::Deny { message });
                    }
                    None => {
                        state.words.insert(*id, String::new());
                        // 두 번 누른 것이 거절이 되지 않게 함
                        state.unsettle();
                    }
                }
            }
            if let Some(answer) = answer {
                // 답이 앱에 닿기 전에 한 번 더 눌리지 않게 함
                state.unsettle();
                approval_card::just_answered(ui);
                *action = InboxAction::Order(Order::Answer {
                    to: d.employee.id.clone(),
                    ask: *id,
                    answer,
                });
            }
        }
        // `report_view`가 그림
        (Key::Report(..), _) => {}
        (_, About::Staff(_, d, wait)) => {
            let text = match wait {
                Wait::Question => "답하러 가기",
                _ => "살펴보기",
            };
            if press(ui, left, text, GREEN) {
                *action = InboxAction::Visit(d.employee.id.clone());
            }
        }
        (_, About::Meeting(m)) => {
            let text = if m.report.is_some() {
                "보고서 보기"
            } else {
                "회의실 가기"
            };
            if press(ui, left, text, GREEN) {
                *action = InboxAction::MeetingRoom;
            }
        }
    }
    let pressed = ui
        .add_enabled_ui(more, |ui| press(ui, later, "나중에", CARD))
        .inner;
    if pressed {
        state.later.retain(|k| *k != paper.key);
        state.later.push(paper.key.clone());
        state.front = None;
    }
}
