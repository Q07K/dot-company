//! 색, 글꼴, 네모난 단추와 칸.
//!
//! 색의 이름은 여기서 정하고, 무슨 색인지는 지금 입은 테마가 정함.

use dot_core::themes::{self, Dot, Part, Rgb, Slot, Theme};
use eframe::egui::{
    self, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Galley, Id, Margin, Popup, PopupCloseBehavior, Rect, Response, RichText, Role, ScrollArea,
    Sense, Stroke, StrokeKind, Style, TextStyle, TextWrapMode, Ui, UiBuilder, WidgetInfo,
    WidgetText,
    style::{ScrollStyle, StyleModifier},
    vec2,
};
use std::{cell::RefCell, sync::Arc};

/// 색의 자리. 그릴 때 지금 테마의 색이 됨.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tint(Slot);

pub const INK: Tint = Tint(Slot::Ink);
pub const PAPER: Tint = Tint(Slot::Paper);
pub const SHADE: Tint = Tint(Slot::Shade);
pub const CARD: Tint = Tint(Slot::Card);
pub const MUTED: Tint = Tint(Slot::Muted);
pub const RED: Tint = Tint(Slot::Red);
pub const GREEN: Tint = Tint(Slot::Green);
pub const YELLOW: Tint = Tint(Slot::Yellow);
pub const MINE: Tint = Tint(Slot::Mine);
pub const REMOVED: Tint = Tint(Slot::Removed);
/// 맨 위의 띠.
pub const NIGHT: Tint = Tint(Slot::Night);
/// 층 이름이 있는 띠.
pub const TEAL: Tint = Tint(Slot::Teal);
/// 어두운 띠 위의 글.
pub const BRIGHT: Tint = Tint(Slot::Bright);
/// 어두운 띠 위의 덜 중요한 글.
pub const MIST: Tint = Tint(Slot::Mist);
/// 퇴근한 직원의 이름표.
pub const AWAY: Tint = Tint(Slot::Away);
/// 강조. 글을 고른 바탕.
const GOLD: Tint = Tint(Slot::Gold);
/// 도구의 네모.
pub const BRICK: Tint = Tint(Slot::Brick);
pub const BLUE: Tint = Tint(Slot::Blue);
/// 종이 위의 가는 줄과 짙은 그늘.
pub const EDGE: Tint = Tint(Slot::Edge);
/// 책상 위.
pub const WOOD: Tint = Tint(Slot::Wood);
/// 고른 것, 새 소식.
pub const SAND: Tint = Tint(Slot::Sand);
/// 쉬거나 없는 것.
pub const STONE: Tint = Tint(Slot::Stone);

thread_local! {
    /// 지금 입은 테마. 화면은 한 스레드에서만 그림.
    static WORN: RefCell<Arc<Theme>> = RefCell::new(themes::base());
}

/// 지금 입은 테마. 그림을 만들 때 씀.
pub fn worn() -> Arc<Theme> {
    WORN.with(|w| w.borrow().clone())
}

pub fn paint([r, g, b]: Rgb) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl From<Tint> for Color32 {
    fn from(t: Tint) -> Self {
        paint(WORN.with(|w| w.borrow().screen(t.0)))
    }
}

pub const SMALL: f32 = 13.0;
pub const BODY: f32 = 15.0;
pub const TITLE: f32 = 23.0;
const LINE: f32 = 3.0;

