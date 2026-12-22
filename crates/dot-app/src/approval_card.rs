//! 결재 요청 칸. 허용과 거절은 마우스로만 누를 수 있음.

use crate::theme::{self, CARD, GREEN, INK, MINE, MUTED, RED, REMOVED, SAND, small};
use dot_core::{
    claude::{Ask, Change},
    hooks::{Answer, AskId},
};
use eframe::egui::{
    Id, Label, Margin, Rect, RichText, ScrollArea, TextEdit, TextStyle, Ui, UiBuilder, vec2,
};
use std::sync::Arc;

/// 새로 뜬 칸이 커서 밑에 나타나 잘못 눌리는 일을 막음(초).
pub const SETTLE: f64 = 0.5;
const TALLEST: f32 = 260.0;

/// 아직 답하지 않은 결재. 사람이 누르면 답을 돌려줌.
pub fn approval_card(ui: &mut Ui, id: AskId, ask: &Ask, reason: &mut String) -> Option<Answer> {
    let mut answer = None;
    // 한쪽 테두리만 칠하지 않고 바탕 전체로 눈에 띄게 함
    theme::boxed(SAND).show(ui, |ui| {
        ui.set_width(ui.available_width());
        body(ui, id, ask, true);
        ui.separator();
        let ready = settled(ui, id);
        ui.horizontal(|ui| {
            // 두 단추의 모습은 그대로 두고 누름만 무시함
            if theme::mouse_button(ui, "허용", GREEN).clicked() && ready {
                answer = Some(Answer::Allow);
            }
            if theme::mouse_button(ui, "거절", CARD).clicked() && ready {
                let said = reason.trim();
                let message = (!said.is_empty()).then(|| said.to_string());
                answer = Some(Answer::Deny { message });
            }
            let hint = small("거절할 때 할 말").color(MUTED);
            ui.add(
                TextEdit::singleline(reason)
                    .hint_text(hint)
                    .margin(Margin::symmetric(8, 6))
                    .desired_width(f32::INFINITY),
            );
        });
        ui.label(small("누르기 전에는 하지 않아요"));
    });
    if answer.is_some() {
        reason.clear();
        just_answered(ui);
    }
    answer
}

/// 어디서 답했든 바로 다음 누름은 받지 않음.
pub fn just_answered(ui: &Ui) {
    let now = ui.input(|i| i.time);
    ui.data_mut(|d| d.insert_temp(last_answer(), now));
}

fn last_answer() -> Id {
    Id::unique("last answer")
}

/// 칸이 뜬 지, 그리고 앞의 결재에 답한 지 충분히 지났는지.
fn settled(ui: &Ui, id: AskId) -> bool {
    let now = ui.input(|i| i.time);
    let (shown, last) = ui.data_mut(|d| {
        let shown = *d.get_temp_mut_or_insert_with(Id::unique(("card", id.0)), || now);
        (shown, d.get_temp::<f64>(last_answer()))
    });
    let since = last.map_or(shown, |l| l.max(shown));
    now - since >= SETTLE
}

pub fn title(ask: &Ask) -> String {
    match &ask.change {
        Change::Edit { .. } => "파일을 고쳐도 될까요?".into(),
        Change::Write { .. } => "파일을 이 내용으로 써도 될까요?".into(),
        Change::Command { .. } => "명령을 실행해도 될까요?".into(),
        Change::Other { .. } | Change::NeedsToolScreen => {
            format!("{} 도구를 써도 될까요?", ask.tool)
        }
    }
}

/// 이미 답한 결재에도 같은 내용을 보임.
pub fn body(ui: &mut Ui, id: AskId, ask: &Ask, waiting: bool) {
    ui.horizontal_wrapped(|ui| {
        if waiting {
            theme::badge(ui, "결재 요청", RED);
        }
        ui.label(title(ask));
    });
    if !waiting && ask.change != Change::NeedsToolScreen {
        let key = Id::unique(("unfolded", id.0));
        let mut on = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
        ui.horizontal_wrapped(|ui| {
            if !on && let Some(t) = ask.target() {
                ui.label(small(t).color(MUTED));
            }
            let word = if on { "접기" } else { "내용 보기" };
            if ui.link(small(word).color(MUTED)).clicked() {
                on = !on;
                ui.data_mut(|d| d.insert_temp(key, on));
            }
        });
        if !on {
            return;
        }
    }
    change(ui, id, ask, Some(TALLEST));
}

/// 하려는 일의 내용. `tall`보다 길면 스크롤됨. 없으면 남은 자리를 씀.
pub fn change(ui: &mut Ui, id: AskId, ask: &Ask, tall: Option<f32>) {
    match &ask.change {
        Change::Edit {
            file,
            old,
            new,
            everywhere,
        } => {
            ui.add(Label::new(small(file)).wrap());
            if *everywhere {
                ui.label(small("파일 안의 같은 곳을 모두 바꿔요").color(RED));
            }
            lines(ui, id, tall, || diff_lines(old, new));
        }
        Change::Write { file, content } => {
            ui.add(Label::new(small(file)).wrap());
            lines(ui, id, tall, || diff_lines("", content));
        }
        Change::Command { command, why } => {
            if let Some(why) = why {
                ui.add(Label::new(small(why).color(MUTED)).wrap());
            }
            lines(ui, id, tall, || plain(command));
        }
        Change::Other { json } => lines(ui, id, tall, || plain(json)),
        Change::NeedsToolScreen => {}
    }
}

