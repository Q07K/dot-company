//! 직원 한 명과의 채팅.

use crate::{
    approval_card::{self, approval_card},
    command_list::CommandList,
    office_view::portrait,
    report_view,
    theme::{self, CARD, GREEN, INK, MINE, MUTED, PAPER, RED, SAND, SHADE, STONE, YELLOW, small},
    tool_screen::ToolScreen,
};
use dot_core::{
    chat::{Answered, Item, Step},
    company::{Desk, Presence, ScreenWish, Why},
    hooks::{Answer, AskId},
    tools::ToolId,
};
use eframe::egui::{
    Align, Event, Frame, Id, ImeEvent, Key, Label, Layout, Margin, Panel, ScrollArea, Stroke,
    TextEdit, TextStyle, Ui,
};

/// 한 번에 그리는 항목 수. 긴 대화에서 느려지지 않게 함.
const PAGE: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatAction {
    None,
    Say(String),
    Answer(AskId, Answer),
    OpenScreen,
    CloseScreen,
    /// 크게 보기와 작게 보기를 바꿈.
    Resize,
    /// 채팅을 닫고 사무실로 돌아감.
    Leave,
    ClockIn,
    ClockOut,
    StartFresh,
    /// 결재함에서 이 직원의 보고를 봄.
    Paper,
    /// 쓸 수 있는 명령을 도구에 다시 물어봄.
    Commands,
}

/// 직원 한 명에게 쓰던 것.
#[derive(Default)]
pub struct Talk {
    pub draft: String,
    /// 거절할 때 할 말.
    reason: String,
    /// 여기까지의 가지 못한 말은 이미 되돌렸음.
    returned: u64,
    /// 말이 가지 못한 까닭.
    trouble: Option<String>,
    /// 한글을 조합하는 중인지.
    composing: bool,
    older: usize,
    /// 이 직원의 얼굴.
    look: usize,
    /// 일하는 중에 퇴근을 눌러 다시 묻는 중.
    leaving: bool,
    list: CommandList,
}

impl Talk {
    /// 가지 못한 말을 입력 칸 앞에 되돌림.
    fn take_back(&mut self, desk: &Desk) {
        let new = desk.unsent.iter().filter(|u| u.number > self.returned);
        let mut lines: Vec<String> = vec![];
        let mut last = None;
        for u in new {
            lines.push(u.text.clone());
            last = Some(u);
        }
        let Some(last) = last else { return };
        self.returned = last.number;
        self.trouble = Some(last.why.clone());
        if !self.draft.is_empty() {
            lines.push(std::mem::take(&mut self.draft));
        }
        self.draft = lines.join("\n");
    }
}

pub fn chat(
    ui: &mut Ui,
    desk: &Desk,
    look: usize,
    large: bool,
    talk: &mut Talk,
    screen: Option<&mut ToolScreen>,
) -> ChatAction {
    talk.look = look;
    talk.take_back(desk);
    // 부르는 쪽이 층과 직원마다 다른 범위를 줌. 되돌리기 기록이 다른 직원과 섞이지 않게 함
    let draft = ui.scope_id().with("draft");
    let mut action = ChatAction::None;
    let bar = Frame::new().inner_margin(Margin::symmetric(16, 12));
    let head = Panel::top("chat header")
        .show_separator_line(false)
        .frame(bar.fill(PAPER.into()))
        .show(ui, |ui| header(ui, desk, large, talk, &mut action));
    let foot = Panel::bottom("chat input")
        .show_separator_line(false)
        .frame(bar.fill(SHADE.into()))
        .show(ui, |ui| input(ui, draft, desk, talk, &mut action));
    let mut lines = vec![head.response.rect.bottom(), foot.response.rect.top()];
    if let ScreenWish::Open { why } = desk.screen {
        // 저절로 열린 화면이 키보드를 가져가면 채팅에 치던 엔터가 도구의 질문에 답하게 됨
        let grab = matches!(why, Why::Asked | Why::Command) && talk.draft.is_empty();
        let tall = (ui.available_height() * 0.6).max(160.0);
        let tool = Panel::bottom("tool screen")
            .exact_size(tall)
            .show_separator_line(false)
            .frame(bar.fill(SHADE.into()))
            .show(ui, |ui| tool(ui, why, grab, screen, &mut action));
        lines.push(tool.response.rect.top());
    }
    Frame::new()
        .fill(PAPER.into())
        .inner_margin(Margin::symmetric(16, 0))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            items(ui, desk, talk, &mut action);
        });
    for y in lines {
        ui.painter()
            .hline(ui.max_rect().x_range(), y, theme::line());
    }
    let all = &desk.commands;
    let mut room = ui.max_rect();
    room.min.y = head.response.rect.bottom();
    room.max.y = foot.response.rect.top();
    let title = format!("{}에서 쓸 수 있는 명령", tool_name(&desk.employee.tool));
    let Talk {
        list, draft: text, ..
    } = talk;
    list.show(ui, draft, room, &title, all, text);
    // 폴더를 믿을지 묻는 중에는 묻지 않음. 폴더의 설정을 읽게 됨
    let past = matches!(
        desk.presence,
        Presence::Idle | Presence::Working { .. } | Presence::Done
    );
    if past && action == ChatAction::None && !list.asked && list.is_open(all, text) {
        list.asked = true;
        action = ChatAction::Commands;
    }
    action
}