fn thick() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn set(ctx: &Context) {
    let mut f = FontDefinitions::default();
    let mut add = |name: &str, data: FontData| {
        f.font_data.insert(name.into(), Arc::new(data));
    };
    add(
        "regular",
        FontData::from_static(include_bytes!("../assets/fonts/Pretendard-Regular.otf")),
    );
    add(
        "bold",
        FontData::from_static(include_bytes!("../assets/fonts/Pretendard-Bold.otf")),
    );
    // 도구 화면 글꼴은 윈도에 있는 것을 씀. 없으면 egui 기본 글꼴
    let mut mono = vec![];
    let windows = std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into());
    let fonts = std::path::Path::new(&windows).join("Fonts");
    for (name, file) in [("cascadia", "CascadiaMono.ttf"), ("malgun", "malgun.ttf")] {
        if let Ok(b) = std::fs::read(fonts.join(file)) {
            add(name, FontData::from_owned(b));
            mono.push(name.to_string());
        }
    }
    let rest = f.families[&FontFamily::Proportional].clone();
    let after = |first: &str| [vec![first.to_string()], rest.clone()].concat();
    f.families
        .insert(FontFamily::Proportional, after("regular"));
    f.families.insert(thick(), after("bold"));
    let m = f.families.entry(FontFamily::Monospace).or_default();
    m.splice(0..0, mono);
    ctx.set_fonts(f);

    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(SMALL)),
            (TextStyle::Body, FontId::proportional(BODY)),
            (TextStyle::Button, FontId::proportional(SMALL)),
            (TextStyle::Heading, FontId::proportional(TITLE)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
        s.spacing.item_spacing = vec2(8.0, 8.0);
        // 막대가 생기고 사라져도 내용의 너비가 바뀌지 않게 위에 띄움
        s.spacing.scroll = ScrollStyle {
            floating_width: BAR - 6.0,
            bar_width: BAR - 6.0,
            floating_allocated_width: 0.0,
            dormant_background_opacity: 0.6,
            dormant_handle_opacity: 1.0,
            active_background_opacity: 0.6,
            active_handle_opacity: 1.0,
            interact_background_opacity: 0.6,
            interact_handle_opacity: 1.0,
            ..ScrollStyle::floating()
        };
        s.spacing.button_padding = vec2(10.0, 7.0);
        for w in [
            &mut s.visuals.widgets.noninteractive,
            &mut s.visuals.widgets.inactive,
            &mut s.visuals.widgets.hovered,
            &mut s.visuals.widgets.active,
            &mut s.visuals.widgets.open,
        ] {
            w.corner_radius = CornerRadius::ZERO;
            w.expansion = 0.0;
        }
        color(s);
    });
    ctx.data_mut(|d| d.insert_temp(worn_id(), worn()));
}

fn worn_id() -> Id {
    Id::unique("worn theme")
}

/// 테마를 입음. 화면을 그리기 전에 부름. 색과 그림만 바뀌고 자리와 크기는 그대로임.
pub fn wear(ui: &mut Ui, theme: &Arc<Theme>) {
    WORN.with(|w| w.replace(theme.clone()));
    let old = ui.data(|d| d.get_temp::<Arc<Theme>>(worn_id()));
    if old.as_ref() == Some(theme) {
        return;
    }
    ui.ctx().all_styles_mut(color);
    ui.data_mut(|d| d.insert_temp(worn_id(), theme.clone()));
    ui.reset_style();
}

/// egui가 스스로 칠하는 색.
fn color(s: &mut Style) {
    let v = &mut s.visuals;
    v.override_text_color = Some(INK.into());
    v.panel_fill = PAPER.into();
    v.extreme_bg_color = CARD.into();
    v.text_cursor.stroke = Stroke::new(2.0, INK);
    v.selection.bg_fill = GOLD.into();
    v.selection.stroke = Stroke::new(LINE, INK);
    v.widgets.noninteractive.bg_stroke = Stroke::new(2.0, SHADE);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.bg_stroke = Stroke::new(LINE, INK);
    }
}

/// 스크롤 막대의 자리.
const BAR: f32 = 14.0;

/// 스크롤되는 칸의 맨 처음에 부름. 막대의 자리를 늘 비워 둠.
pub fn keep_bar_room(ui: &mut Ui) {
    ui.set_max_width(ui.available_width() - BAR);
}

pub fn line() -> Stroke {
    Stroke::new(LINE, INK)
}

pub fn boxed(fill: Tint) -> Frame {
    Frame::new()
        .fill(fill.into())
        .stroke(line())
        .inner_margin(Margin::symmetric(12, 9))
}

pub fn small(text: impl Into<String>) -> RichText {
    RichText::new(text)
        .size(SMALL)
        .family(FontFamily::Proportional)
}

/// 창은 바탕을 칠해 주지 않음. 화면을 그리기 전에 부름.
pub fn background(ui: &Ui) {
    ui.painter().rect_filled(ui.max_rect(), 0.0, PAPER);
}

/// `fill`이 짙으면 밝은 글자를 씀.
pub fn button(ui: &mut Ui, text: &str, fill: Tint) -> Response {
    button_with(ui, text, fill, Sense::click(), f32::INFINITY)
}

/// 마우스로만 누를 수 있음. 키보드로 옮겨 가거나 눌리지 않음.
pub fn mouse_button(ui: &mut Ui, text: &str, fill: Tint) -> Response {
    button_with(ui, text, fill, Sense::CLICK, f32::INFINITY)
}

