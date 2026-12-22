//! 테마 관리. 사무실을 옆에 두고 지금 층의 테마를 고르고, 고치고, 만듦.

use crate::{
    art::{self, SAMPLE},
    theme::{self, CARD, GREEN, INK, MUTED, RED, SAND, STONE, Tint, small},
};
use dot_core::{
    building::{BuildingOrder, BuildingView, FloorId, ThemeOrder},
    company::{Desk, Order, Presence, View},
    employee::EmployeeId,
    themes::{self, Bitmap, FILE, OFFICE, Rgb, SLOTS, Slot, Theme},
    tools::Tools,
};
use eframe::egui::{
    Align, Color32, ColorImage, Context, CursorIcon, Frame, Label, Layout, Margin, Panel, Rect,
    Response, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextureHandle, TextureOptions,
    Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use image::{DynamicImage, ImageDecoder, ImageReader, metadata::Orientation};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
};

/// 참고 그림에서 뽑는 색의 수.
const COLORS: usize = 6;
/// 참고 그림은 이만큼까지.
const REFERENCES: usize = 4;
const SCALE: f32 = 2.0;

#[derive(Default)]
pub struct ThemeRoom {
    pub(crate) page: Page,
    /// 테마마다 작은 사무실 그림.
    samples: Vec<(Arc<Theme>, TextureHandle)>,
    /// 복사를 누르기 전의 테마 수. 늘면 새 테마를 고치러 감.
    copied: Option<usize>,
    /// 지울지 되묻는 중.
    removing: bool,
    paint: Paint,
    pub(crate) form: Form,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Page {
    #[default]
    List,
    Edit,
    New,
}

/// 고치는 색 하나.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spot {
    Screen(Slot),
    Office(usize),
}

struct Paint {
    spot: Spot,
    /// 이 테마의 이 색을 불러왔음.
    loaded: Option<(Arc<Theme>, Spot)>,
    /// 색상, 채도, 밝기. 0부터 1까지.
    hsv: [f32; 3],
    code: String,
    name: String,
    /// 저장해 달라고 한 색. 돌아올 때까지 다시 보내지 않음.
    sent: Option<Rgb>,
    /// 저장해 달라고 한 이름.
    named: Option<String>,
}

impl Default for Paint {
    fn default() -> Self {
        Self {
            spot: Spot::Screen(Slot::Sand),
            loaded: None,
            hsv: [0.0; 3],
            code: String::new(),
            name: String::new(),
            sent: None,
            named: None,
        }
    }
}

/// 새 테마를 만드는 칸.
#[derive(Default)]
pub(crate) struct Form {
    pub(crate) name: String,
    pub(crate) concept: String,
    pub(crate) references: Vec<Reference>,
    /// 그림을 맡길 직원.
    pub(crate) by: Option<EmployeeId>,
    reading: Option<Receiver<Found>>,
    /// 읽지 못한 그림.
    trouble: Option<String>,
}

pub(crate) struct Reference {
    pub(crate) path: PathBuf,
    /// 색을 뽑을 칸들.
    pub(crate) px: Vec<Rgb>,
    pub(crate) small: ColorImage,
    pub(crate) texture: Option<TextureHandle>,
}

type Found = Result<Reference, String>;

/// 지금 층이 입은 테마. 찾지 못하면 기본 테마.
pub fn worn(v: &BuildingView) -> Arc<Theme> {
    let at = v.floors.iter().find(|f| Some(&f.floor.id) == v.at.as_ref());
    let id = at.map(|f| f.theme.as_str()).unwrap_or_default();
    let found = v.themes.iter().find(|t| t.id == id);
    found.cloned().unwrap_or_else(themes::base)
}

/// 직원에게 맡겼으면 그 직원.
pub fn theme_room(
    ui: &mut Ui,
    v: &BuildingView,
    floor: &FloorId,
    view: &View,
    r: &mut ThemeRoom,
    out: &mut Vec<BuildingOrder>,
) -> Option<EmployeeId> {
    let now = worn(v);
    if r.copied.is_some_and(|n| v.themes.len() > n) {
        (r.copied, r.page) = (None, Page::Edit);
    }
    if r.page == Page::Edit && now.built_in {
        r.page = Page::List;
    }
    match r.page {
        Page::List => list(ui, v, floor, &now, r, out),
        Page::Edit => edit(ui, v, floor, &now, r, out),
        Page::New => return new(ui, v, floor, view, r, out),
    }
    None
}

