//! 회의실: 소집하고, 회의를 보고, 검토 보고서를 받음.

use crate::{
    art,
    chat_view::{bubble, compose, presence},
    office_view::portrait,
    theme::{self, CARD, GREEN, INK, MUTED, PAPER, RED, SAND, SHADE, Tint, small},
};
use dot_core::{
    company::{Chair, Desk, Order, Presence, View},
    employee::EmployeeId,
    meeting::{Line, Meeting, PARTS, Pause, Report, SEATS, Stage},
    themes::Theme,
};
use eframe::egui::{
    Align, Color32, Frame, Label, Layout, Margin, Panel, Pos2, Rect, ScrollArea, Sense, TextEdit,
    TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};
use std::sync::Arc;

/// 한 사람이 말하는 횟수로 고를 수 있는 것.
const LIMITS: [usize; 3] = [2, 3, 5];
const SCALE: f32 = 3.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoomAction {
    None,
    Order(Order),
    /// 직원이 내민 서류를 보러 감.
    Paper(EmployeeId),
    Leave,
}

/// 회의실 그림을 정하는 것: 테마, 너비, 얼굴, 말하는 사람.
type Picture = (Arc<Theme>, i32, Vec<usize>, Option<usize>);

/// 한 층의 회의실에서 쓰던 것.
pub struct Room {
    pub open: bool,
    pub topic: String,
    pub picked: Vec<EmployeeId>,
    limit: usize,
    opinion: String,
    composing: bool,
    /// 다시 보는 지난 회의.
    showing: Option<u32>,
    /// 보고서 없이 끝낼지 되묻는 중.
    ending: bool,
    /// 보고서에서 오간 말도 봄.
    lines: bool,
    picture: Option<(Picture, TextureHandle)>,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            open: false,
            topic: String::new(),
            picked: vec![],
            limit: 5,
            opinion: String::new(),
            composing: false,
            showing: None,
            ending: false,
            lines: false,
            picture: None,
        }
    }
}

/// 열린 회의. 없으면 아직 보지 않은 보고서.
pub fn current(view: &View) -> Option<&Arc<Meeting>> {
    let open = view.meetings.iter().find(|m| m.is_open());
    open.or_else(|| view.meetings.iter().rev().find(|m| m.calls_me()))
}

pub fn room(ui: &mut Ui, view: &View, r: &mut Room) -> RoomAction {
    let past = r
        .showing
        .and_then(|n| view.meetings.iter().find(|m| m.number == n));
    match past.or_else(|| current(view)) {
        Some(m) if m.is_open() => talking(ui, view, m, r),
        Some(m) => reported(ui, view, m, r),
        None => call(ui, view, r),
    }
}

fn look(view: &View, id: &EmployeeId) -> usize {
    let at = view.desks.iter().position(|d| d.employee.id == *id);
    at.unwrap_or(0)
}

fn head(ui: &mut Ui, title: &str, under: &str, action: &mut RoomAction) {
    let bar = Frame::new()
        .fill(PAPER.into())
        .inner_margin(Margin::symmetric(16, 12));
    let shown = Panel::top("room head")
        .show_separator_line(false)
        .frame(bar)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(theme::title(title));
                    ui.label(small(under).color(MUTED));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::button(ui, "사무실로", CARD).clicked() {
                        *action = RoomAction::Leave;
                    }
                });
            });
        });
    edge(ui, shown.response.rect.bottom());
}

fn foot(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    let bar = Frame::new()
        .fill(SHADE.into())
        .inner_margin(Margin::symmetric(16, 12));
    let shown = Panel::bottom("room foot")
        .show_separator_line(false)
        .frame(bar)
        .show(ui, body);
    edge(ui, shown.response.rect.top());
}

fn edge(ui: &Ui, y: f32) {
    ui.painter()
        .hline(ui.max_rect().x_range(), y, theme::line());
}

fn page(ui: &mut Ui, id: &str, bottom: bool, body: impl FnOnce(&mut Ui)) {
    let inside = Frame::new()
        .fill(PAPER.into())
        .inner_margin(Margin::symmetric(16, 0));
    inside.show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink(false)
            .stick_to_bottom(bottom)
            .show(ui, |ui| {
                theme::keep_bar_room(ui);
                ui.add_space(8.0);
                body(ui);
                ui.add_space(8.0);
            });
    });
}

// ---------------------------------------------------------------- 소집

/// 지금 부를 수 있는지. 일하는 중인 직원은 방해하지 않음.
fn is_free(d: &Desk) -> bool {
    d.employee.tool.answers()
        && d.failed.is_none()
        && matches!(d.presence, Presence::Out | Presence::Idle | Presence::Done)
}

