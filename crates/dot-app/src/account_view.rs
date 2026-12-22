//! 직원의 모델과 사고 수준 고르기, 도구의 사용 한도.

use crate::theme::{self, CARD, GREEN, INK, MUTED, RED, YELLOW, small};
use dot_core::{
    account::{Account, Limits, Window, now},
    building::ToolsView,
    employee::Profile,
    tools::ToolId,
};
use eframe::egui::{Align, Label, Layout, Rect, Role, ScrollArea, Sense, Ui, WidgetInfo, vec2};
use std::time::Duration;

const AS_SET: &str = "도구 설정대로";

// ---------------------------------------------------------------- 고르기

/// 사고 수준의 이름. 모르는 것은 도구가 부르는 그대로 보임.
fn effort_name(e: &str) -> String {
    let word = match e {
        "none" => "없음",
        "minimal" => "아주 낮음",
        "low" => "낮음",
        "medium" => "보통",
        "high" => "높음",
        "xhigh" => "아주 높음",
        "max" => "최대",
        "ultra" => "울트라",
        _ => return e.into(),
    };
    format!("{word} · {e}")
}

/// 도구가 부르는 모델의 이름. 고르지 않았으면 도구실이나 도구에 정해 둔 것.
fn engine<'a>(v: &'a ToolsView, p: &'a Profile) -> Option<&'a str> {
    let set = || v.tools.setup(&p.tool)?.model.as_deref();
    let now = || v.accounts.get(&p.tool)?.now.as_deref();
    p.engine.as_deref().or_else(set).or_else(now)
}

/// 지금 고른 모델이 받는 사고 수준. 모르면 비어 있음.
fn efforts<'a>(v: &'a ToolsView, p: &Profile) -> &'a [String] {
    match v.accounts.get(&p.tool) {
        Some(a) if p.model.is_none() => a.efforts(engine(v, p)),
        _ => &[],
    }
}

fn label(v: &ToolsView, tool: &ToolId, engine: &str) -> String {
    let known = v.accounts.get(tool).and_then(|a| a.model(engine));
    known.map_or(engine, |m| &m.label).into()
}

/// 다른 도구로 바꿈. 새 도구가 받지 않는 것은 놓음.
pub fn take_tool(v: &ToolsView, p: &mut Profile, tool: ToolId) {
    if p.tool == tool {
        return;
    }
    let fits = |id: &String| v.tools.model(id).is_some_and(|m| m.fits(&tool));
    p.model.take_if(|id| !fits(id));
    (p.engine, p.effort) = (None, None);
    p.tool = tool;
}

/// 모델과 사고 수준을 고르는 칸 둘. 도구를 바꿔도 자리와 크기는 같음.
pub fn pick(ui: &mut Ui, v: &ToolsView, p: &mut Profile) {
    let wide = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).floor();
    let ready = p.tool.answers();
    ui.horizontal_top(|ui| {
        for (name, list) in [
            ("모델", models as fn(&mut Ui, &ToolsView, &mut Profile)),
            ("사고 수준", levels),
        ] {
            ui.vertical(|ui| {
                ui.set_width(wide);
                ui.label(small(name).color(MUTED));
                let now = match (&p.model, &p.engine, &p.effort) {
                    (_, _, Some(e)) if name == "사고 수준" => effort_name(e),
                    _ if name == "사고 수준" => AS_SET.into(),
                    (Some(id), ..) => mine(v.tools.model(id).map_or(id, |m| &m.name)),
                    (_, Some(e), _) => label(v, &p.tool, e),
                    _ => AS_SET.into(),
                };
                ui.add_enabled_ui(ready, |ui| {
                    theme::pick(ui, name, &now, wide, |ui| list(ui, v, p));
                });
            });
        }
    });
}

fn mine(name: &str) -> String {
    format!("내 모델 · {name}")
}

fn models(ui: &mut Ui, v: &ToolsView, p: &mut Profile) {
    let mut new = p.clone();
    let none = p.model.is_none();
    if theme::item(ui, AS_SET, none && p.engine.is_none()) {
        (new.model, new.engine) = (None, None);
    }
    let account = v.accounts.get(&p.tool);
    let known = account.map_or(&[][..], |a| &a.models);
    let chosen = p.engine.as_deref().filter(|_| none);
    // 고른 모델이 목록에 없어도 무엇을 골랐는지 보임
    if let Some(e) = chosen.filter(|e| known.iter().all(|m| m.name != *e)) {
        theme::item(ui, &label(v, &p.tool, e), true);
    }
    for m in known {
        if theme::item(ui, &m.label, chosen == Some(&m.name)) {
            (new.model, new.engine) = (None, Some(m.name.clone()));
        }
    }
    for m in &v.tools.models {
        let on = p.model.as_ref() == Some(&m.id);
        let item = |ui: &mut Ui| theme::item(ui, &mine(&m.name), on);
        if ui.add_enabled_ui(m.fits(&p.tool), item).inner {
            (new.model, new.engine) = (Some(m.id.clone()), None);
        }
    }
    if (&new.model, &new.engine) != (&p.model, &p.engine) {
        let takes = efforts(v, &new);
        new.effort.take_if(|e| !takes.contains(e));
        *p = new;
    }
}