fn right<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    ui.with_layout(Layout::right_to_left(Align::Center), body)
        .inner
}

/// 제목과 그 오른쪽의 버튼.
fn head(ui: &mut Ui, title: &str, button: &str, fill: Tint) -> bool {
    let clicked = ui.horizontal(|ui| {
        ui.label(theme::title(title));
        right(ui, |ui| theme::button(ui, button, fill).clicked())
    });
    clicked.inner
}

fn muted(ui: &mut Ui, text: impl Into<String>) {
    ui.add(Label::new(small(text).color(MUTED)).wrap());
}

fn scroll(ui: &mut Ui, id: &str, body: impl FnOnce(&mut Ui)) {
    let s = ScrollArea::vertical().id_salt(id).auto_shrink(false);
    s.show(ui, |ui| {
        theme::keep_bar_room(ui);
        body(ui);
    });
}

fn thin(ui: &mut Ui) {
    let size = vec2(ui.available_width(), 2.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(r, 0.0, theme::EDGE);
}

// ---------------------------------------------------------------- 고르기

fn list(
    ui: &mut Ui,
    v: &BuildingView,
    floor: &FloorId,
    now: &Arc<Theme>,
    r: &mut ThemeRoom,
    out: &mut Vec<BuildingOrder>,
) {
    if head(ui, "테마 관리", "새 테마 만들기", GREEN) {
        (r.page, r.removing) = (Page::New, false);
    }
    let at = v.floors.iter().find(|f| f.floor.id == *floor);
    let text = at.map(|f| {
        format!(
            "{}층 {}에만 입혀요. 누르면 바로 바뀌어요",
            f.floor.number, f.name
        )
    });
    muted(ui, text.unwrap_or_default());
    let foot = Frame::new().inner_margin(Margin {
        top: 10,
        ..Margin::ZERO
    });
    Panel::bottom("theme foot")
        .show_separator_line(false)
        .frame(foot)
        .show(ui, |ui| about(ui, v, floor, now, r, out));
    scroll(ui, "themes", |ui| {
        let gap = ui.spacing().item_spacing.x;
        let wide = ((ui.available_width() - gap) / 2.0).floor();
        for two in v.themes.chunks(2) {
            ui.horizontal(|ui| {
                for t in two {
                    if card(ui, t, t.id == now.id, wide, r) {
                        r.removing = false;
                        let o = Order::Wear(t.id.clone());
                        out.push(BuildingOrder::On(floor.clone(), o));
                    }
                }
            });
        }
        if at.is_some_and(|f| !f.theme.is_empty() && f.theme != now.id) {
            notes(ui, "입던 테마를 찾지 못해 기본 테마를 보여요", &[]);
        }
        if !now.notes.is_empty() {
            notes(ui, "이 테마에서 앱이 바로잡은 것", &now.notes);
        }
    });
}

/// 테마 한 장. 누르면 true.
fn card(ui: &mut Ui, t: &Arc<Theme>, on: bool, wide: f32, r: &mut ThemeRoom) -> bool {
    const EDGE: f32 = 3.0;
    const NAME: f32 = 40.0;
    let tall = SAMPLE.1 as f32 * SCALE;
    let (rect, c) = ui.allocate_exact_size(vec2(wide, tall + NAME + 3.0 * EDGE), Sense::click());
    c.widget_info(|| WidgetInfo::selected(Role::Button, true, on, format!("{} 입기", t.name)));
    let p = ui.painter();
    p.rect_filled(rect, 0.0, INK);
    let fill = if on || c.hovered() || c.has_focus() {
        SAND
    } else {
        CARD
    };
    p.rect_filled(rect.shrink(EDGE), 0.0, fill);
    if c.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let inside = rect.shrink(EDGE);
    let top = Rect::from_min_size(inside.min, vec2(inside.width(), tall));
    // 칸이 그림보다 좁으면 오른쪽을 가림
    let picture = Rect::from_min_size(top.min, vec2(SAMPLE.0 as f32, SAMPLE.1 as f32) * SCALE);
    let texture = sample(ui.ctx(), t, r);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let p = ui.painter().with_clip_rect(top.intersect(ui.clip_rect()));
    p.image(texture.id(), picture, uv, Color32::WHITE);
    let line = Rect::from_min_size(top.left_bottom(), vec2(inside.width(), EDGE));
    ui.painter().rect_filled(line, 0.0, INK);
    let under = Rect::from_min_max(line.left_bottom(), inside.max).shrink2(vec2(10.0, 4.0));
    // 카드의 크기는 위에서 이미 정했음
    let mut inner = ui.new_child(UiBuilder::new().max_rect(under));
    right(&mut inner, |ui| {
        match () {
            () if on => theme::badge(ui, "입는 중", GREEN),
            () if !t.notes.is_empty() => theme::badge(ui, "살펴보기", SAND),
            () if !t.built_in => theme::badge(ui, "내 테마", STONE),
            () => {}
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(
                Label::new(theme::bold(&t.name))
                    .truncate()
                    .selectable(false),
            );
        });
    });
    c.clicked()
}

