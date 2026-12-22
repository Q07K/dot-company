//! 도구실. 왼쪽에서 도구나 모델을 고르면 오른쪽에 하나씩 자세히 보임.

use crate::{
    chat_view,
    office_view::portrait,
    theme::{self, CARD, GREEN, INK, MINE, MUTED, NIGHT, RED, SAND, SHADE, Tint, YELLOW, small},
    tool_screen::ToolScreen,
};
use dot_core::{
    building::{Stage, ToolTerminal, ToolsView, User},
    tools::{Fit, LocalModel, Setup, ToolId, ToolOrder, ToolState},
};
use eframe::egui::{
    Align, Align2, Label, Layout, Margin, Panel, Rect, Role, ScrollArea, Sense, Stroke, TextEdit,
    Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, channel},
};

const LEFT: f32 = 316.0;
const GAP: f32 = 16.0;

#[derive(Clone, PartialEq)]
pub(crate) enum Pick {
    Tool(ToolId),
    Model(String),
    NewTool,
    NewModel,
}

pub struct ToolRoom {
    pub(crate) pick: Pick,
    /// 고치는 중인 모델 이름.
    model: Option<String>,
    /// 업데이트 방법을 보는 중.
    how: bool,
    picking: Option<Receiver<Option<PathBuf>>>,
    form: Form,
    /// 등록을 눌렀을 때의 도구와 모델 수. 늘면 새로 생긴 것을 보임.
    added: Option<(usize, usize)>,
}

#[derive(Default)]
struct Form {
    name: String,
    /// 실행 명령이나 서버 주소.
    place: String,
    model: String,
}

impl Default for ToolRoom {
    fn default() -> Self {
        Self {
            pick: Pick::Tool(ToolId::Claude),
            model: None,
            how: false,
            picking: None,
            form: Form::default(),
            added: None,
        }
    }
}

impl ToolRoom {
    pub(crate) fn go(&mut self, pick: Pick) {
        *self = Self {
            pick,
            ..Self::default()
        };
    }
}

/// 이 도구로 일할 수 없는 까닭. 아직 확인하지 못했으면 막지 않음.
pub fn trouble(v: &ToolsView, tool: &ToolId, model: Option<&str>) -> Option<&'static str> {
    let state = v.states.tools.get(tool)?;
    match () {
        () if state.program.is_none() => Some("이 컴퓨터에서 찾지 못했어요"),
        // 내 모델로 일하면 로그인을 쓰지 않음
        () if state.login == Some(false) && model.is_none() => Some("로그인이 필요해요"),
        () => None,
    }
}

/// 채용할 때 도구와 모델을 고름. 고른 도구로 일할 수 없으면 그 까닭.
pub fn choose(
    ui: &mut Ui,
    v: &ToolsView,
    tool: &mut ToolId,
    model: &mut Option<String>,
) -> Option<&'static str> {
    ui.label(small("일하는 도구").color(MUTED));
    ui.horizontal_wrapped(|ui| {
        for t in v.tools.all() {
            let fill = if *tool == t { SAND } else { CARD };
            if theme::button(ui, v.tools.name(&t), fill).clicked() {
                let fits = |id: &String| v.tools.model(id).is_some_and(|m| m.fits(&t));
                model.take_if(|id| !fits(id));
                *tool = t;
            }
        }
    });
    if !v.tools.models.is_empty() {
        ui.label(small("모델").color(MUTED));
        ui.horizontal_wrapped(|ui| {
            let fill = if model.is_none() { SAND } else { CARD };
            if theme::button(ui, "도구 설정대로", fill).clicked() {
                *model = None;
            }
            for m in &v.tools.models {
                let fill = if model.as_ref() == Some(&m.id) {
                    SAND
                } else {
                    CARD
                };
                let b = ui.add_enabled_ui(m.fits(tool), |ui| theme::button(ui, &m.name, fill));
                if b.inner.clicked() {
                    *model = Some(m.id.clone());
                }
            }
        });
    }
    let wide = ui.available_width();
    // 다른 도구를 골라 글의 줄 수가 달라져도 아래가 밀리지 않게, 가장 긴 글의 자리를 비워 둠
    let tall = |t: &ToolId, m: Option<&str>| {
        let font = eframe::egui::FontId::proportional(theme::SMALL);
        let (text, _) = how_it_works(v, t, m);
        ui.painter().layout(text, font, MUTED.into(), wide).size().y
    };
    let all = v.tools.all();
    let all = all.iter().flat_map(|t| [tall(t, None), tall(t, Some(""))]);
    let tall = all.fold(0.0, f32::max);
    let (text, color) = how_it_works(v, tool, model.as_deref());
    ui.allocate_ui(vec2(wide, tall), |ui| {
        ui.set_min_height(tall);
        ui.add(Label::new(small(text).color(color)).wrap());
    });
    trouble(v, tool, model.as_deref())
}