fn call(ui: &mut Ui, view: &View, r: &mut Room) -> RoomAction {
    let mut action = RoomAction::None;
    let under = "내용을 전달하면 직원끼리 회의하고 검토 보고서를 가져와요";
    head(ui, "회의 소집", under, &mut action);
    let free = |id: &EmployeeId| {
        let desk = view.desks.iter().find(|d| d.employee.id == *id);
        desk.is_some_and(is_free)
    };
    r.picked.retain(free);
    foot(ui, |ui| {
        let ready = !r.topic.trim().is_empty() && r.picked.len() >= 2;
        let writer = view
            .desks
            .iter()
            .find(|d| r.picked.contains(&d.employee.id));
        let text = match writer {
            _ if view.desks.len() < 2 => "직원이 둘 이상 있어야 회의할 수 있어요".into(),
            Some(d) if ready => format!("보고서는 {} 직원이 정리해요", d.employee.name),
            _ => format!("전달할 내용을 적고 참석자를 2명에서 {SEATS}명까지 골라 주세요"),
        };
        ui.label(small(text).color(MUTED));
        let go = ui.add_enabled_ui(ready, |ui| theme::button(ui, "소집하기", GREEN).clicked());
        if go.inner {
            action = RoomAction::Order(Order::Meet {
                topic: std::mem::take(&mut r.topic).trim().into(),
                people: std::mem::take(&mut r.picked),
                limit: r.limit,
            });
        }
    });
    page(ui, "call", false, |ui| {
        let label = ui.label(theme::bold("전달할 내용"));
        ui.add(
            TextEdit::multiline(&mut r.topic)
                .hint_text("무엇을 검토하면 될까요? 정해진 것과 지킬 것도 적어 주세요")
                .margin(Margin::symmetric(10, 9))
                .desired_rows(5)
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label.id);
        ui.add_space(10.0);
        ui.label(theme::bold("참석자"));
        for (n, d) in view.desks.iter().enumerate() {
            attend(ui, n, d, &mut r.picked);
        }
        ui.label(small("퇴근한 직원은 출근해서 참석해요").color(MUTED));
        ui.add_space(10.0);
        ui.label(theme::bold("한 사람이 말하는 횟수"));
        ui.horizontal(|ui| {
            for n in LIMITS {
                let fill = if r.limit == n { SAND } else { CARD };
                if theme::button(ui, &format!("{n}번까지"), fill).clicked() {
                    r.limit = n;
                }
            }
        });
        let text = "모두 동의하면 더 일찍 끝나요. 많이 말할수록 사용량이 늘어요";
        ui.label(small(text).color(MUTED));
        let past: Vec<_> = view.meetings.iter().rev().collect();
        if past.is_empty() {
            return;
        }
        ui.add_space(14.0);
        ui.label(theme::bold("지난 회의"));
        for m in past {
            ui.push_id(m.number, |ui| {
                ui.horizontal(|ui| {
                    if theme::button(ui, "보기", CARD).clicked() {
                        r.showing = Some(m.number);
                    }
                    ui.label(small(format!("{}번째", m.number)).color(MUTED));
                    ui.add(Label::new(first_line(&m.topic)).truncate());
                });
            });
        }
    });
    action
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

fn attend(ui: &mut Ui, look: usize, d: &Desk, picked: &mut Vec<EmployeeId>) {
    let id = &d.employee.id;
    let mut on = picked.contains(id);
    let full = picked.len() >= SEATS && !on;
    ui.horizontal(|ui| {
        portrait(ui, look, 1.0);
        let row = ui.add_enabled_ui(is_free(d) && !full, |ui| {
            theme::check(
                ui,
                &mut on,
                &d.employee.name,
                theme::thick_font(theme::SMALL),
            )
        });
        if row.inner.changed() {
            picked.retain(|p| p != id);
            if on {
                picked.push(id.clone());
            }
        }
        ui.label(small(&d.employee.role).color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let word = if d.employee.tool.answers() {
                presence(&d.presence).0
            } else {
                "회의에 못 불러요"
            };
            ui.label(small(word).color(MUTED));
        });
    });
}

// ---------------------------------------------------------------- 회의 중