/// 한 번 만든 그림을 다시 씀.
fn sample(ctx: &Context, t: &Arc<Theme>, r: &mut ThemeRoom) -> TextureHandle {
    if let Some((_, s)) = r.samples.iter().find(|(old, _)| old == t) {
        return s.clone();
    }
    let s = ctx.load_texture("theme", art::sample(t), TextureOptions::NEAREST);
    r.samples.retain(|(old, _)| old.id != t.id);
    r.samples.push((t.clone(), s.clone()));
    s
}

/// 입은 테마의 설명과 할 수 있는 것. 어떤 테마를 골라도 높이가 같음.
fn about(
    ui: &mut Ui,
    v: &BuildingView,
    floor: &FloorId,
    now: &Arc<Theme>,
    r: &mut ThemeRoom,
    out: &mut Vec<BuildingOrder>,
) {
    thin(ui);
    let line = |ui: &mut Ui, text: &str| {
        ui.add(Label::new(small(text).color(MUTED)).truncate());
    };
    ui.label(theme::bold(&now.name));
    line(
        ui,
        if now.about.is_empty() {
            "설명이 없어요"
        } else {
            &now.about
        },
    );
    ui.horizontal(|ui| {
        if r.removing {
            if theme::button(ui, "그대로 두기", CARD).clicked() {
                r.removing = false;
            }
            if theme::button(ui, "지우기", RED).clicked() {
                r.removing = false;
                out.push(BuildingOrder::Theme(ThemeOrder::Remove(now.id.clone())));
            }
            ui.label(small("이 테마를 지울까요?"));
            return;
        }
        if !now.built_in {
            if theme::button(ui, "고치기", GREEN).clicked() {
                r.page = Page::Edit;
            }
            if theme::button(ui, "지우기...", CARD).clicked() {
                r.removing = true;
            }
        }
        let (word, fill) = match now.built_in {
            true => ("복사해서 고치기", GREEN),
            false => ("복사하기", CARD),
        };
        if theme::button(ui, word, fill).clicked() {
            r.copied = Some(v.themes.len());
            out.push(BuildingOrder::Theme(ThemeOrder::Copy {
                from: now.id.clone(),
                name: format!("내 {}", now.name),
                floor: Some(floor.clone()),
            }));
        }
        if !now.built_in {
            tools(ui, v, now, out);
        }
    });
    let others = shared(v, floor, now);
    line(
        ui,
        match others.as_deref() {
            _ if now.built_in => "앱에 든 테마는 그대로 두고, 복사한 것을 고쳐요",
            Some(others) => others,
            None => "이 층만 입고 있어요",
        },
    );
}