fn tool_name(tool: &ToolId) -> &'static str {
    match tool {
        ToolId::Claude => "Claude Code",
        ToolId::Codex => "Codex",
        ToolId::Own(_) => "다른 도구",
    }
}

pub fn presence(p: &Presence) -> (&'static str, theme::Tint) {
    match p {
        Presence::Out => ("퇴근", STONE),
        Presence::Starting => ("출근하는 중", SAND),
        Presence::Idle => ("대기", STONE),
        Presence::Working { .. } => ("일하는 중", MINE),
        Presence::Waiting => ("결재 요청", RED),
        Presence::Done => ("다 했어요", SAND),
        Presence::Trouble => ("문제 있음", RED),
        Presence::Unknown => ("상태 모름", STONE),
    }
}

fn header(ui: &mut Ui, desk: &Desk, large: bool, talk: &mut Talk, action: &mut ChatAction) {
    let losing = matches!(
        desk.presence,
        Presence::Starting | Presence::Working { .. } | Presence::Waiting
    );
    talk.leaving &= losing;
    ui.horizontal(|ui| {
        portrait(ui, talk.look, 2.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                ui.label(theme::title(&desk.employee.name));
                let (word, color) = presence(&desk.presence);
                theme::badge(ui, word, color);
            });
            // 묻는 말이 이 줄을 대신함. 줄이 늘면 아래의 대화가 밀림
            if talk.leaving {
                let text = "지금 퇴근하면 하던 일이 중간에 끊겨요";
                ui.label(small(text).color(RED));
            } else {
                let tool = tool_name(&desk.employee.tool);
                let text = format!("{} · {tool}", desk.employee.role);
                ui.add(Label::new(small(text).color(MUTED)).truncate());
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if talk.leaving {
                // "퇴근"을 두 번 눌러도 퇴근되지 않게 그 자리에는 "계속 일하기"가 옴
                if theme::button(ui, "퇴근시키기", RED).clicked() {
                    talk.leaving = false;
                    *action = ChatAction::ClockOut;
                }
                if theme::button(ui, "계속 일하기", CARD).clicked() {
                    talk.leaving = false;
                }
                return;
            }
            if theme::button(ui, "사무실로", CARD).clicked() {
                *action = ChatAction::Leave;
            }
            let word = if large {
                "작게 보기"
            } else {
                "크게 보기"
            };
            if theme::button(ui, word, CARD).clicked() {
                *action = ChatAction::Resize;
            }
            if desk.presence == Presence::Out || desk.failed.is_some() {
                return;
            }
            if theme::button(ui, "퇴근", CARD).clicked() {
                if losing {
                    talk.leaving = true;
                } else {
                    *action = ChatAction::ClockOut;
                }
            }
            let closed = desk.screen == ScreenWish::Closed;
            if closed && theme::button(ui, "도구 화면", CARD).clicked() {
                *action = ChatAction::OpenScreen;
            }
        });
    });
    if desk.needs_restart {
        let text =
            "앱이 새 자리에서 켜져 이 직원의 말을 받지 못해요. 퇴근했다가 다시 출근하면 이어져요";
        ui.add(Label::new(small(text).color(RED)).wrap());
    }
}