/// 고른 도구와 모델로 어떻게 일하는지, 또는 일할 수 없는 까닭.
fn how_it_works(v: &ToolsView, tool: &ToolId, model: Option<&str>) -> (String, Tint) {
    let name = v.tools.name(tool);
    match trouble(v, tool, model) {
        Some(why) => (format!("{name}: {why}"), RED),
        None if model.is_some() => ("내 로그인을 쓰지 않고 이 모델로만 일해요".into(), MUTED),
        None if tool.answers() => (format!("{name}의 로그인과 설정으로 일해요"), MUTED),
        None => (
            "답이 채팅으로 오지 않아 도구 화면에서 이야기해요".into(),
            MUTED,
        ),
    }
}

pub fn tool_room(
    ui: &mut Ui,
    v: &ToolsView,
    r: &mut ToolRoom,
    screen: Option<&mut ToolScreen>,
) -> Vec<ToolOrder> {
    let mut out = vec![];
    let gone = match &r.pick {
        Pick::Tool(t) => !v.tools.all().contains(t),
        Pick::Model(m) => v.tools.model(m).is_none(),
        _ => false,
    };
    if gone {
        r.go(Pick::Tool(ToolId::Claude));
    }
    let (own, models) = (&v.tools.own, &v.tools.models);
    match r.added {
        Some((n, _)) if own.len() > n => {
            let id = own.last().map(|o| o.id.clone());
            r.go(Pick::Tool(ToolId::Own(id.unwrap_or_default())));
        }
        Some((_, n)) if models.len() > n => {
            let id = models.last().map(|m| m.id.clone());
            r.go(Pick::Model(id.unwrap_or_default()));
        }
        _ => {}
    }
    let whole = ui.available_rect_before_wrap();
    ui.painter().rect_filled(whole, 0.0, NIGHT);
    let inside = whole.shrink(GAP);
    let left = Rect::from_min_size(inside.min, vec2(LEFT, inside.height()));
    let right = Rect::from_min_max(pos2(left.right() + GAP, inside.top()), inside.max);
    ui.scope_builder(UiBuilder::new().id_salt("tools").max_rect(left), |ui| {
        theme::sheet(ui, |ui| list(ui, v, r, &mut out));
    });
    ui.scope_builder(UiBuilder::new().id_salt("tool").max_rect(right), |ui| {
        theme::sheet(ui, |ui| match (&v.terminal, r.pick.clone()) {
            (Some(t), Pick::Tool(p)) if p == t.tool => terminal(ui, v, t, screen, &mut out),
            (_, pick) => {
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    theme::keep_bar_room(ui);
                    match pick {
                        Pick::Tool(t) => tool(ui, v, &t, r, &mut out),
                        Pick::Model(id) => {
                            if let Some(m) = v.tools.model(&id) {
                                model(ui, v, m, r, &mut out);
                            }
                        }
                        Pick::NewTool => new_tool(ui, v, r, &mut out),
                        Pick::NewModel => new_model(ui, v, r, &mut out),
                    }
                });
            }
        });
    });
    out
}

// ---------------------------------------------------------------- 왼쪽