/// 되돌리기와 폴더 열기.
fn tools(ui: &mut Ui, v: &BuildingView, now: &Arc<Theme>, out: &mut Vec<BuildingOrder>) {
    let b = ui.add_enabled_ui(now.can_undo, |ui| theme::button(ui, "되돌리기", CARD));
    if b.inner.clicked() {
        out.push(BuildingOrder::Theme(ThemeOrder::Undo(now.id.clone())));
    }
    if theme::button(ui, "폴더 열기", CARD).clicked() {
        // 열리지 않아도 앱에서 할 것은 없음
        let _ = std::process::Command::new("explorer")
            .arg(v.closet.join(&now.id))
            .spawn();
    }
}

/// 고치면 함께 바뀌는 다른 층.
fn shared(v: &BuildingView, floor: &FloorId, now: &Theme) -> Option<String> {
    let others = v.floors.iter().filter(|f| f.floor.id != *floor);
    let others: Vec<_> = others
        .filter(|f| f.theme == now.id)
        .map(|f| format!("{}층 {}", f.floor.number, f.name))
        .collect();
    let text = format!("함께 입은 층: {}. 고치면 함께 바뀌어요", others.join(", "));
    (!others.is_empty()).then_some(text)
}

fn notes(ui: &mut Ui, title: &str, all: &[String]) {
    theme::boxed(SAND).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(theme::bold(title));
        for n in all {
            ui.add(Label::new(small(format!("· {n}"))).wrap());
        }
    });
}

// ---------------------------------------------------------------- 고치기

fn edit(
    ui: &mut Ui,
    v: &BuildingView,
    floor: &FloorId,
    now: &Arc<Theme>,
    r: &mut ThemeRoom,
    out: &mut Vec<BuildingOrder>,
) {
    if head(ui, "테마 고치기", "목록으로", CARD) {
        r.page = Page::List;
    }
    let p = &mut r.paint;
    let same = |l: &(Arc<Theme>, Spot)| l.0 == *now && l.1 == p.spot;
    if !p.loaded.as_ref().is_some_and(same) {
        let c = color(now, p.spot);
        let (h, s, v) = themes::hsv(c);
        (p.hsv, p.code) = ([h / 360.0, s, v], themes::hex(c));
        p.name = now.name.clone();
        (p.sent, p.named) = (None, None);
        p.loaded = Some((now.clone(), p.spot));
    }
    ui.horizontal(|ui| {
        let name = TextEdit::singleline(&mut p.name)
            .margin(Margin::symmetric(10, 7))
            .desired_width(200.0);
        let field = ui.add(name);
        field.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "테마 이름"));
        let name = p.name.trim();
        let asked = p.named.as_deref() == Some(name);
        if field.lost_focus() && !name.is_empty() && name != now.name && !asked {
            let o = ThemeOrder::Rename(now.id.clone(), name.into());
            p.named = Some(name.into());
            out.push(BuildingOrder::Theme(o));
        }
        right(ui, |ui| tools(ui, v, now, out));
    });
    thin(ui);
    ui.label(theme::bold(label(p.spot)));
    let mut done = false;
    let [h, s, l] = p.hsv;
    let at = |h: f32, s: f32, v: f32| theme::paint(themes::from_hsv(h * 360.0, s, v));
    done |= slide(ui, "색상", &mut p.hsv[0], |t| at(t, 0.8, 0.9));
    done |= slide(ui, "채도", &mut p.hsv[1], |t| at(h, t, l.max(0.3)));
    done |= slide(ui, "밝기", &mut p.hsv[2], |t| at(h, s, t));
    let mut new = themes::from_hsv(p.hsv[0] * 360.0, p.hsv[1], p.hsv[2]);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(76.0, 32.0), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, INK);
        ui.painter()
            .rect_filled(rect.shrink(3.0), 0.0, theme::paint(new));
        let code = TextEdit::singleline(&mut p.code)
            .margin(Margin::symmetric(10, 7))
            .desired_width(90.0);
        let field = ui.add(code);
        field.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "색 번호"));
        if field.lost_focus()
            && let Some(c) = themes::parse(p.code.trim())
            && c != color(now, p.spot)
        {
            let (h, s, v) = themes::hsv(c);
            p.hsv = [h / 360.0, s, v];
            (new, done) = (c, true);
        } else if !field.has_focus() {
            p.code = themes::hex(new);
        }
        ui.label(small("막대를 놓으면 저장돼요").color(MUTED));
    });
    if done && new != color(now, p.spot) && p.sent != Some(new) {
        p.sent = Some(new);
        let id = now.id.clone();
        let o = match p.spot {
            Spot::Screen(s) => ThemeOrder::Paint(id, s, new),
            Spot::Office(n) => ThemeOrder::PaintOffice(id, OFFICE[n].0.into(), new),
        };
        out.push(BuildingOrder::Theme(o));
    }
    thin(ui);
    scroll(ui, "colors", |ui| {
        ui.label(theme::bold("화면의 색").color(MUTED));
        let all = SLOTS.map(|(s, ..)| Spot::Screen(s));
        swatches(ui, now, &all, &mut p.spot);
        ui.add_space(4.0);
        ui.label(theme::bold("사무실의 색").color(MUTED));
        let all: Vec<_> = (0..OFFICE.len()).map(Spot::Office).collect();
        swatches(ui, now, &all, &mut p.spot);
        ui.add_space(4.0);
        let text = format!(
            "가구와 벽, 모자 같은 그림은 폴더의 {FILE}에 있어요. 고쳐서 저장하면 1초 안에 바뀌어요. 방법은 같은 폴더의 GUIDE.md에 있어요"
        );
        muted(ui, text);
        if let Some(text) = shared(v, floor, now) {
            muted(ui, text);
        }
        if !now.notes.is_empty() {
            notes(ui, "앱이 바로잡은 것", &now.notes);
        }
    });
}

