//! 결재 요청 칸. 허용과 거절은 마우스로만 누를 수 있음.

use crate::theme::{self, CARD, GREEN, MINE, MUTED, RED, REMOVED, SHADE, small};
use dot_core::{
    claude::{Ask, Change},
    hooks::{Answer, AskId},
};
use eframe::egui::{Color32, Frame, Id, Label, Margin, RichText, ScrollArea, TextEdit, Ui, vec2};

/// 새로 뜬 칸이 커서 밑에 나타나 잘못 눌리는 일을 막음(초).
const SETTLE: f64 = 0.5;
const TALLEST: f32 = 260.0;

/// 아직 답하지 않은 결재. 사람이 누르면 답을 돌려줌.
pub fn approval_card(ui: &mut Ui, id: AskId, ask: &Ask, reason: &mut String) -> Option<Answer> {
    let mut answer = None;
    theme::boxed(CARD).show(ui, |ui| {
        ui.set_width(ui.available_width());
        body(ui, id, ask, true);
        ui.separator();
        let ready = settled(ui, id);
        ui.horizontal(|ui| {
            // 두 단추의 모습은 그대로 두고 누름만 무시함
            if theme::mouse_button(ui, "허용", GREEN).clicked() && ready {
                answer = Some(Answer::Allow);
            }
            if theme::mouse_button(ui, "거절", SHADE).clicked() && ready {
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
        ui.label(small("누르기 전에는 하지 않아요").color(MUTED));
    });
    if answer.is_some() {
        reason.clear();
        let now = ui.input(|i| i.time);
        ui.data_mut(|d| d.insert_temp(last_answer(), now));
    }
    answer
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

/// 이미 답한 결재에도 같은 내용을 보임.
pub fn body(ui: &mut Ui, id: AskId, ask: &Ask, waiting: bool) {
    let title = match &ask.change {
        Change::Edit { .. } => "파일을 고쳐도 될까요?".into(),
        Change::Write { .. } => "파일을 이 내용으로 써도 될까요?".into(),
        Change::Command { .. } => "명령을 실행해도 될까요?".into(),
        Change::Other { .. } | Change::NeedsToolScreen => {
            format!("{} 도구를 써도 될까요?", ask.tool)
        }
    };
    ui.horizontal_wrapped(|ui| {
        if waiting {
            theme::badge(ui, "결재 요청", RED);
        }
        ui.label(title);
    });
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
            lines(ui, id, &diff_lines(old, new));
        }
        Change::Write { file, content } => {
            ui.add(Label::new(small(file)).wrap());
            lines(ui, id, &diff_lines("", content));
        }
        Change::Command { command, why } => {
            if let Some(why) = why {
                ui.add(Label::new(small(why).color(MUTED)).wrap());
            }
            lines(ui, id, &plain(command));
        }
        Change::Other { json } => lines(ui, id, &plain(json)),
        Change::NeedsToolScreen => {}
    }
}

fn plain(text: &str) -> Vec<(char, String)> {
    text.lines().map(|l| (' ', l.into())).collect()
}

fn lines(ui: &mut Ui, id: AskId, all: &[(char, String)]) {
    ScrollArea::vertical()
        .id_salt(("change", id.0))
        .max_height(TALLEST)
        .min_scrolled_height(TALLEST)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for (mark, text) in all {
                let fill = match mark {
                    '-' => REMOVED,
                    '+' => MINE,
                    _ => Color32::TRANSPARENT,
                };
                Frame::new()
                    .fill(fill)
                    .inner_margin(Margin::symmetric(8, 1))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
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