fn plain(text: &str) -> Vec<(char, String)> {
    text.lines().map(|l| (' ', l.into())).collect()
}

/// 접힌 줄까지 높이를 잰 내용. 한 번만 만들어 두고 씀.
struct Lines {
    width: f32,
    rows: Vec<(char, String)>,
    /// 줄마다 위쪽 자리. 마지막은 전체 높이.
    tops: Vec<f32>,
}

impl Lines {
    fn new(ui: &Ui, width: f32, rows: Vec<(char, String)>) -> Self {
        let font = TextStyle::Monospace.resolve(ui.style());
        let mut tops = vec![0.0];
        let mut y = 0.0;
        for (mark, text) in &rows {
            let text = format!("{mark} {text}");
            let row = ui
                .painter()
                .layout(text, font.clone(), INK.into(), width - 16.0);
            y += row.size().y + 2.0;
            tops.push(y);
        }
        Self { width, rows, tops }
    }
}

/// 보이는 줄만 그림.
fn lines(ui: &mut Ui, id: AskId, tall: Option<f32>, make: impl FnOnce() -> Vec<(char, String)>) {
    let tall = tall.unwrap_or_else(|| ui.available_height());
    let key = Id::unique(("lines", id.0));
    let area = ScrollArea::vertical()
        .id_salt(("change", id.0))
        .max_height(tall)
        .min_scrolled_height(tall);
    area.show_viewport(ui, |ui, view| {
        theme::keep_bar_room(ui);
        let width = ui.available_width();
        let old = ui.data(|d| d.get_temp::<Arc<Lines>>(key));
        let l = match old {
            Some(l) if l.width == width => l,
            old => {
                let rows = old.map_or_else(make, |l| l.rows.clone());
                let l = Arc::new(Lines::new(ui, width, rows));
                ui.data_mut(|d| d.insert_temp(key, l.clone()));
                l
            }
        };
        let start = ui.max_rect().min;
        ui.set_width(width);
        ui.set_height(l.tops[l.rows.len()]);
        let first = l.tops.partition_point(|t| *t <= view.min.y).max(1) - 1;
        for (n, (mark, text)) in l.rows.iter().enumerate().skip(first) {
            if l.tops[n] >= view.max.y {
                break;
            }
            let at = start + vec2(0.0, l.tops[n]);
            let rect = Rect::from_min_size(at, vec2(width, l.tops[n + 1] - l.tops[n]));
            let fill = match mark {
                '-' => REMOVED,
                '+' => MINE,
                _ => CARD,
            };
            ui.painter().rect_filled(rect, 0.0, fill);
            let place = UiBuilder::new()
                .id_salt(n)
                .max_rect(rect.shrink2(vec2(8.0, 1.0)));
            ui.scope_builder(place, |ui| {
                // 잘려서 못 본 채 허용하지 않게 긴 줄은 접음
                let line = RichText::new(format!("{mark} {text}")).monospace();
                ui.add(Label::new(line).wrap());
            });
        }
    });
}

/// 바뀐 줄 찾기. ' '는 그대로, '-'는 지움, '+'는 더함.
pub fn diff_lines(old: &str, new: &str) -> Vec<(char, String)> {
    let (a, b): (Vec<_>, Vec<_>) = (old.lines().collect(), new.lines().collect());
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let left = a.len().min(b.len()) - head;
    let ends = a.iter().rev().zip(b.iter().rev());
    let tail = ends.take(left).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);

    let mut out: Vec<(char, String)> = vec![];
    let mut put = |mark, line: &str| out.push((mark, line.to_string()));
    a[..head].iter().for_each(|l| put(' ', l));
    if x.len().saturating_mul(y.len()) > 1_000_000 {
        // 너무 크면 짝을 찾지 않음
        x.iter().for_each(|l| put('-', l));
        y.iter().for_each(|l| put('+', l));
    } else {
        // same[i][j]는 x[i..]와 y[j..]에 차례대로 같이 있는 줄 수
        let mut same = vec![vec![0u32; y.len() + 1]; x.len() + 1];
        for i in (0..x.len()).rev() {
            for j in (0..y.len()).rev() {
                same[i][j] = if x[i] == y[j] {
                    same[i + 1][j + 1] + 1
                } else {
                    same[i + 1][j].max(same[i][j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < x.len() || j < y.len() {
            if i < x.len() && j < y.len() && x[i] == y[j] {
                put(' ', x[i]);
                (i, j) = (i + 1, j + 1);
            } else if j == y.len() || (i < x.len() && same[i + 1][j] >= same[i][j + 1]) {
                put('-', x[i]);
                i += 1;
            } else {
                put('+', y[j]);
                j += 1;
            }
        }
    }
    a[a.len() - tail..].iter().for_each(|l| put(' ', l));
    out
}

#[cfg(test)]
mod tests;