fn color(t: &Theme, s: Spot) -> Rgb {
    match s {
        Spot::Screen(s) => t.screen(s),
        Spot::Office(n) => t.office(OFFICE[n].0),
    }
}

fn label(s: Spot) -> &'static str {
    match s {
        Spot::Screen(s) => SLOTS[s as usize].2,
        Spot::Office(n) => OFFICE[n].1,
    }
}

/// 색 견본들. 고른 것은 네 변을 두껍게 두름.
fn swatches(ui: &mut Ui, t: &Theme, all: &[Spot], chosen: &mut Spot) {
    const SIZE: f32 = 34.0;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for s in all {
            let (rect, r) = ui.allocate_exact_size(vec2(SIZE, SIZE), Sense::click());
            let on = *chosen == *s;
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, label(*s)));
            let p = ui.painter();
            p.rect_filled(rect, 0.0, INK);
            let edge = if on { 5.0 } else { 2.0 };
            if on {
                p.rect_filled(rect.shrink(edge), 0.0, CARD);
            }
            let more = if on { 2.0 } else { 0.0 };
            p.rect_filled(rect.shrink(edge + more), 0.0, theme::paint(color(t, *s)));
            if r.hovered() || r.has_focus() {
                let ring = Stroke::new(2.0, theme::YELLOW);
                p.rect_stroke(rect, 0.0, ring, StrokeKind::Outside);
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if r.on_hover_text(small(label(*s))).clicked() {
                *chosen = *s;
            }
        }
    });
}

/// 색 막대. 놓으면 true.
fn slide(ui: &mut Ui, name: &str, value: &mut f32, at: impl Fn(f32) -> Color32) -> bool {
    const STEPS: usize = 48;
    ui.horizontal(|ui| {
        let (word, _) = ui.allocate_exact_size(vec2(34.0, 24.0), Sense::hover());
        let place = UiBuilder::new().max_rect(word);
        ui.scope_builder(place, |ui| ui.label(small(name).color(MUTED)));
        let size = vec2(ui.available_width(), 24.0);
        let (rect, r) = ui.allocate_exact_size(size, Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::slider(true, f64::from(*value), name));
        let inside = rect.shrink(3.0);
        if let Some(p) = r.interact_pointer_pos() {
            *value = ((p.x - inside.left()) / inside.width()).clamp(0.0, 1.0);
        }
        let p = ui.painter();
        p.rect_filled(rect, 0.0, INK);
        for n in 0..STEPS {
            let x = |n: usize| (inside.left() + inside.width() * n as f32 / STEPS as f32).round();
            let bar = Rect::from_min_max(pos2(x(n), inside.top()), pos2(x(n + 1), inside.bottom()));
            p.rect_filled(bar, 0.0, at((n as f32 + 0.5) / STEPS as f32));
        }
        let x = (inside.left() + inside.width() * *value).round();
        let knob = Rect::from_center_size(pos2(x, rect.center().y), vec2(10.0, rect.height()));
        p.rect_filled(knob, 0.0, INK);
        p.rect_filled(knob.shrink(3.0), 0.0, CARD);
        r.drag_stopped() || r.clicked()
    })
    .inner
}