fn list(ui: &mut Ui, v: &ToolsView, r: &mut ToolRoom, out: &mut Vec<ToolOrder>) {
    let foot = eframe::egui::Frame::new().inner_margin(Margin {
        top: 10,
        ..Margin::ZERO
    });
    Panel::bottom("tools foot")
        .show_separator_line(false)
        .frame(foot)
        .show(ui, |ui| {
            let text = "목록에 없는 도구도 실행 명령만 적으면 직원으로 쓸 수 있어요";
            ui.add(Label::new(small(text).color(MUTED)).wrap());
            ui.horizontal(|ui| {
                if theme::button(ui, "다른 도구 연결", CARD).clicked() {
                    r.go(Pick::NewTool);
                }
                if theme::button(ui, "내 모델 등록", CARD).clicked() {
                    r.go(Pick::NewModel);
                }
            });
        });
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        theme::keep_bar_room(ui);
        ui.horizontal(|ui| {
            ui.label(theme::bold("연결한 도구").color(MUTED));
            right(ui, |ui| {
                let text = if v.checking {
                    "확인하는 중"
                } else {
                    "다시 확인"
                };
                let ready = !v.checking;
                let b = ui.add_enabled_ui(ready, |ui| theme::button(ui, text, CARD));
                if b.inner.clicked() {
                    out.push(ToolOrder::Check);
                }
            });
        });
        for t in v.tools.all() {
            let count = v.users.iter().filter(|u| u.tool == t).count();
            let tag = match v.states.tools.get(&t) {
                None => None,
                Some(s) if s.program.is_none() => Some(("없음", RED)),
                Some(s) if s.login == Some(false) => Some(("로그인 필요", RED)),
                Some(_) => Some(("됨", MINE)),
            };
            let on = r.pick == Pick::Tool(t.clone());
            let name = v.tools.name(&t).to_string();
            let sub = format!("직원 {count}명이 사용");
            if row(ui, face(&t), &name, &sub, tag, on) {
                r.go(Pick::Tool(t));
            }
        }
        if !v.tools.models.is_empty() {
            ui.add_space(8.0);
            ui.label(theme::bold("내 모델").color(MUTED));
        }
        for m in &v.tools.models {
            let tag = match &m.checked {
                _ if v.asking.contains(&m.id) => ("확인하는 중", SAND),
                None => ("확인 전", SAND),
                Some(s) if s.names.is_err() => ("연결 안 됨", RED),
                Some(_) if m.fits(&ToolId::Claude) || m.fits(&ToolId::Codex) => ("됨", MINE),
                Some(_) => ("쓸 수 없음", RED),
            };
            let on = r.pick == Pick::Model(m.id.clone());
            if row(ui, ("M", YELLOW), &m.name, &m.model, Some(tag), on) {
                r.go(Pick::Model(m.id.clone()));
            }
        }
        ui.add_space(8.0);
        ui.label(theme::bold("공동 준비물").color(MUTED));
        for (name, found) in [
            ("herdr-core", &v.states.herdr),
            ("Git (sh 실행에 필요)", &v.states.git),
        ] {
            let version = found.as_deref().unwrap_or_default();
            ui.horizontal(|ui| {
                right(ui, |ui| {
                    match found {
                        Some(_) => theme::badge(ui, "찾음", MINE),
                        None if v.states.tools.is_empty() => {}
                        None => theme::badge(ui, "없음", RED),
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let text = small(format!("{name} {version}").trim());
                        ui.add(Label::new(text).truncate());
                    });
                });
            });
        }
    });
}

fn right<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    ui.with_layout(Layout::right_to_left(Align::Center), body)
        .inner
}

/// 도구의 두 글자와 색.
fn face(t: &ToolId) -> (&'static str, Tint) {
    match t {
        ToolId::Claude => ("CC", theme::BRICK),
        ToolId::Codex => ("CX", theme::BLUE),
        ToolId::Own(_) => (">_", INK),
    }
}

fn icon(ui: &mut Ui, (word, fill): (&str, Tint), size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, INK);
    p.rect_filled(rect.shrink(3.0), 0.0, fill);
    let times = if size > 50.0 { 2.0 } else { 1.0 };
    let font = theme::thick_font(theme::SMALL * times);
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        word,
        font,
        CARD.into(),
    );
}