fn levels(ui: &mut Ui, v: &ToolsView, p: &mut Profile) {
    let known = efforts(v, p);
    let old = p.effort.clone();
    if theme::item(ui, AS_SET, old.is_none()) {
        p.effort = None;
    }
    let lost = old.iter().filter(|e| !known.contains(e));
    for e in lost.chain(known) {
        if theme::item(ui, &effort_name(e), old.as_ref() == Some(e)) {
            p.effort = Some(e.clone());
        }
    }
}

/// `about`이 하는 가장 긴 말.
pub const LONGEST: &str = "고를 수 있는 모델을 알아내지 못했어요. 도구실에서 다시 확인해 주세요";

/// 고른 것에 대해 알아 둘 것.
pub fn about(v: &ToolsView, p: &Profile) -> String {
    let account = v.accounts.get(&p.tool);
    let name = engine(v, p);
    let known = account.zip(name).and_then(|(a, n)| a.model(n));
    match () {
        () if p.model.is_some() => {
            "내 로그인을 쓰지 않고 이 모델로만 일해요. 사고 수준은 고를 수 없어요".into()
        }
        () if v.reading.contains(&p.tool) && account.is_none_or(|a| a.models.is_empty()) => {
            "고를 수 있는 모델을 물어보는 중이에요".into()
        }
        () if account.is_none_or(|a| a.models.is_empty()) => LONGEST.into(),
        () if known.is_none() => "목록에 없는 모델이라 사고 수준을 알 수 없어요".into(),
        () if known.is_some_and(|m| m.efforts.is_empty()) => {
            "이 모델은 사고 수준을 고를 수 없어요".into()
        }
        () if p.effort.as_deref() == Some("ultra") => {
            "울트라는 일을 스스로 나눠 맡겨서 한도를 빨리 써요".into()
        }
        () if p.engine.is_none() => {
            let name = name.unwrap_or_default();
            format!("도구에 정해 둔 모델: {}", label(v, &p.tool, name))
        }
        () => "한도는 도구실에서 볼 수 있어요".into(),
    }
}

// ---------------------------------------------------------------- 한도

/// 보고 있는 동안 이만큼 지나면 다시 물어봄(초).
const OLD: i64 = 10 * 60;
/// 다시 찰 때가 지났으면 더 일찍 물어봄.
const PASSED: i64 = 60;
const ROW: f32 = 34.0;
/// 답이 오기 전에도 비워 두는 줄 수. 더 많으면 안에서 스크롤함.
const ROWS: usize = 3;

fn passed(w: &Window) -> bool {
    w.resets.is_some_and(|at| at <= now())
}

/// 한도를 다시 물어볼 때가 됐는지. 보고 있는 화면이 부름.
pub fn is_due(ui: &Ui, v: &ToolsView) -> bool {
    ui.ctx().request_repaint_after(Duration::from_secs(20));
    let old = |a: &Account| {
        // 방금 답을 듣지 못했으면 서둘러 다시 묻지 않음
        let past = matches!(&a.limits, Limits::Known(all) if all.iter().any(passed));
        now() - a.asked > if past { PASSED } else { OLD }
    };
    let free = v.reading.is_empty() && !v.checking;
    free && ui.input(|i| i.focused) && v.accounts.values().any(old)
}

/// 가장 많이 쓴 한도(%). 직원이 쓰는 계정의 지금 값이라고 할 수 없으면 None.
pub fn most_used(v: &ToolsView, t: &ToolId) -> Option<u32> {
    let a = v.accounts.get(t)?;
    let Limits::Known(all) = &a.limits else {
        return None;
    };
    let fresh = !a.by_login && now() - a.asked < OLD + 60 && !all.iter().any(passed);
    all.iter().map(|w| w.used).max().filter(|_| fresh)
}

/// 시간의 길이. 1분보다 짧으면 None.
fn length(seconds: i64) -> Option<String> {
    let (d, h, m) = (seconds / 86400, seconds / 3600 % 24, seconds / 60 % 60);
    let parts = match () {
        () if d > 0 => [(d, "일"), (h, "시간")],
        () => [(h, "시간"), (m, "분")],
    };
    let some = parts.iter().filter(|(n, _)| *n > 0);
    let words: Vec<_> = some.map(|(n, unit)| format!("{n}{unit}")).collect();
    (seconds >= 60).then(|| words.join(" "))
}