fn tool(
    ui: &mut Ui,
    why: Why,
    grab: bool,
    screen: Option<&mut ToolScreen>,
    action: &mut ChatAction,
) {
    let text = match why {
        Why::Asked => "도구 화면",
        Why::Command => "명령이 연 화면이에요. 다 고르면 닫아 주세요",
        Why::FirstStart => "도구가 먼저 묻는 것이 있어요. 여기서 답해 주세요",
        Why::NoButtons => "버튼으로 답할 수 없는 질문이에요. 여기서 답해 주세요",
    };
    ui.horizontal(|ui| {
        ui.label(small(text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::button(ui, "닫기", CARD).clicked() {
                *action = ChatAction::CloseScreen;
            }
        });
    });
    match screen {
        Some(s) => s.ui(ui, grab),
        None => {
            ui.label(small("화면을 여는 중이에요").color(MUTED));
        }
    }
}

// ---------------------------------------------------------------- 대화

fn items(ui: &mut Ui, desk: &Desk, talk: &mut Talk, action: &mut ChatAction) {
    let all = &desk.chat.items;
    let show = PAGE * (talk.older + 1);
    let skip = all.len().saturating_sub(show);
    ScrollArea::vertical()
        .id_salt("talk")
        .auto_shrink(false)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            theme::keep_bar_room(ui);
            ui.add_space(8.0);
            if skip > 0 && theme::button(ui, "이전 대화 더 보기", CARD).clicked() {
                talk.older += 1;
            }
            if all.is_empty() && desk.pending.is_empty() {
                let text = format!("{} 자리예요. 맡길 일을 적어 주세요", desk.employee.name);
                ui.label(small(text).color(MUTED));
            }
            // 마지막 말 뒤의 일만 하는 중일 수 있음
            let busy = matches!(desk.presence, Presence::Working { .. } | Presence::Waiting);
            let mine = |i: &Item| matches!(i, Item::Me { .. });
            let latest = all.iter().rposition(mine).unwrap_or(0);
            let brought = desk.report().map(|(r, _)| r);
            for (n, item) in all.iter().enumerate().skip(skip) {
                if let Item::Report { report, taken, .. } = item {
                    let waits = brought.is_some_and(|b| std::ptr::eq(b, report));
                    let card =
                        |ui: &mut Ui| report_view::card(ui, talk.look, report, *taken, waits);
                    if ui.push_id(n, card).inner {
                        *action = ChatAction::Paper;
                    }
                    continue;
                }
                ui.push_id(n, |ui| one(ui, item, busy && n >= latest, talk, action));
            }
            for text in &desk.pending {
                bubble(ui, text, None);
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    let word = match desk.presence {
                        Presence::Starting => "출근하면 전할게요",
                        _ => "보냈어요. 직원이 곧 읽어요",
                    };
                    ui.label(small(word).color(MUTED));
                });
            }
            ui.add_space(8.0);
        });
}