/// 왼쪽의 한 줄. 누르면 true.
fn row(
    ui: &mut Ui,
    face: (&str, Tint),
    name: &str,
    sub: &str,
    tag: Option<(&str, Tint)>,
    on: bool,
) -> bool {
    let size = vec2(ui.available_width(), 62.0);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    let word = tag.map(|(w, _)| format!(" · {w}")).unwrap_or_default();
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{name}{word}")));
    if on {
        ui.painter().rect_filled(rect, 0.0, INK);
    }
    if on || r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect.shrink(3.0), 0.0, CARD);
    }
    if r.hovered() {
        ui.ctx()
            .set_cursor_icon(eframe::egui::CursorIcon::PointingHand);
    }
    let inside = UiBuilder::new().max_rect(rect.shrink2(vec2(11.0, 11.0)));
    ui.scope_builder(inside, |ui| {
        ui.horizontal(|ui| {
            icon(ui, face, 40.0);
            // 꼬리표가 먼저 자리를 잡고, 이름이 남은 자리를 씀
            right(ui, |ui| {
                if let Some((word, fill)) = tag {
                    theme::badge(ui, word, fill);
                }
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.add(Label::new(name).truncate().selectable(false));
                    let sub = small(sub).color(MUTED);
                    ui.add(Label::new(sub).truncate().selectable(false));
                });
            });
        });
    });
    r.clicked()
}

// ---------------------------------------------------------------- 오른쪽: 도구

fn head(ui: &mut Ui, face: (&str, Tint), name: &str, sub: &str, end: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        icon(ui, face, 62.0);
        right(ui, |ui| {
            end(ui);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.add_space(8.0);
                ui.add(Label::new(theme::title(name)).truncate());
                ui.add(Label::new(small(sub).color(MUTED)).truncate());
            });
        });
    });
}

fn thin(ui: &mut Ui) {
    let size = vec2(ui.available_width(), 2.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(r, 0.0, theme::EDGE);
}

/// 확인한 것 한 줄.
fn fact(
    ui: &mut Ui,
    (word, fill): (&str, Tint),
    name: &str,
    text: &str,
    end: impl FnOnce(&mut Ui),
) {
    thin(ui);
    let size = vec2(ui.available_width(), 40.0);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_height(size.y);
        ui.allocate_ui(vec2(64.0, 24.0), |ui| {
            ui.set_min_width(64.0);
            theme::badge(ui, word, fill);
        });
        ui.allocate_ui(vec2(108.0, 24.0), |ui| {
            ui.set_min_width(108.0);
            ui.label(name);
        });
        right(ui, |ui| {
            end(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(small(text).color(MUTED)).wrap());
            });
        });
    });
}