// ---------------------------------------------------------------- 만들기

fn new(
    ui: &mut Ui,
    v: &BuildingView,
    floor: &FloorId,
    view: &View,
    r: &mut ThemeRoom,
    out: &mut Vec<BuildingOrder>,
) -> Option<EmployeeId> {
    if head(ui, "새 테마 만들기", "그만두기", CARD) {
        r.page = Page::List;
    }
    let f = &mut r.form;
    receive(ui, f);
    let mut asked = None;
    let mut made = false;
    scroll(ui, "new theme", |ui| {
        let name = ui.label(small("이름").color(MUTED));
        let line = TextEdit::singleline(&mut f.name)
            .margin(Margin::symmetric(10, 7))
            .desired_width(f32::INFINITY);
        ui.add(line).labelled_by(name.id);
        let name = ui.label(small("어떤 느낌인가요?").color(MUTED));
        let hint = "예: 버섯 지붕 마을, 밝은 풀밭, 동글동글한 나무 가구";
        let words = TextEdit::multiline(&mut f.concept)
            .hint_text(eframe::egui::RichText::new(hint).color(MUTED))
            .desired_rows(2)
            .desired_width(f32::INFINITY);
        ui.add(words).labelled_by(name.id);
        references(ui, f);
        ui.add_space(2.0);
        ui.label(small("그림까지 바꾸려면 직원에게 맡겨요").color(MUTED));
        let here = |d: &&Desk| !matches!(d.presence, Presence::Out | Presence::Starting);
        let here: Vec<_> = view.desks.iter().filter(here).collect();
        if !here.iter().any(|d| Some(&d.employee.id) == f.by.as_ref()) {
            f.by = None;
        }
        ui.horizontal_wrapped(|ui| {
            let fill = |on| if on { SAND } else { CARD };
            if theme::button(ui, "색만 바꾸기", fill(f.by.is_none())).clicked() {
                f.by = None;
            }
            for d in &here {
                let on = f.by.as_ref() == Some(&d.employee.id);
                let text = format!("{}에게 맡기기", d.employee.name);
                if theme::button(ui, &text, fill(on)).clicked() {
                    f.by = Some(d.employee.id.clone());
                }
            }
        });
        let to = here.iter().find(|d| Some(&d.employee.id) == f.by.as_ref());
        // 글이 바뀌어도 아래의 버튼이 움직이지 않게 자리를 같게 둠
        let size = vec2(ui.available_width(), 76.0);
        ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
            ui.set_min_size(size);
            goes_where(ui, f, to.copied(), &v.tools.tools);
        });
        let ready = !f.name.trim().is_empty()
            && match f.by {
                Some(_) => !f.concept.trim().is_empty() || !f.references.is_empty(),
                None => !f.references.is_empty(),
            };
        let word = if f.by.is_some() {
            "만들고 맡기기"
        } else {
            "만들어 입기"
        };
        let b = ui.add_enabled_ui(ready, |ui| theme::button(ui, word, GREEN));
        if b.inner.clicked() {
            out.push(BuildingOrder::Theme(ThemeOrder::Make {
                name: f.name.trim().into(),
                concept: f.concept.trim().into(),
                colors: colors(f),
                references: f.references.iter().map(|r| r.path.clone()).collect(),
                floor: floor.clone(),
                by: f.by.clone(),
            }));
            (asked, made) = (f.by.clone(), true);
        }
    });
    if made {
        (r.form, r.page) = (Form::default(), Page::List);
    }
    asked
}