/// 지난 시간은 가장 큰 단위만 말함.
fn ago(at: i64) -> String {
    let all = length(now() - at).unwrap_or_else(|| "조금".into());
    format!("{} 전", all.split(' ').next().unwrap_or_default())
}

pub fn limits(ui: &mut Ui, v: &ToolsView, t: &ToolId) {
    let account = v.accounts.get(t);
    let missing = v.states.tools.get(t).is_some_and(|s| s.program.is_none());
    let seen = account.and_then(|a| a.seen.as_ref());
    let stale = account.is_some_and(|a| matches!(a.limits, Limits::Unknown(_)));
    let when = match (account, seen) {
        _ if v.reading.contains(t) && account.is_some() => "다시 확인하는 중이에요".into(),
        (_, Some((_, at))) if stale => {
            format!("{} 값이에요. 새로 확인하지 못했어요", ago(*at))
        }
        (Some(a), _) => format!("{}에 확인했어요", ago(a.asked)),
        _ => String::new(),
    };
    let text: String = match account.map(|a| &a.limits) {
        _ if missing => "프로그램을 찾으면 한도가 보여요".into(),
        None => "한도를 물어보는 중이에요".into(),
        Some(Limits::LoggedOut) => "로그인하면 한도가 보여요".into(),
        Some(Limits::NoPlan) => "API 키나 다른 서비스로 일해서 요금제 한도가 없어요".into(),
        Some(Limits::Unknown(why)) => format!("한도를 알아내지 못했어요: {why}"),
        Some(Limits::Known(all)) if all.is_empty() => "도구가 알려 준 한도가 없어요".into(),
        Some(Limits::Known(_)) if account.is_some_and(|a| a.by_login) => {
            "이 컴퓨터에 로그인한 계정의 한도예요. 직원은 환경 변수의 토큰으로 일해요".into()
        }
        Some(Limits::Known(_)) => "이 앱 밖에서 같은 계정으로 쓴 것도 들어 있어요".into(),
    };
    ui.horizontal(|ui| {
        ui.label(theme::bold("사용 한도").color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(Label::new(small(when).color(MUTED)).truncate());
        });
    });
    theme::boxed(CARD).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        let all = seen.map_or(&[][..], |(all, _)| all);
        if all.len() > ROWS {
            ScrollArea::vertical()
                .id_salt("limits")
                .auto_shrink(false)
                .max_height(ROW * ROWS as f32)
                .show(ui, |ui| {
                    theme::keep_bar_room(ui);
                    all.iter().for_each(|w| window(ui, w, stale));
                });
        } else {
            all.iter().for_each(|w| window(ui, w, stale));
        }
        let size = vec2(ui.available_width(), 18.0);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_size(size);
            ui.add(Label::new(small(text).color(MUTED)).truncate());
        });
        // 답이 오거나 도구를 바꿔도 아래가 밀리지 않게 함
        ui.add_space(ROW * ROWS.saturating_sub(all.len()) as f32);
    });
}

/// 한 기간의 한도. 위에 이름과 쓴 비율, 아래에 막대.
fn window(ui: &mut Ui, w: &Window, stale: bool) {
    let left = w.resets.map(|at| length(at - now()));
    let text = match left {
        _ if passed(w) => "다시 찰 때가 지났어요. 다시 확인해 주세요".into(),
        Some(Some(left)) => format!("{}% 썼어요 · {left} 뒤에 다시 차요", w.used),
        Some(None) => format!("{}% 썼어요 · 곧 다시 차요", w.used),
        None => format!("{}% 썼어요", w.used),
    };
    let size = vec2(ui.available_width(), ROW);
    let (rect, r) = ui.allocate_exact_size(size, Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{} {text}", w.name)));
    let p = ui.painter();
    let color = if stale || passed(w) { MUTED } else { INK };
    let font = |thick| match thick {
        true => theme::thick_font(theme::SMALL),
        false => eframe::egui::FontId::proportional(theme::SMALL),
    };
    let write = |text: &str, thick| p.layout_no_wrap(text.into(), font(thick), color.into());
    let (name, text) = (write(&w.name, true), write(&text, false));
    p.galley(rect.min, name, color.into());
    let at = rect.right_top() - vec2(text.size().x, 0.0);
    p.galley(at.round(), text, color.into());
    let bar = Rect::from_min_size(rect.min + vec2(0.0, 18.0), vec2(rect.width(), 10.0));
    p.rect_filled(bar, 0.0, color);
    p.rect_filled(bar.shrink(2.0), 0.0, theme::SHADE);
    // 지금 얼마인지 모르면 칠하지 않음
    if passed(w) {
        return;
    }
    let fill = match w.used {
        _ if stale => MUTED,
        100.. => RED,
        80.. => YELLOW,
        _ => GREEN,
    };
    let mut full = bar.shrink(2.0);
    full.set_width((full.width() * w.used.min(100) as f32 / 100.0).round());
    p.rect_filled(full, 0.0, fill);
}
