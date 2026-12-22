//! 업무 보고서: 결재함의 보고 서류와 채팅의 카드.
//!
//! 직원이 쓴 것과 앱이 본 것을 한 칸에 섞지 않음.

use crate::{
    approval_card,
    office_view::portrait,
    theme::{self, CARD, GREEN, INK, MINE, MUTED, RED, SAND, STONE, Tint, small},
};
use dot_core::{
    chat::{End, Item, Seen},
    company::Desk,
    report::{Question, Reply, WorkReport, is_rewrite, plain},
};
use eframe::egui::{
    Align, Frame, Label, Layout, Margin, Rect, ScrollArea, Sense, Stroke, TextEdit, Ui, UiBuilder,
    text::LayoutJob, vec2,
};

/// 받지 않은 보고서 한 장에 적던 것. 어느 버튼을 누르는지에 따라 다음 업무, 고칠 점, 답이 됨.
#[derive(Default)]
pub struct Draft {
    text: String,
    /// 글 없이 "다시 해 오기"를 누름.
    lacks: bool,
    focus: bool,
}

pub enum Act {
    None,
    Take(Option<Reply>),
    Visit,
}

/// 서류에 적을 것 가운데 보고서에 없는 것.
pub struct Slip<'a> {
    pub desk: &'a Desk,
    pub tool: &'a str,
    pub ago: String,
    /// 남은 서류의 수.
    pub count: usize,
    /// 누름을 받아도 되는지. 모습은 바꾸지 않음.
    pub ready: bool,
}

/// 칸 이름의 너비.
const NAME: f32 = 78.0;
/// 두 줄을 적는 칸.
const FIELD: f32 = 40.0;
const FOOT: f32 = FIELD + 14.0;
/// 한꺼번에 보이는 명령 수. 나머지는 채팅에 있음.
const COMMANDS: usize = 5;

// ---------------------------------------------------------------- 서류

pub fn sheet(ui: &mut Ui, slip: &Slip, draft: &mut Draft) -> Act {
    let mut act = Act::None;
    let all = ui.max_rect();
    let cut = |top: f32, bottom: f32| {
        let r = Rect::from_x_y_ranges(all.x_range(), top..=bottom);
        UiBuilder::new().max_rect(r).id_salt(top.to_bits())
    };
    let found = slip.desk.report();
    const SUB: f32 = 26.0;
    ui.scope_builder(cut(all.top(), all.top() + SUB), |ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            theme::badge(ui, &format!("남은 서류 {}", slip.count), RED);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let text = format!("업무 보고 · {} · {}", slip.tool, slip.ago);
                ui.add(Label::new(small(text).color(MUTED)).truncate());
            });
        });
    });
    let title = match found {
        Some((r, _)) => title(r),
        None => "일을 끝냈어요".into(),
    };
    let mut job = LayoutJob::simple(
        title,
        theme::thick_font(theme::TITLE),
        INK.into(),
        all.width(),
    );
    // 낮은 창에서도 본문이 보이게 함
    job.wrap.max_rows = 2;
    let title = ui.painter().layout_job(job);
    let top = all.top() + SUB + 4.0;
    let line = (top + title.size().y + 8.0).round();
    ui.scope_builder(cut(top, line), |ui| ui.add(Label::new(title)));
    ui.painter()
        .hline(all.x_range(), line, Stroke::new(3.0, INK));
    ui.scope_builder(cut(line + 10.0, all.bottom() - FOOT - 10.0), |ui| {
        ScrollArea::vertical()
            .id_salt(slip.desk.chat.turns())
            .auto_shrink(false)
            .show(ui, |ui| {
                theme::keep_bar_room(ui);
                ui.spacing_mut().item_spacing.y = 10.0;
                match found {
                    Some((r, seen)) => {
                        body(ui, slip, r, draft, &mut act);
                        facts(ui, seen);
                    }
                    None => bare(ui, slip, &mut act),
                }
            });
    });
    let asks = found.is_some_and(|(r, _)| r.question.is_some());
    ui.scope_builder(cut(all.bottom() - FOOT, all.bottom()), |ui| {
        foot(ui, asks, draft, &mut act);
    });
    if !slip.ready && matches!(act, Act::Take(_)) {
        return Act::None;
    }
    act
}