fn talking(ui: &mut Ui, view: &View, m: &Meeting, r: &mut Room) -> RoomAction {
    let mut action = RoomAction::None;
    let under = match m.stage {
        Stage::Writing => "보고서를 쓰는 중".to_string(),
        _ => format!("{}번째 바퀴 · 최대 {}바퀴", m.round(), m.limit),
    };
    head(ui, "회의실", &under, &mut action);
    let desk = m.speaker();
    let desk = desk.and_then(|id| view.desks.iter().find(|d| d.employee.id == *id));
    foot(ui, |ui| controls(ui, m, desk, r, &mut action));
    let looks: Vec<_> = m.people.iter().map(|p| look(view, &p.id)).collect();
    let talks = m.people.iter().position(|p| m.busy() == Some(&p.id));
    let above = Frame::new().fill(PAPER.into()).inner_margin(Margin {
        top: 12,
        ..Margin::symmetric(16, 4)
    });
    Panel::top("room picture")
        .show_separator_line(false)
        .frame(above)
        .show(ui, |ui| picture(ui, looks, talks, r));
    page(ui, "talk", true, |ui| {
        bubble(ui, &m.topic, None);
        for (n, l) in m.lines.iter().enumerate() {
            ui.push_id(n, |ui| line(ui, view, m, l));
        }
    });
    action
}

fn line(ui: &mut Ui, view: &View, m: &Meeting, l: &Line) {
    let Some(id) = &l.who else {
        return bubble(ui, &l.text, None);
    };
    let person = m.people.iter().find(|p| p.id == *id);
    ui.horizontal(|ui| {
        ui.label(theme::bold(m.name(Some(id))));
        if let Some(p) = person {
            ui.label(small(&p.role).color(MUTED));
        }
        if l.agreed {
            ui.label(small("지금 방향에 동의").color(GREEN));
        }
    });
    bubble(ui, &plain(&l.text), Some(look(view, id)));
}

/// 누구를 기다리는지 한 줄. 멈췄으면 빨간 글.
fn now(m: &Meeting, desk: Option<&Desk>) -> (String, Tint) {
    let name = desk.map_or("", |d| d.employee.name.as_str());
    match (&m.pause, desk) {
        (Some(Pause::Trouble(why)), _) => (why.clone(), RED),
        (_, Some(d)) if d.presence == Presence::Waiting => {
            (format!("{name} 직원이 결재를 기다려요"), RED)
        }
        (Some(Pause::ByMe), Some(_)) => (format!("{name} 직원이 말하면 멈춰요"), MUTED),
        (Some(Pause::ByMe), None) => ("멈춰 있어요".into(), MUTED),
        (None, _) if m.stage == Stage::Writing => {
            (format!("{name} 직원이 보고서를 쓰고 있어요"), MUTED)
        }
        (None, Some(d)) if d.presence == Presence::Starting => {
            (format!("{name} 직원이 출근하는 중이에요"), MUTED)
        }
        (None, _) => {
            let (yes, all) = (m.agreed(), m.people.len());
            (format!("{name} 직원 차례예요 · 동의 {yes}/{all}"), MUTED)
        }
    }
}

fn controls(ui: &mut Ui, m: &Meeting, desk: Option<&Desk>, r: &mut Room, action: &mut RoomAction) {
    let chair = |c| RoomAction::Order(Order::Chair(c));
    let (text, color) = now(m, desk);
    ui.add(Label::new(small(text).color(color)).truncate());
    let id = ui.scope_id().with(("opinion", m.number));
    let open = m.stage == Stage::Talking;
    let hint = "의견 추가하기. 다음 차례인 직원부터 들어요";
    let said = ui.add_enabled_ui(open, |ui| {
        compose(ui, id, &mut r.opinion, &mut r.composing, hint, "전달")
    });
    if let Some(text) = said.inner {
        *action = chair(Chair::Say(text));
    }
    if r.ending {
        // 버튼 줄을 대신함
        ui.horizontal(|ui| {
            ui.label(small("보고서 없이 끝낼까요?").color(RED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::button(ui, "계속하기", CARD).clicked() {
                    r.ending = false;
                }
                if theme::button(ui, "그냥 끝내기", RED).clicked() {
                    r.ending = false;
                    *action = chair(Chair::End);
                }
            });
        });
        return;
    }
    ui.horizontal(|ui| {
        let (word, c) = match m.pause {
            Some(_) => ("이어서 하기", Chair::Resume),
            None => ("잠깐 멈춤", Chair::Pause),
        };
        if theme::button(ui, word, CARD).clicked() {
            *action = chair(c);
        }
        if theme::button(ui, "회의 끝내기", CARD).clicked() {
            r.ending = true;
        }
        if let Some(d) = desk.filter(|d| d.presence == Presence::Waiting)
            && theme::button(ui, "서류 보기", RED).clicked()
        {
            *action = RoomAction::Paper(d.employee.id.clone());
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let ready = open && m.lines.iter().any(|l| l.who.is_some());
            ui.add_enabled_ui(ready, |ui| {
                if theme::button(ui, "보고서 받기", GREEN).clicked() {
                    *action = chair(Chair::Conclude);
                }
            });
        });
    });
}