fn tool(ui: &mut Ui, v: &ToolsView, t: &ToolId, r: &mut ToolRoom, out: &mut Vec<ToolOrder>) {
    let state = v.states.tools.get(t);
    let none = ToolState::default();
    let s = state.unwrap_or(&none);
    let setup = v.tools.setup(t);
    let chosen = setup.is_some_and(|s| s.program.is_some());
    let from = match (&s.program, chosen) {
        (None, _) => "",
        (_, true) => "직접 고른 프로그램 사용",
        (_, false) => "자동으로 찾은 프로그램 사용",
    };
    let sub = [s.version.as_deref().unwrap_or_default(), from];
    let sub: Vec<_> = sub.into_iter().filter(|s| !s.is_empty()).collect();
    let name = v.tools.name(t);
    head(ui, face(t), name, &sub.join(" · "), |ui| {
        let b = ui.add_enabled_ui(s.program.is_some(), |ui| {
            theme::button(ui, "터미널에서 열기", CARD)
        });
        if b.inner.clicked() {
            out.push(ToolOrder::Open {
                tool: t.clone(),
                login: false,
            });
        }
    });
    ui.add_space(4.0);
    let users: Vec<_> = v.users.iter().filter(|u| u.tool == *t).collect();
    if state.is_some() {
        blocked(
            ui,
            t,
            s,
            users.iter().filter(|u| u.model.is_none()).count(),
            out,
        );
    }
    ui.label(theme::bold("연결 확인").color(MUTED));
    let nothing = |_: &mut Ui| {};
    const LATER: (&str, Tint) = ("확인 전", SAND);
    const OK: (&str, Tint) = ("됨", MINE);
    const NEED: (&str, Tint) = ("필요", RED);
    const TIP: (&str, Tint) = ("안내", SAND);
    let path = s.program.as_ref().map(|p| p.display().to_string());
    let (tag, text) = match &path {
        _ if state.is_none() => (LATER, "확인하는 중이에요"),
        Some(p) => (OK, p.as_str()),
        None => (NEED, "이 컴퓨터에서 프로그램을 찾지 못했어요"),
    };
    fact(ui, tag, "설치", text, nothing);
    if t.answers() {
        let (tag, text) = match s.login {
            _ if s.program.is_none() => (LATER, "먼저 설치해 주세요"),
            Some(true) => (OK, "비밀번호와 토큰은 앱에 저장하지 않아요"),
            Some(false) => (NEED, "도구의 로그인 화면에서 직접 로그인해 주세요"),
            None => (
                TIP,
                "로그인했는지 알아내지 못했어요. 그래도 출근시킬 수 있어요",
            ),
        };
        fact(ui, tag, "로그인", text, nothing);
    }
    let (tag, text) = match t {
        ToolId::Claude => (
            OK,
            "일하는 중, 결재 요청, 답을 사무실과 채팅에 바로 보여 줘요",
        ),
        ToolId::Codex => (
            TIP,
            "처음 출근할 때 Codex가 훅을 신뢰할지 물어요. 이 앱의 훅 5개를 신뢰하면 답과 결재 요청이 채팅으로 와요",
        ),
        ToolId::Own(_) => (
            TIP,
            "답이 채팅으로 오지 않아요. 도구 화면에서 이야기해요. 회의에는 부를 수 없어요",
        ),
    };
    fact(ui, tag, "상태 보고", text, nothing);
    if let (true, Some(version)) = (t.answers(), &s.version) {
        let text = match t {
            _ if !r.how => version.as_str(),
            ToolId::Codex => "터미널에서 codex update를 실행해 주세요",
            _ => {
                "터미널에서 claude update를 실행해 주세요. winget으로 설치했으면 winget upgrade Anthropic.ClaudeCode"
            }
        };
        fact(ui, OK, "버전", text, |ui| {
            if theme::button(ui, "업데이트 방법", CARD).clicked() {
                r.how = !r.how;
            }
        });
    }
    ui.add_space(6.0);
    match setup {
        Some(setup) => two(
            ui,
            |ui| settings(ui, v, t, setup, r, out),
            |ui| {
                people(
                    ui,
                    &format!("이 도구를 쓰는 직원 {}명", users.len()),
                    &users,
                )
            },
        ),
        None => {
            boxed(ui, |ui| {
                people(
                    ui,
                    &format!("이 도구를 쓰는 직원 {}명", users.len()),
                    &users,
                );
            });
            let command = v.tools.command(t).join(" ");
            ui.label(small(format!("실행 명령: {command}")).color(MUTED));
            let ToolId::Own(id) = t else { return };
            if theme::button(ui, "목록에서 빼기", CARD).clicked() {
                out.push(ToolOrder::RemoveOwn(id.clone()));
            }
        }
    }
}

/// 막힌 까닭과 푸는 버튼.
fn blocked(ui: &mut Ui, t: &ToolId, s: &ToolState, users: usize, out: &mut Vec<ToolOrder>) {
    let (title, text, login) = match t {
        ToolId::Own(_) if s.program.is_none() => (
            "프로그램을 찾지 못했어요",
            "실행 명령의 첫 낱말이 이 컴퓨터에 있는지 확인해 주세요".to_string(),
            false,
        ),
        _ if s.program.is_none() => (
            "프로그램을 찾지 못했어요",
            "설치한 뒤 다시 확인하거나, 아래에서 프로그램을 직접 골라 주세요".into(),
            false,
        ),
        _ if s.login == Some(false) => (
            "로그인이 필요해요",
            format!("로그인할 때까지 이 도구를 쓰는 직원 {users}명은 새 일을 시작할 수 없어요"),
            true,
        ),
        _ => return,
    };
    theme::boxed(RED).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let size = vec2(ui.available_width(), 40.0);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            if login && theme::button(ui, "로그인하기", CARD).clicked() {
                out.push(ToolOrder::Open {
                    tool: t.clone(),
                    login: true,
                });
            }
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(eframe::egui::RichText::new(title).color(CARD));
                ui.add(Label::new(small(text).color(CARD)).wrap());
            });
        });
    });
}