/// 적은 것과 그림이 어디로 가는지.
fn goes_where(ui: &mut Ui, f: &Form, to: Option<&Desk>, tools: &Tools) {
    let Some(d) = to else {
        muted(
            ui,
            "참고 그림은 이 컴퓨터에서 색만 뽑고 밖으로 보내지 않아요. 가구와 벽의 모양은 기본 그림 그대로예요",
        );
        return;
    };
    let e = &d.employee;
    let model = e.model.as_ref().and_then(|m| tools.model(m));
    let service = model.map_or_else(|| tools.name(&e.tool), |m| m.name.as_str());
    let pictures = match f.references.len() {
        0 => String::new(),
        n => format!("과 참고 그림 {n}장"),
    };
    let text = format!(
        "받는 곳: {} · {service}\n컨셉 글{pictures}이 이 도구의 서비스로 전송돼요. 파일을 읽고 쓸 때 결재를 부탁할 수 있어요",
        e.name
    );
    theme::boxed(SAND).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(Label::new(small(text)).wrap());
    });
}

fn colors(f: &Form) -> Vec<Rgb> {
    let all: Vec<Rgb> = f.references.iter().flat_map(|r| r.px.clone()).collect();
    themes::pick(&all, COLORS)
}

/// 참고 그림을 넣는 칸과 뽑은 색.
fn references(ui: &mut Ui, f: &mut Form) {
    const TALL: f32 = 84.0;
    ui.label(small("참고 그림").color(MUTED));
    let mut gone = None;
    let shown = theme::boxed(CARD).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.allocate_ui(vec2(ui.available_width(), TALL), |ui| {
            ui.set_min_height(TALL);
            if f.references.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(small("여기로 그림을 끌어다 놓으세요 (PNG, JPG)").color(MUTED))
                });
                return;
            }
            ui.horizontal(|ui| {
                for (n, r) in f.references.iter_mut().enumerate() {
                    if thumb(ui, r, n, TALL).clicked() {
                        gone = Some(n);
                    }
                }
            });
        });
    });
    if let Some(n) = gone {
        f.references.remove(n);
    }
    let over = ui.input(|i| !i.raw.hovered_files.is_empty());
    if over {
        let line = Stroke::new(3.0, theme::YELLOW);
        let r = shown.response.rect;
        ui.painter().rect_stroke(r, 0.0, line, StrokeKind::Outside);
    }
    let found = colors(f);
    ui.horizontal(|ui| {
        let room = f.references.len() < REFERENCES && f.reading.is_none();
        let b = ui.add_enabled_ui(room, |ui| theme::button(ui, "그림 고르기", CARD));
        if b.inner.clicked() {
            f.reading = Some(pick_pictures(ui.ctx().clone()));
        }
        for c in &found {
            let (rect, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
            ui.painter().rect_filled(rect, 0.0, INK);
            ui.painter()
                .rect_filled(rect.shrink(2.0), 0.0, theme::paint(*c));
        }
        let text = match (&f.trouble, found.is_empty()) {
            (Some(t), _) => t.as_str(),
            (None, true) => "그림에서 색을 뽑아 바닥, 벽, 가구에 입혀요",
            (None, false) => "뽑은 색",
        };
        ui.add(Label::new(small(text).color(MUTED)).truncate());
    });
}

/// 참고 그림 하나. 누르면 뺌.
fn thumb(ui: &mut Ui, r: &mut Reference, n: usize, tall: f32) -> Response {
    let small = &r.small;
    let texture = r.texture.get_or_insert_with(|| {
        let options = TextureOptions::LINEAR;
        ui.ctx().load_texture("reference", small.clone(), options)
    });
    let [w, h] = small.resolution().map(|v| v as f32);
    let size = vec2((w / h * tall).clamp(24.0, 104.0), tall);
    let (rect, c) = ui.allocate_exact_size(size, Sense::click());
    c.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("참고 그림 {} 빼기", n + 1)));
    ui.painter().rect_filled(rect, 0.0, INK);
    // 옆으로 긴 그림은 가운데만 보임
    let part = ((size.x / size.y) / (w / h)).min(1.0) / 2.0;
    let uv = Rect::from_min_max(pos2(0.5 - part, 0.0), pos2(0.5 + part, 1.0));
    ui.painter()
        .image(texture.id(), rect.shrink(3.0), uv, Color32::WHITE);
    if c.hovered() || c.has_focus() {
        let word = Rect::from_center_size(rect.center(), vec2(44.0, 24.0));
        ui.painter().rect_filled(word, 0.0, INK);
        let font = eframe::egui::FontId::proportional(theme::SMALL);
        let center = eframe::egui::Align2::CENTER_CENTER;
        ui.painter()
            .text(word.center(), center, "빼기", font, CARD.into());
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    c
}