fn title(r: &WorkReport) -> String {
    match r.title.as_str() {
        "" => "제목이 비어 있어요".into(),
        t => plain(t),
    }
}

/// 양식 없이 끝낸 직원의 마지막 말.
fn bare(ui: &mut Ui, slip: &Slip, act: &mut Act) {
    let text = "양식에 맞춘 보고서가 아니라 마지막 말이에요";
    if again(ui, "보고서 없음", text, "보고서 써 오기") {
        *act = Act::Take(Some(Reply::Rewrite { missing: vec![] }));
    }
    given(ui, slip.desk);
    let words = slip.desk.chat.items.iter().rev().find_map(|i| match i {
        Item::Said { text, .. } if !text.trim().is_empty() => Some(text.trim()),
        _ => None,
    });
    theme::boxed(CARD).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(Label::new(words.unwrap_or("일을 끝냈어요")).wrap());
    });
}

/// 모자란 것을 알리고 다시 쓰게 하는 줄.
fn again(ui: &mut Ui, word: &str, text: &str, button: &str) -> bool {
    let row = Layout::right_to_left(Align::Center);
    let size = vec2(ui.available_width(), 32.0);
    let row = ui.allocate_ui_with_layout(size, row, |ui| {
        let pressed = theme::mouse_button(ui, button, CARD).clicked();
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            theme::badge(ui, word, STONE);
            ui.add(Label::new(small(text).color(MUTED)).truncate());
        });
        pressed
    });
    row.inner
}

fn given(ui: &mut Ui, desk: &Desk) {
    let work = desk.chat.items.iter().rev().find_map(|i| match i {
        Item::Me { text } if !is_rewrite(text) => text.lines().find(|l| !l.trim().is_empty()),
        _ => None,
    });
    if let Some(work) = work {
        part(ui, "맡긴 일", |ui| {
            ui.add(Label::new(small(work).color(MUTED)).truncate());
        });
    }
}

fn body(ui: &mut Ui, slip: &Slip, r: &WorkReport, draft: &mut Draft, act: &mut Act) {
    let missing = r.missing();
    if !missing.is_empty() {
        let word = format!("빈칸 {}", missing.len());
        let text = "직원이 채우지 않은 칸이 있어요";
        if again(ui, &word, text, "다시 써 오기") {
            let missing = missing.into_iter().map(Into::into).collect();
            *act = Act::Take(Some(Reply::Rewrite { missing }));
        }
    }
    given(ui, slip.desk);
    parts(ui, r, |ui, q| {
        choices(ui, q, draft, act);
    });
}

/// 직원이 쓴 칸들. `ask`는 고를 것을 그림.
fn parts(ui: &mut Ui, r: &WorkReport, ask: impl FnOnce(&mut Ui, &Question)) {
    part(ui, "한 일", |ui| {
        for l in &r.did {
            ui.add(Label::new(plain(l)).wrap());
        }
        blank(ui, r.did.is_empty());
    });
    part(ui, "확인한 것", |ui| {
        for c in &r.checks {
            ui.horizontal_top(|ui| {
                match c.sure {
                    Some(true) => theme::badge(ui, "확인함", MINE),
                    Some(false) => theme::badge(ui, "아직", SAND),
                    None => {}
                }
                ui.vertical(|ui| {
                    ui.add_space(if c.sure.is_some() { 4.0 } else { 0.0 });
                    ui.add(Label::new(&c.text).wrap());
                });
            });
        }
        blank(ui, r.checks.is_empty());
    });
    if let Some(q) = &r.question {
        theme::boxed(SAND).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::bold("정해 주세요"));
            if !q.text.is_empty() {
                ui.add(Label::new(plain(&q.text)).wrap());
            }
            ask(ui, q);
            if !q.why.is_empty() {
                ui.add(Label::new(small(plain(&q.why))).wrap());
            }
        });
    }
    part(ui, "다음 할 일", |ui| {
        if !r.next.is_empty() {
            ui.add(Label::new(plain(&r.next)).wrap());
        }
        blank(ui, r.next.is_empty());
    });
    if !r.rest.is_empty() {
        part(ui, "그 밖의 말", |ui| {
            ui.add(Label::new(plain(&r.rest)).wrap());
        });
    }
}