/// 나란한 상자 둘. 좁으면 위아래로 둠.
fn two(ui: &mut Ui, mut a: impl FnMut(&mut Ui), mut b: impl FnMut(&mut Ui)) {
    if ui.available_width() < 620.0 {
        boxed(ui, a);
        boxed(ui, b);
        return;
    }
    ui.columns(2, |c| {
        for (ui, body) in c
            .iter_mut()
            .zip([&mut a as &mut dyn FnMut(&mut Ui), &mut b])
        {
            boxed(ui, |ui| {
                // 두 상자의 아래 선을 맞춤
                ui.set_min_height(176.0);
                body(ui);
            });
        }
    });
}

fn boxed(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    theme::boxed(CARD).show(ui, |ui| {
        ui.set_width(ui.available_width());
        body(ui);
    });
}

fn settings(
    ui: &mut Ui,
    v: &ToolsView,
    t: &ToolId,
    setup: &Setup,
    r: &mut ToolRoom,
    out: &mut Vec<ToolOrder>,
) {
    let mut change = |f: &dyn Fn(&mut Setup)| {
        let mut new = setup.clone();
        f(&mut new);
        out.push(ToolOrder::Setup(t.clone(), new));
    };
    let line = |ui: &mut Ui, name: &str, body: &mut dyn FnMut(&mut Ui)| {
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.allocate_ui(vec2(62.0, 20.0), |ui| {
                ui.set_min_width(62.0);
                ui.label(small(name).color(MUTED));
            });
            body(ui);
        });
    };
    ui.label(theme::bold("직원에게 쓸 설정").color(MUTED));
    line(ui, "모델", &mut |ui| {
        let old = setup.model.clone().unwrap_or_default();
        let text = r.model.get_or_insert(old.clone());
        let new = text.trim().to_string();
        right(ui, |ui| {
            let b = ui.add_enabled_ui(new != old, |ui| theme::button(ui, "저장", GREEN));
            if b.inner.clicked() {
                let model = Some(new.clone()).filter(|m| !m.is_empty());
                change(&|s| s.model = model.clone());
            }
            let edit = TextEdit::singleline(text)
                .hint_text(small("도구 설정대로").color(MUTED))
                .margin(Margin::symmetric(8, 5))
                .desired_width(f32::INFINITY);
            let e = ui.add(edit);
            e.widget_info(|| {
                let mut info = WidgetInfo::labeled(Role::TextInput, true, "모델 이름");
                info.current_text_value = Some(new.clone());
                info
            });
        });
    });
    line(ui, "결재 기준", &mut |ui| {
        for (word, always) in [("도구 설정대로", false), ("매번 묻기", true)] {
            let fill = if setup.ask_always == always {
                SAND
            } else {
                CARD
            };
            if theme::button(ui, word, fill).clicked() && setup.ask_always != always {
                change(&|s| s.ask_always = always);
            }
        }
    });
    line(ui, "프로그램", &mut |ui| {
        right(ui, |ui| {
            if theme::button(ui, "직접 고르기", CARD).clicked() && r.picking.is_none() {
                r.picking = Some(pick_program(ui.ctx().clone()));
            }
            if setup.program.is_some() && theme::button(ui, "자동으로", CARD).clicked() {
                change(&|s| s.program = None);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let text = match &setup.program {
                    Some(p) => p.display().to_string(),
                    None => format!("{} (자동)", v.tools.command(t).join(" ")),
                };
                ui.add(Label::new(small(text)).truncate());
            });
        });
    });
    if let Some(rx) = &r.picking
        && let Ok(found) = rx.try_recv()
    {
        r.picking = None;
        if found.is_some() {
            change(&|s| s.program = found.clone());
        }
    }
    ui.add_space(4.0);
    ui.label(small("다음에 출근하는 직원부터 적용돼요").color(MUTED));
}

fn pick_program(ctx: eframe::egui::Context) -> Receiver<Option<PathBuf>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let programs = rfd::FileDialog::new().add_filter("프로그램", &["exe", "cmd", "bat"]);
        let _ = tx.send(programs.pick_file());
        ctx.request_repaint();
    });
    rx
}

fn people(ui: &mut Ui, title: &str, users: &[&User]) {
    ui.label(theme::bold(title).color(MUTED));
    if users.is_empty() {
        ui.label(small("아직 없어요").color(MUTED));
    }
    for u in users {
        ui.horizontal(|ui| {
            portrait(ui, u.look, 1.0);
            right(ui, |ui| {
                let (word, fill) = chat_view::presence(&u.presence);
                theme::badge(ui, word, fill);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let text = format!("{} · {} · {}층", u.name, u.role, u.floor);
                    ui.add(Label::new(small(text)).truncate());
                });
            });
        });
    }
}