// ---------------------------------------------------------------- 참고 그림 읽기

fn receive(ui: &Ui, f: &mut Form) {
    let dropped = ui.input(|i| i.raw.dropped_files.clone());
    let dropped: Vec<_> = dropped.iter().map(|d| d.path().to_path_buf()).collect();
    if !dropped.is_empty() && f.reading.is_none() {
        let (tx, rx) = channel();
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || read_all(&dropped, &tx, &ctx));
        f.reading = Some(rx);
    }
    while let Some(found) = f.reading.as_ref().map(Receiver::try_recv) {
        match found {
            Ok(Ok(r)) if f.references.len() < REFERENCES => {
                f.trouble = None;
                f.references.push(r);
            }
            Ok(Ok(_)) => f.trouble = Some(format!("참고 그림은 {REFERENCES}장까지예요")),
            Ok(Err(why)) => f.trouble = Some(why),
            Err(std::sync::mpsc::TryRecvError::Empty) => break,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => f.reading = None,
        }
    }
}

/// 화면이 멈추지 않게 따로 돌림.
fn pick_pictures(ctx: Context) -> Receiver<Found> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let files = rfd::FileDialog::new()
            .add_filter("그림", &["png", "jpg", "jpeg"])
            .pick_files();
        read_all(&files.unwrap_or_default(), &tx, &ctx);
    });
    rx
}

fn read_all(files: &[PathBuf], tx: &Sender<Found>, ctx: &Context) {
    for p in files.iter().take(REFERENCES) {
        let _ = tx.send(read(p));
        ctx.request_repaint();
    }
    ctx.request_repaint();
}

/// PNG나 JPG를 풂. 이름이 아니라 내용을 보고 알아냄.
pub fn decode(bytes: &[u8]) -> Option<Bitmap> {
    let file = ImageReader::new(Cursor::new(bytes));
    let mut file = file.with_guessed_format().ok()?.into_decoder().ok()?;
    // 휴대폰 사진은 누운 채 저장되고 방향이 따로 적혀 있음
    let way = file.orientation().unwrap_or(Orientation::NoTransforms);
    let mut i = DynamicImage::from_decoder(file).ok()?;
    i.apply_orientation(way);
    Some(Bitmap {
        size: (i.width(), i.height()),
        rgba: i.into_rgba8().into_raw(),
    })
}

pub(crate) fn read(path: &Path) -> Found {
    const MOST: usize = 160;
    let bytes = std::fs::read(path).map_err(|_| "그림을 읽을 수 없어요")?;
    let image = decode(&bytes).ok_or("PNG나 JPG 그림만 읽을 수 있어요")?;
    let (w, h) = (image.size.0 as usize, image.size.1 as usize);
    if w == 0 || h == 0 {
        return Err("빈 그림이에요".into());
    }
    // 작게 줄여 색을 뽑고 화면에 보임
    let step = (w.max(h) as f32 / MOST as f32).max(1.0);
    let (sw, sh) = (
        (w as f32 / step).max(1.0) as usize,
        (h as f32 / step).max(1.0) as usize,
    );
    let mut px = vec![];
    let mut small = vec![];
    for y in 0..sh {
        for x in 0..sw {
            let from = (x as f32 * step) as usize + (y as f32 * step) as usize * w;
            let c = &image.rgba[from * 4..from * 4 + 4];
            small.push(Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]));
            // 비치는 칸은 그림의 색이 아님
            if c[3] > 128 {
                px.push([c[0], c[1], c[2]]);
            }
        }
    }
    Ok(Reference {
        path: path.into(),
        px,
        small: ColorImage::new([sw, sh], small),
        texture: None,
    })
}