fn blank(ui: &mut Ui, empty: bool) {
    if empty {
        ui.label(small("직원이 채우지 않았어요").color(MUTED));
    }
}

/// 왼쪽에 이름이 있는 칸.
fn part(ui: &mut Ui, name: &str, body: impl FnOnce(&mut Ui)) {
    ui.horizontal_top(|ui| {
        let left = ui.cursor().left();
        ui.add(Label::new(theme::bold(name).color(MUTED)));
        ui.add_space((left + NAME - ui.cursor().left()).max(0.0));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            body(ui);
        });
    });
}

fn choices(ui: &mut Ui, q: &Question, draft: &mut Draft, act: &mut Act) {
    ui.horizontal_wrapped(|ui| {
        let wide = ui.available_width();
        for c in &q.choices {
            let (text, fill) = if c.pick {
                (format!("{} (추천)", c.text), GREEN)
            } else {
                (c.text.clone(), CARD)
            };
            if theme::choice(ui, &text, fill, wide).clicked() {
                let more = draft.text.trim();
                let gap = if more.is_empty() { "" } else { "\n" };
                *act = answer(q, format!("{}{gap}{more}", c.text));
            }
        }
        if theme::mouse_button(ui, "직접 답하기", CARD).clicked() {
            draft.focus = true;
        }
    });
}

fn answer(q: &Question, answer: String) -> Act {
    Act::Take(Some(Reply::Answer {
        question: q.text.clone(),
        answer,
    }))
}

/// 앱이 도구에게서 들은 것. 직원이 쓴 칸과 다른 바탕에 둠.
fn facts(ui: &mut Ui, seen: &Seen) {
    theme::boxed(CARD).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::bold("앱이 본 기록"));
            ui.label(small("직원이 쓴 것이 아니에요").color(MUTED));
        });
        let note = |ui: &mut Ui, text: &str| {
            ui.add(Label::new(small(text).color(MUTED)).wrap());
        };
        if seen.files.is_empty() && seen.commands.is_empty() {
            note(ui, "이 일을 하는 동안 앱이 본 것이 없어요");
        }
        if !seen.files.is_empty() {
            ui.label(small(format!("고친 파일 {}개", seen.files.len())));
            note(ui, &seen.files.join(", "));
        }
        if !seen.commands.is_empty() {
            ui.label(small(format!("실행한 명령 {}개", seen.commands.len())));
            let skip = seen.commands.len().saturating_sub(COMMANDS);
            if skip > 0 {
                note(ui, &format!("앞의 {skip}개는 채팅에서 볼 수 있어요"));
            }
            for c in &seen.commands[skip..] {
                let (word, color) = match c.end {
                    End::Done => ("끝남", GREEN),
                    End::Failed => ("실패함", RED),
                    End::Denied => ("거절함", MUTED),
                    End::Unheard => ("결과 모름", MUTED),
                };
                ui.horizontal(|ui| {
                    ui.label(small(word).color(color));
                    ui.add(Label::new(small(&c.command).color(MUTED)).truncate());
                });
            }
            note(ui, "명령이 바꾼 파일은 여기에 나오지 않아요");
        }
        if seen.away {
            note(ui, "그동안 앱이 꺼진 적이 있어 빠진 것이 있을 수 있어요");
        }
    });
}

/// 적는 칸은 늘 같은 자리에 둠. 무엇을 누르든 열리거나 커지는 것이 없음.
fn foot(ui: &mut Ui, asks: bool, draft: &mut Draft, act: &mut Act) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if theme::button(ui, "채팅 열기", CARD).clicked() {
            *act = Act::Visit;
        }
        let (hint, color): (_, Tint) = if draft.lacks {
            ("무엇을 다시 할지 먼저 적어 주세요", RED)
        } else if asks {
            ("직접 답할 말이나 덧붙일 말을 적어 주세요", MUTED)
        } else {
            (
                "다음 업무나 고칠 점을 적어 주세요. 비우고 승인해도 돼요",
                MUTED,
            )
        };
        let edge = Frame::new().fill(CARD.into()).stroke(theme::line());
        edge.show(ui, |ui| {
            // 테두리는 바깥 칸이 그림
            let v = ui.visuals_mut();
            v.widgets.inactive.bg_stroke = Stroke::NONE;
            v.widgets.hovered.bg_stroke = Stroke::NONE;
            v.selection.stroke.width = 0.0;
            // 안내의 색은 egui가 여기에서만 읽음
            v.weak_text_color = Some(color.into());
            let scroll = ScrollArea::vertical()
                .id_salt("words")
                .max_height(FIELD)
                .min_scrolled_height(FIELD);
            scroll.show(ui, |ui| {
                let field = ui.add(
                    TextEdit::multiline(&mut draft.text)
                        .id_salt("words")
                        .font(eframe::egui::TextStyle::Small)
                        .hint_text(small(hint))
                        .desired_rows(2)
                        .margin(Margin::symmetric(8, 3))
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(&mut draft.focus) {
                    field.request_focus();
                }
                draft.lacks &= !field.changed();
            });
        });
    });
}