/// 고를 것 하나. 마우스로만 누를 수 있고, 글이 길면 `wide` 안에서 줄을 바꿈.
pub fn choice(ui: &mut Ui, text: &str, fill: Tint, wide: f32) -> Response {
    button_with(ui, text, fill, Sense::CLICK, wide)
}

fn button_with(ui: &mut Ui, text: &str, fill: Tint, sense: Sense, wide: f32) -> Response {
    let color = on(fill);
    // egui의 단추는 상태마다 크기가 달라져 옆과 아래를 밀어냄. 크기는 글로만 정함
    let font = FontId::proportional(SMALL);
    let edge = ui.spacing().button_padding * 2.0;
    // 올림해도 `wide`를 넘지 않게 함
    let galley = ui
        .painter()
        .layout(text.into(), font, color, wide - edge.x - 1.0);
    let size = galley.size() + edge;
    let (_, r) = ui.allocate_exact_size(size.ceil(), sense);
    face(ui, &r, galley, text, fill);
    r
}

/// 단추의 모습. 자리와 크기는 상태가 바뀌어도 같음.
fn face(ui: &Ui, r: &Response, galley: Arc<Galley>, text: &str, fill: Tint) {
    let (rect, color) = (r.rect, on(fill));
    r.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    ui.painter().rect_filled(rect, 0.0, INK);
    ui.painter().rect_filled(rect.shrink(LINE), 0.0, fill);
    let at = (rect.center() - galley.size() / 2.0).round();
    let down = r.is_pointer_button_down_on() && ui.is_enabled();
    bevel(ui, rect.shrink(LINE), 3.0, shade(fill), down);
    ui.painter().galley(at, galley, color);
    if r.has_focus() {
        let ring = Stroke::new(2.0, YELLOW);
        ui.painter()
            .rect_stroke(rect, 0.0, ring, StrokeKind::Outside);
    }
    if r.hovered() && ui.is_enabled() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

/// 누르면 고를 것이 위에 겹쳐 뜨는 칸. 자리와 크기는 고른 것과 상관없이 같음.
pub fn pick(ui: &mut Ui, name: &str, now: &str, wide: f32, list: impl FnOnce(&mut Ui)) {
    const ARROW: f32 = 30.0;
    let (rect, r) = ui.allocate_exact_size(vec2(wide, 32.0), Sense::click());
    let galley = short(ui, now, wide - ARROW - 12.0);
    // 가운데가 아니라 왼쪽에 맞춤
    let at = rect.left_center() + vec2(12.0, -galley.size().y / 2.0);
    let empty = ui
        .painter()
        .layout_no_wrap(String::new(), thick_font(SMALL), INK.into());
    face(ui, &r, empty, &format!("{name}: {now}"), CARD);
    ui.painter().galley(at.round(), galley, INK.into());
    let tip = egui::pos2(rect.right() - 18.0, rect.center().y - 4.0).round();
    for n in 0..4 {
        let n = n as f32;
        let dots = Rect::from_min_size(
            tip + vec2(n * 2.0 - 7.0, n * 2.0),
            vec2(14.0 - n * 4.0, 2.0),
        );
        ui.painter().rect_filled(dots, 0.0, INK);
    }
    let edge = Frame::new().fill(CARD.into()).stroke(line());
    Popup::menu(&r)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .frame(edge)
        // 차림표의 모양을 쓰면 스크롤 막대의 색이 달라짐
        .style(StyleModifier::default())
        .gap(2.0)
        .show(|ui| {
            ui.set_width(wide - LINE * 2.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height(ITEM * 9.5)
                .show(ui, |ui| {
                    keep_bar_room(ui);
                    list(ui);
                });
        });
}

const ITEM: f32 = 30.0;

/// 한 줄로 쓰고 `wide`를 넘으면 줄임.
fn short(ui: &Ui, text: &str, wide: f32) -> Arc<Galley> {
    let text = WidgetText::from(small(text).color(INK));
    text.into_galley(ui, Some(TextWrapMode::Truncate), wide, TextStyle::Small)
}

/// `pick`의 목록에 있는 것 하나. 고르면 목록을 닫음.
pub fn item(ui: &mut Ui, text: &str, on: bool) -> bool {
    let size = vec2(ui.available_width(), ITEM);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), on, text));
    if on {
        ui.painter().rect_filled(rect, 0.0, SAND);
    }
    if ui.is_enabled() && (r.hovered() || r.has_focus()) {
        let ring = Stroke::new(2.0, INK);
        ui.painter()
            .rect_stroke(rect, 0.0, ring, StrokeKind::Inside);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let galley = short(ui, text, rect.width() - 20.0);
    let at = rect.left_center() + vec2(10.0, -galley.size().y / 2.0);
    ui.painter().galley(at.round(), galley, INK.into());
    if r.clicked() {
        ui.close();
    }
    r.clicked()
}