fn one(ui: &mut Ui, item: &Item, now: bool, talk: &mut Talk, action: &mut ChatAction) {
    match item {
        Item::Me { text } | Item::Command { text } => bubble(ui, text, None),
        Item::Said { text, done } => {
            bubble(ui, text, Some(talk.look));
            if !done {
                ui.label(small("말하는 중…").color(MUTED));
            }
        }
        Item::Did { steps } => did(ui, steps, now),
        // `items`가 그림
        Item::Report { .. } => {}
        Item::Notice { text } => {
            ui.add(Label::new(small(text).color(MUTED)).wrap());
        }
        Item::Asked {
            id,
            ask,
            answer: None,
        } => {
            if let Some(a) = approval_card(ui, *id, ask, &mut talk.reason) {
                *action = ChatAction::Answer(*id, a);
            }
        }
        Item::Asked {
            id,
            ask,
            answer: Some(a),
        } => {
            let (text, color) = match a {
                Answered::Allowed => ("허용했어요".to_string(), GREEN),
                Answered::Denied { message: None } => ("거절했어요".into(), RED),
                Answered::Denied { message: Some(m) } => (format!("거절했어요: {m}"), RED),
                Answered::Elsewhere => ("도구 화면에서 답했어요".into(), MUTED),
            };
            theme::boxed(CARD).show(ui, |ui| {
                ui.set_width(ui.available_width());
                approval_card::body(ui, *id, ask, false);
                ui.add(Label::new(small(text).color(color)).wrap());
            });
        }
    }
}

/// `face`가 없으면 내 말.
pub fn bubble(ui: &mut Ui, text: &str, face: Option<usize>) {
    let mine = face.is_none();
    // 칸의 안쪽 여백과 테두리
    const EDGE: f32 = 30.0;
    let font = TextStyle::Body.resolve(ui.style());
    let widest = ui.available_width() * 0.85 - EDGE;
    let size = ui
        .painter()
        .layout(text.into(), font, INK.into(), widest)
        .size();
    let fill = if mine { MINE } else { CARD };
    ui.horizontal_top(|ui| {
        match face {
            Some(look) => portrait(ui, look, 1.0),
            None => {
                ui.add_space(ui.available_width() - size.x.ceil() - EDGE);
            }
        }
        theme::boxed(fill).show(ui, |ui| {
            ui.set_width(size.x.ceil());
            ui.add(Label::new(text).wrap());
        });
    });
}

fn did(ui: &mut Ui, steps: &[Step], now: bool) {
    let open = ui.scope_id().with("steps");
    let mut on = ui.data(|d| d.get_temp::<bool>(open)).unwrap_or(false);
    ui.horizontal(|ui| {
        ui.label(small("■").color(YELLOW));
        ui.label(small(summary(steps, now)).color(MUTED));
        let word = if on { "접기" } else { "자세히" };
        if ui.link(small(word).color(MUTED)).clicked() {
            on = !on;
            ui.data_mut(|d| d.insert_temp(open, on));
        }
    });
    if on {
        for s in steps {
            let end = if s.denied { " · 거절함" } else { "" };
            let text = format!("    {} · {}{end}", verb(&s.tool), s.target);
            ui.add(Label::new(small(text).color(MUTED)).wrap());
        }
    }
}

fn verb(tool: &str) -> &str {
    match tool {
        "Read" => "읽기",
        "Edit" | "MultiEdit" | "NotebookEdit" | "apply_patch" => "고치기",
        "Write" => "쓰기",
        "Bash" | "PowerShell" => "명령",
        "Glob" | "Grep" => "찾기",
        "WebFetch" | "WebSearch" => "웹 찾기",
        other => other,
    }
}

/// 하는 중이면 지금 하는 일, 끝났으면 무엇을 몇 번 했는지.
fn summary(steps: &[Step], now: bool) -> String {
    if let Some(s) = steps.iter().rev().find(|s| now && !s.done) {
        return format!("하는 중: {} {}", verb(&s.tool), s.target);
    }
    let mut counts: Vec<(&str, usize)> = vec![];
    for s in steps {
        let v = if s.denied { "거절함" } else { verb(&s.tool) };
        match counts.iter_mut().find(|(w, _)| *w == v) {
            Some((_, n)) => *n += 1,
            None => counts.push((v, 1)),
        }
    }
    let words: Vec<_> = counts.iter().map(|(w, n)| format!("{w} {n}번")).collect();
    words.join(" · ")
}

// ---------------------------------------------------------------- 입력