/// 서류 아래의 큰 버튼. 마우스로만 눌림.
pub fn buttons(ui: &mut Ui, area: Rect, slip: &Slip, draft: &mut Draft) -> Act {
    const BETWEEN: f32 = 12.0;
    let half = (area.width() - BETWEEN) / 2.0;
    let round = |r: Rect| Rect::from_min_max(r.min.round(), r.max.round());
    let yes = round(area.with_max_x(area.left() + half));
    let no = round(area.with_min_x(area.right() - half));
    let said = draft.text.trim().to_string();
    let report = slip.desk.report().map(|(r, _)| r);
    let question = report.and_then(|r| r.question.as_ref());
    let word = match (report, question, said.is_empty()) {
        (_, Some(_), true) => "답 없이 승인",
        (_, Some(_), false) => "답 보내기",
        (None, _, true) => "보고 받기",
        (Some(_), _, true) => "승인",
        (_, _, false) => "승인하고 보내기",
    };
    let mut act = Act::None;
    if theme::large_button(ui, yes, word, GREEN).clicked() && slip.ready {
        act = match question {
            _ if said.is_empty() => Act::Take(None),
            Some(q) => answer(q, said.clone()),
            None => Act::Take(Some(Reply::Next(said.clone()))),
        };
    }
    if theme::large_button(ui, no, "다시 해 오기", CARD).clicked() && slip.ready {
        if said.is_empty() {
            (draft.lacks, draft.focus) = (true, true);
        } else {
            act = Act::Take(Some(Reply::Redo(said)));
        }
    }
    act
}

/// 보고를 받은 바로 다음의 누름이 결재의 답이 되지 않게 함.
pub fn just_taken(ui: &Ui) {
    approval_card::just_answered(ui);
}

// ---------------------------------------------------------------- 채팅의 카드

/// `waits`는 아직 내가 받을 보고서인지. 결재함에서 답하려 하면 true.
pub fn card(ui: &mut Ui, look: usize, r: &WorkReport, taken: bool, waits: bool) -> bool {
    let row = ui.horizontal_top(|ui| {
        portrait(ui, look, 1.0);
        let down = Layout::top_down(Align::Min);
        let mut inside = ui.new_child(UiBuilder::new().layout(down));
        let card = theme::boxed(CARD).show(&mut inside, |ui| {
            ui.set_width(ui.available_width());
            theme::badge(ui, "업무 보고", MINE);
            ui.add(Label::new(theme::title(title(r))).wrap());
            parts(ui, r, |ui, q| {
                for c in &q.choices {
                    let mark = if c.pick { " (추천)" } else { "" };
                    ui.add(Label::new(format!("· {}{mark}", c.text)).wrap());
                }
            });
            // 받으면 버튼이 글로 바뀌어도 높이가 같음
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
            let line = Layout::left_to_right(Align::Center);
            ui.scope_builder(UiBuilder::new().max_rect(rect).layout(line), |ui| {
                if waits {
                    return theme::button(ui, "결재함에서 답하기", GREEN).clicked();
                }
                let text = if taken {
                    "받은 보고예요"
                } else {
                    "지난 보고예요"
                };
                ui.label(small(text).color(MUTED));
                false
            })
            .inner
        });
        ui.advance_cursor_after_rect(inside.min_rect());
        card.inner
    });
    row.inner
}