/// 회의실 안 그림. 바뀔 때만 다시 만듦.
fn picture(ui: &mut Ui, looks: Vec<usize>, talks: Option<usize>, r: &mut Room) {
    let edge = 3.0;
    let wide = ((ui.available_width() - 2.0 * edge) / SCALE)
        .floor()
        .max(1.0);
    let key = (theme::worn(), wide as i32, looks, talks);
    if r.picture.as_ref().is_none_or(|(k, _)| *k != key) {
        let image = art::meeting(&key.0, key.1, &key.2, key.3);
        let t = ui
            .ctx()
            .load_texture("meeting", image, TextureOptions::NEAREST);
        r.picture = Some((key, t));
    }
    let Some((_, texture)) = &r.picture else {
        return;
    };
    let size = vec2(wide, art::MEETING as f32) * SCALE;
    let (rect, _) = ui.allocate_exact_size(size + Vec2::splat(2.0 * edge), Sense::hover());
    let rect = Rect::from_min_size(rect.min.round(), rect.size());
    ui.painter().rect_filled(rect, 0.0, INK);
    let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    ui.painter()
        .image(texture.id(), rect.shrink(edge), uv, Color32::WHITE);
}

// ---------------------------------------------------------------- 보고서

/// 굵은 글 표시는 화면에 그대로 나오면 지저분함.
fn plain(text: &str) -> String {
    text.replace("**", "")
}

fn reported(ui: &mut Ui, view: &View, m: &Meeting, r: &mut Room) -> RoomAction {
    let mut action = RoomAction::None;
    let writer = m.people.first().map_or("", |p| p.name.as_str());
    let under = match &m.report {
        Some(_) => format!("{}번째 회의 · {writer} 직원이 정리함", m.number),
        None => format!("{}번째 회의 · 보고서 없이 끝냄", m.number),
    };
    head(ui, "검토 보고서", &under, &mut action);
    foot(ui, |ui| {
        let id = ui.scope_id().with(("again", m.number));
        if m.report.is_some() {
            let hint = "의견을 주면 이어서 더 논의해요";
            let said = compose(ui, id, &mut r.opinion, &mut r.composing, hint, "더 논의");
            if let Some(text) = said {
                r.showing = None;
                let number = m.number;
                action = RoomAction::Order(Order::MeetAgain { number, text });
            }
        }
        let word = if m.calls_me() {
            "확인했어요"
        } else {
            "닫기"
        };
        if theme::button(ui, word, GREEN).clicked() {
            r.showing = None;
            if m.calls_me() {
                action = RoomAction::Order(Order::ReadReport(m.number));
            }
        }
    });
    page(ui, "report", false, |ui| {
        ui.add(Label::new(small(first_line(&m.topic)).color(MUTED)).wrap());
        if let Some(report) = &m.report {
            show_report(ui, report);
        }
        ui.add_space(10.0);
        let word = if r.lines {
            "오간 말 접기"
        } else {
            "오간 말 보기"
        };
        if theme::button(ui, word, CARD).clicked() {
            r.lines = !r.lines;
        }
        if r.lines || m.report.is_none() {
            bubble(ui, &m.topic, None);
            for (n, l) in m.lines.iter().enumerate() {
                ui.push_id(n, |ui| line(ui, view, m, l));
            }
        }
    });
    action
}

fn show_report(ui: &mut Ui, report: &Report) {
    let title = match report.title.as_str() {
        "" => "결론 한 줄이 비어 있어요",
        t => t,
    };
    ui.add(Label::new(theme::title(plain(title))).wrap());
    let mut parts: Vec<_> = PARTS.into_iter().zip(&report.parts).collect();
    if !report.rest.is_empty() {
        parts.push(("그 밖에 한 말", &report.rest));
    }
    for (name, text) in parts {
        ui.add_space(8.0);
        let asks = name == "정해 주세요" && !matches!(text.as_str(), "" | "없음");
        let body = |ui: &mut Ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::bold(name).color(if asks { INK } else { MUTED }));
            if text.is_empty() {
                ui.label(small("직원이 채우지 않았어요").color(MUTED));
            } else {
                ui.add(Label::new(plain(text)).wrap());
            }
        };
        if asks {
            theme::boxed(SAND).show(ui, body);
        } else {
            ui.vertical(body);
        }
    }
}