// ---------------------------------------------------------------- 오른쪽: 모델

fn model(ui: &mut Ui, v: &ToolsView, m: &LocalModel, r: &mut ToolRoom, out: &mut Vec<ToolOrder>) {
    let asking = v.asking.contains(&m.id);
    let sub = format!("{} · {}", m.model, m.address);
    head(ui, ("M", YELLOW), &m.name, &sub, |ui| {
        let word = if asking {
            "확인하는 중"
        } else {
            "연결 확인"
        };
        let b = ui.add_enabled_ui(!asking, |ui| theme::button(ui, word, CARD));
        if b.inner.clicked() {
            out.push(ToolOrder::CheckModel(m.id.clone()));
        }
    });
    ui.add_space(4.0);
    ui.label(theme::bold("연결 확인").color(MUTED));
    let nothing = |_: &mut Ui| {};
    match &m.checked {
        None => fact(
            ui,
            ("확인 전", SAND),
            "서버",
            "아직 답을 듣지 못했어요",
            nothing,
        ),
        Some(s) => {
            let (tag, text) = match &s.names {
                Ok(names) if names.is_empty() || names.contains(&m.model) => {
                    (("됨", MINE), "서버와 이어졌어요".to_string())
                }
                Ok(names) => {
                    let some: Vec<_> = names.iter().take(8).map(String::as_str).collect();
                    let text = format!("이 이름의 모델이 없어요. 있는 모델: {}", some.join(", "));
                    (("필요", RED), text)
                }
                Err(why) => (("필요", RED), why.clone()),
            };
            fact(ui, tag, "서버", &text, nothing);
            if s.names.is_ok() {
                for (name, fit) in [("Claude Code", &s.claude), ("Codex", &s.codex)] {
                    let (tag, text) = match fit {
                        Fit::Works => (("됨", MINE), "직원으로 쓸 수 있어요".to_string()),
                        Fit::NoTools => (
                            ("안 됨", RED),
                            "이 모델은 도구를 쓸 줄 몰라요. 파일을 읽거나 명령을 실행하지 못해요"
                                .into(),
                        ),
                        Fit::NoDoor => (
                            ("안 됨", RED),
                            format!("이 서버는 {name}와 말하는 방식을 몰라요"),
                        ),
                        Fit::Failed(why) => (("안 됨", RED), why.clone()),
                    };
                    fact(ui, tag, name, &text, nothing);
                }
            }
        }
    }
    ui.add_space(6.0);
    let users: Vec<_> = v
        .users
        .iter()
        .filter(|u| u.model.as_ref() == Some(&m.id))
        .collect();
    boxed(ui, |ui| {
        people(
            ui,
            &format!("이 모델을 쓰는 직원 {}명", users.len()),
            &users,
        );
    });
    let text = "이 모델로 일하는 직원은 내 로그인을 쓰지 않아요. 로그인 정보가 이 서버로 가지 않게 비우고 실행해요";
    ui.add(Label::new(small(text).color(MUTED)).wrap());
    if theme::button(ui, "목록에서 빼기", CARD).clicked() {
        out.push(ToolOrder::RemoveModel(m.id.clone()));
        r.how = false;
    }
}

fn field(ui: &mut Ui, name: &str, hint: &str, value: &mut String) {
    let label = ui.label(small(name).color(MUTED));
    ui.add(
        TextEdit::singleline(value)
            .hint_text(eframe::egui::RichText::new(hint).color(theme::EDGE))
            .margin(Margin::symmetric(10, 7))
            .desired_width(420.0),
    )
    .labelled_by(label.id);
}

fn say(ui: &mut Ui, text: &str) {
    ui.add(Label::new(small(text).color(MUTED)).wrap());
}

fn add(ui: &mut Ui, text: &str, ready: bool) -> bool {
    ui.add_space(6.0);
    ui.add_enabled_ui(ready, |ui| theme::button(ui, text, GREEN).clicked())
        .inner
}