/// 정해진 자리를 다 쓰는 큰 단추. 마우스로만 누를 수 있음.
pub fn large_button(ui: &mut Ui, rect: Rect, text: &str, fill: Tint) -> Response {
    let size = if rect.width() > 140.0 { 2.0 } else { 1.0 };
    let font = thick_font(SMALL * size);
    let galley = ui.painter().layout_no_wrap(text.into(), font, on(fill));
    let r = ui.allocate_rect(rect, Sense::CLICK);
    face(ui, &r, galley, text, fill);
    r
}

/// 색 바탕의 짧은 표시.
pub fn badge(ui: &mut Ui, text: &str, fill: Tint) {
    let font = FontId::proportional(SMALL);
    let galley = ui.painter().layout_no_wrap(text.into(), font, on(fill));
    let size = (galley.size() + vec2(16.0, 10.0)).ceil();
    let (rect, r) = ui.allocate_exact_size(size, Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    let p = ui.painter();
    p.rect_filled(rect, 0.0, INK);
    p.rect_filled(rect.shrink(2.0), 0.0, fill);
    let at = rect.center() - galley.size() / 2.0;
    p.galley(at.round(), galley, on(fill));
}

/// 이름의 점. 띠에 묻히는 색이면 다른 색을 씀.
pub fn spark() -> Tint {
    let theme = worn();
    let seen = |t: &Tint| themes::contrast(theme.screen(t.0), theme.screen(NIGHT.0)) >= 3.0;
    [GOLD, YELLOW].into_iter().find(seen).unwrap_or(BRIGHT)
}

/// 바탕 위에서 읽히는 글자색.
fn on(fill: Tint) -> Color32 {
    let full = [RED, GREEN, INK, NIGHT, YELLOW, MUTED].contains(&fill);
    if full { CARD.into() } else { INK.into() }
}

fn darker(a: Tint, b: Tint) -> Color32 {
    let (a, b) = (Color32::from(a), Color32::from(b));
    if a.intensity() <= b.intensity() { a } else { b }
}

/// 입체로 보이게 하는 그늘의 색.
fn shade(fill: Tint) -> Color32 {
    match fill {
        CARD | PAPER => SHADE.into(),
        SHADE => EDGE.into(),
        _ => Color32::from(fill).lerp_to_gamma(darker(INK, CARD), 0.3),
    }
}

/// 네모의 오른쪽과 아래에 그늘을 넣음. 누르고 있으면 반대쪽.
fn bevel(ui: &Ui, r: Rect, wide: f32, color: impl Into<Color32>, down: bool) {
    let color = color.into();
    let (a, b) = if down {
        let side = Rect::from_min_size(r.min, vec2(wide, r.height()));
        (side, Rect::from_min_size(r.min, vec2(r.width(), wide)))
    } else {
        let side = Rect::from_min_max(r.right_top() - vec2(wide, 0.0), r.max);
        let under = Rect::from_min_max(r.left_bottom() - vec2(0.0, wide), r.max);
        (side, under)
    };
    ui.painter().rect_filled(a, 0.0, color);
    ui.painter().rect_filled(b, 0.0, color);
}

/// 종이 한 장. 칸의 바탕과 테두리.
pub fn sheet(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    const INSIDE: f32 = 18.0;
    let r = ui.max_rect();
    ui.painter().rect_filled(r, 0.0, INK);
    ui.painter().rect_filled(r.shrink(LINE), 0.0, CARD);
    ui.painter().rect_filled(r.shrink(LINE + 2.0), 0.0, PAPER);
    bevel(ui, r.shrink(LINE), 4.0, SHADE, false);
    corners(ui, r.shrink(LINE + 2.0));
    let inside = UiBuilder::new().max_rect(r.shrink(INSIDE));
    ui.scope_builder(inside, body);
}

/// 테마가 정한 장식을 네 모서리에 놓음. 글이 놓이는 자리에는 닿지 않음.
fn corners(ui: &Ui, r: Rect) {
    const DOT: f32 = 2.0;
    let theme = worn();
    let art = theme.art(Part::Corner);
    let (w, _) = art.size;
    for (n, dot) in art.px.iter().enumerate() {
        let Dot::Color(c) = *dot else { continue };
        let (x, y) = ((n as i32 % w) as f32 * DOT, (n as i32 / w) as f32 * DOT);
        for (corner, x, y) in [
            (r.left_top(), x, y),
            (r.right_top(), -x - DOT, y),
            (r.left_bottom(), x, -y - DOT),
            (r.right_bottom(), -x - DOT, -y - DOT),
        ] {
            let spot = Rect::from_min_size(corner + vec2(x, y), egui::Vec2::splat(DOT));
            ui.painter().rect_filled(spot, 0.0, paint(c));
        }
    }
}

pub fn thick_font(size: f32) -> FontId {
    FontId::new(size, thick())
}

/// 작고 굵은 글.
pub fn bold(text: impl Into<String>) -> RichText {
    RichText::new(text).size(SMALL).family(thick())
}

/// 큰 제목.
pub fn title(text: impl Into<String>) -> RichText {
    bold(text).size(TITLE)
}

/// 고르는 칸. 누르면 `on`을 바꿈.
pub fn check(ui: &mut Ui, on: &mut bool, text: &str, font: FontId) -> Response {
    const BOX: f32 = 18.0;
    let enabled = ui.is_enabled();
    let color: Color32 = if enabled { INK } else { MUTED }.into();
    let galley = ui.painter().layout_no_wrap(text.into(), font, color);
    let size = vec2(BOX + 8.0 + galley.size().x, galley.size().y.max(BOX + 4.0));
    let (rect, mut r) = ui.allocate_exact_size(size.ceil(), Sense::click());
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    r.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, *on, text));
    let corner = rect.left_center() - vec2(0.0, BOX / 2.0);
    let spot = Rect::from_min_size(corner.round(), egui::Vec2::splat(BOX));
    let p = ui.painter();
    p.rect_filled(spot, 0.0, color);
    let fill = match () {
        () if *on => GREEN,
        () if enabled && (r.hovered() || r.has_focus()) => SAND,
        () => CARD,
    };
    p.rect_filled(spot.shrink(LINE), 0.0, fill);
    if *on {
        // 픽셀로 찍은 체크 표시
        for (x, y) in [
            (4.0, 8.0),
            (6.0, 10.0),
            (8.0, 8.0),
            (10.0, 6.0),
            (12.0, 4.0),
        ] {
            let dot = Rect::from_min_size(spot.min + vec2(x, y), vec2(2.0, 4.0));
            p.rect_filled(dot, 0.0, CARD);
        }
    }
    let at = egui::pos2(spot.right() + 8.0, rect.center().y - galley.size().y / 2.0);
    p.galley(at.round(), galley, color);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use dot_core::themes::{Closet, contrast};

    /// 버튼과 꼬리표의 글. 사람이 넣은 아무 색에서도 지켜지는 것은
    /// `themes.rs`의 `PAIRS`가 같은 짝(밝은 칸과 초록, 빨강)으로 시험함.
    #[test]
    fn words_on_buttons_are_readable_in_every_theme() {
        let all = Closet::open("no such folder".into(), |_| None);
        for t in all.all() {
            WORN.with(|w| w.replace(t.clone()));
            let ratio =
                |a: Color32, b: Color32| contrast([a.r(), a.g(), a.b()], [b.r(), b.g(), b.b()]);
            for fill in [RED, GREEN, CARD, SAND, STONE, MINE, REMOVED, SHADE] {
                let r = ratio(on(fill), fill.into());
                assert!(r >= 4.5, "{}: {fill:?} {r}", t.name);
            }
            // 층 번호는 크고 굵은 글임
            assert!(ratio(on(YELLOW), YELLOW.into()) >= 3.0, "{}", t.name);
            // 허용과 거절은 글을 읽지 않아도 다른 색임
            let (allow, refuse) = (Color32::from(GREEN), Color32::from(RED));
            assert!(
                allow.g() > allow.r() && refuse.r() > refuse.g(),
                "{}",
                t.name
            );
        }
    }
}