fn input(ui: &mut Ui, id: Id, desk: &Desk, talk: &mut Talk, action: &mut ChatAction) {
    if let Some(why) = &desk.failed {
        ui.label(small("출근하지 못했어요").color(RED));
        ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
            theme::keep_bar_room(ui);
            ui.add(Label::new(small(why)).wrap());
        });
    }
    if desk.presence == Presence::Out || desk.failed.is_some() {
        ui.horizontal(|ui| {
            let again = desk.failed.is_some();
            let word = if again { "다시 출근" } else { "출근" };
            if theme::button(ui, word, GREEN).clicked() {
                *action = ChatAction::ClockIn;
            }
            if again && theme::button(ui, "새 대화로 출근", CARD).clicked() {
                *action = ChatAction::StartFresh;
            }
        });
    }
    if let Some(why) = &talk.trouble {
        ui.add(Label::new(small(why).color(RED)).wrap());
    }
    let hint = format!("{}에게 말하기", desk.employee.name);
    let all = &desk.commands;
    let list = &mut talk.list;
    list.keys(ui, id, talk.composing, all, &mut talk.draft);
    let said = compose(
        ui,
        id,
        &mut talk.draft,
        &mut talk.composing,
        &hint,
        "보내기",
    );
    ui.horizontal(|ui| {
        // 무엇이 되는지 모르는 도구에는 목록이 없음
        if !all.is_empty() {
            talk.list.button(ui, id, all, &mut talk.draft);
        }
        let tip = talk.list.tip(all, &talk.draft);
        ui.add(Label::new(small(tip).color(MUTED)).truncate());
    });
    if let Some(mut text) = said {
        talk.trouble = None;
        if text.starts_with(['/', '$']) {
            text.truncate(text.trim_end().len());
        }
        *action = ChatAction::Say(text);
    }
}

/// 글을 적어 보내는 칸. 보낼 글을 돌려주고 칸을 비움.
pub fn compose(
    ui: &mut Ui,
    id: Id,
    draft: &mut String,
    composing: &mut bool,
    hint: &str,
    word: &str,
) -> Option<String> {
    let here = ui.memory(|m| m.has_focus(id));
    // 다른 곳을 누르면 조합이 끝났다는 이벤트가 이 칸에 오지 않음
    *composing &= here;
    let enter = here && take_enter(ui, composing);
    let mut send = enter;
    ui.horizontal(|ui| {
        const SEND: f32 = 76.0;
        let wide = ui.available_width() - SEND;
        let font = TextStyle::Body.resolve(ui.style());
        let text = ui
            .painter()
            .layout(draft.clone(), font, INK.into(), wide - 20.0);
        let tall = (text.size().y + 18.0).min(140.0);
        let edge = Frame::new().fill(CARD.into()).stroke(theme::line());
        edge.show(ui, |ui| {
            ui.set_width(wide);
            // 테두리는 바깥 칸이 그림
            let v = ui.visuals_mut();
            v.widgets.inactive.bg_stroke = Stroke::NONE;
            v.widgets.hovered.bg_stroke = Stroke::NONE;
            v.selection.stroke.width = 0.0;
            let scroll = ScrollArea::vertical()
                .max_height(tall)
                .min_scrolled_height(tall);
            scroll.show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(draft)
                        .id(id)
                        .hint_text(hint)
                        .desired_rows(1)
                        .margin(Margin::symmetric(10, 9))
                        .desired_width(f32::INFINITY),
                );
            });
        });
        send |= theme::button(ui, word, RED).clicked();
    });
    (send && !draft.trim().is_empty()).then(|| std::mem::take(draft))
}

/// 입력 칸보다 먼저 엔터를 가져감. 한글을 조합하는 중의 엔터는 보내기가 아님.
fn take_enter(ui: &Ui, composing: &mut bool) -> bool {
    let mut send = false;
    ui.input_mut(|i| {
        i.events.retain(|e| match e {
            Event::Ime(ImeEvent::Preedit { text, .. }) => {
                *composing = !text.is_empty();
                true
            }
            Event::Ime(ImeEvent::Commit(_)) => {
                *composing = false;
                true
            }
            Event::Key {
                key: Key::Enter,
                pressed: true,
                modifiers,
                ..
            } if !modifiers.shift => {
                send |= !*composing;
                false
            }
            _ => true,
        });
    });
    send
}

#[cfg(test)]
pub(crate) mod tests;