fn new_tool(ui: &mut Ui, v: &ToolsView, r: &mut ToolRoom, out: &mut Vec<ToolOrder>) {
    ui.label(theme::title("다른 도구 연결"));
    say(
        ui,
        "터미널에서 실행하는 프로그램이면 무엇이든 직원으로 쓸 수 있어요",
    );
    ui.add_space(6.0);
    let f = &mut r.form;
    field(ui, "도구 이름", "내 도구", &mut f.name);
    field(ui, "실행 명령", "my-tool --chat", &mut f.place);
    say(
        ui,
        "비밀번호나 API 키는 명령에 적지 마세요. 적은 그대로 파일에 남아요",
    );
    say(
        ui,
        "답이 채팅으로 오지 않아서 도구 화면에서 이야기해요. 회의에는 부를 수 없어요",
    );
    if add(ui, "연결하기", filled(&[&f.name, &f.place])) {
        out.push(ToolOrder::AddOwn {
            name: f.name.trim().into(),
            command: f.place.trim().into(),
        });
        r.added = Some((v.tools.own.len(), v.tools.models.len()));
    }
}

fn new_model(ui: &mut Ui, v: &ToolsView, r: &mut ToolRoom, out: &mut Vec<ToolOrder>) {
    ui.label(theme::title("내 모델 등록"));
    say(
        ui,
        "이 컴퓨터나 내 서버에 띄운 모델을 Claude Code나 Codex 직원이 쓰게 해요",
    );
    ui.add_space(6.0);
    let f = &mut r.form;
    field(ui, "이름", "집 서버", &mut f.name);
    field(ui, "주소", "http://localhost:11434", &mut f.place);
    field(ui, "모델 이름", "qwen3-coder", &mut f.model);
    ui.add_space(4.0);
    say(
        ui,
        "SSH로만 갈 수 있는 서버는 먼저 터미널에서 포트를 이은 뒤 localhost 주소를 적어 주세요",
    );
    ui.label(small("ssh -N -L 8000:localhost:8000 내서버").background_color(SHADE));
    say(ui, "API 키가 필요한 서버는 아직 쓸 수 없어요");
    say(
        ui,
        "등록하면 짧은 말을 걸어 연결을 확인해요. 큰 모델은 처음에 몇 분 걸릴 수 있어요",
    );
    if add(ui, "등록하고 확인", filled(&[&f.name, &f.place, &f.model])) {
        out.push(ToolOrder::AddModel {
            name: f.name.trim().into(),
            address: f.place.trim().into(),
            model: f.model.trim().into(),
        });
        r.added = Some((v.tools.own.len(), v.tools.models.len()));
    }
}

fn filled(all: &[&str]) -> bool {
    all.iter().all(|s| !s.trim().is_empty())
}

// ---------------------------------------------------------------- 터미널

fn terminal(
    ui: &mut Ui,
    v: &ToolsView,
    t: &ToolTerminal,
    screen: Option<&mut ToolScreen>,
    out: &mut Vec<ToolOrder>,
) {
    let name = v.tools.name(&t.tool);
    let name = if t.login {
        format!("{name} 로그인")
    } else {
        name.into()
    };
    ui.horizontal(|ui| {
        ui.label(theme::title(name));
        right(ui, |ui| {
            if theme::button(ui, "닫기", CARD).clicked() {
                out.push(ToolOrder::Close);
            }
        });
    });
    let text = match &t.stage {
        Stage::Opening => "여는 중이에요",
        Stage::Open if t.login => "여기서 직접 로그인해 주세요. 앱은 비밀번호를 저장하지 않아요",
        Stage::Open => "이 컴퓨터의 터미널이에요. 닫으면 프로그램도 끝나요",
        Stage::Ended => "프로그램이 끝났어요. 닫으면 연결 상태가 보여요",
        Stage::Failed(why) => why,
    };
    let color = match t.stage {
        Stage::Failed(_) => RED,
        _ => MUTED,
    };
    ui.add(Label::new(small(text).color(color)).truncate());
    let rect = ui.available_rect_before_wrap();
    ui.painter().rect_filled(rect, 0.0, INK);
    if let Some(s) = screen {
        let inside = UiBuilder::new().max_rect(rect.shrink(6.0));
        ui.scope_builder(inside, |ui| s.ui(ui, true));
    }
    let edge = Stroke::new(3.0, INK);
    ui.painter()
        .rect_stroke(rect, 0.0, edge, eframe::egui::StrokeKind::Inside);
}
