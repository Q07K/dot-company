//! 색, 글꼴, 네모난 단추와 칸.

use eframe::egui::{
    self, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Galley, Margin, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind, TextStyle, Theme,
    Ui, UiBuilder, WidgetInfo, style::ScrollStyle, vec2,
};
use std::sync::Arc;

pub const INK: Color32 = Color32::from_rgb(0x2a, 0x24, 0x33);
pub const PAPER: Color32 = Color32::from_rgb(0xf4, 0xec, 0xd8);
pub const SHADE: Color32 = Color32::from_rgb(0xe8, 0xdc, 0xc0);
pub const CARD: Color32 = Color32::from_rgb(0xff, 0xfa, 0xf0);
pub const MUTED: Color32 = Color32::from_rgb(0x6f, 0x64, 0x5a);
pub const RED: Color32 = Color32::from_rgb(0xc8, 0x40, 0x2f);
pub const GREEN: Color32 = Color32::from_rgb(0x2f, 0x7d, 0x69);
pub const YELLOW: Color32 = Color32::from_rgb(0xb9, 0x80, 0x22);
pub const MINE: Color32 = Color32::from_rgb(0xcf, 0xe8, 0xd8);
pub const REMOVED: Color32 = Color32::from_rgb(0xf4, 0xcd, 0xc3);
pub const NIGHT: Color32 = Color32::from_rgb(0x1d, 0x2b, 0x30);
/// 층 이름이 있는 띠.
pub const TEAL: Color32 = Color32::from_rgb(0x3f, 0x5f, 0x66);
/// 어두운 띠 위의 덜 중요한 글.
pub const MIST: Color32 = Color32::from_rgb(0xb4, 0xc4, 0xbf);
/// 도구의 네모.
pub const BRICK: Color32 = Color32::from_rgb(0xb8, 0x64, 0x4a);
pub const BLUE: Color32 = Color32::from_rgb(0x41, 0x5f, 0x8f);
/// 종이 위의 가는 줄과 짙은 그늘.
pub const EDGE: Color32 = Color32::from_rgb(0xcb, 0xbb, 0x97);
/// 책상 위.
pub const WOOD: Color32 = Color32::from_rgb(0x8a, 0x5a, 0x3c);
/// 고른 것, 새 소식.
pub const SAND: Color32 = Color32::from_rgb(0xf3, 0xd9, 0xa0);
/// 쉬거나 없는 것.
pub const STONE: Color32 = Color32::from_rgb(0xe3, 0xdd, 0xcf);

/// 한 픽셀 글꼴이라 12의 배수에서 또렷함.
pub const SMALL: f32 = 12.0;
/// Galmuri14는 15에서 또렷함.
pub const BODY: f32 = 15.0;
const LINE: f32 = 3.0;

fn thick() -> FontFamily {
    FontFamily::Name("bold".into())
}

fn big() -> FontFamily {
    FontFamily::Name("big".into())
}

pub fn set(ctx: &Context) {
    let mut f = FontDefinitions::default();
    let mut add = |name: &str, data: FontData| {
        f.font_data.insert(name.into(), Arc::new(data));
    };
    add(
        "small",
        FontData::from_static(include_bytes!("../assets/fonts/Galmuri11.ttf")),
    );
    add(
        "big",
        FontData::from_static(include_bytes!("../assets/fonts/Galmuri14.ttf")),
    );
    add(
        "bold",
        FontData::from_static(include_bytes!("../assets/fonts/Galmuri11-Bold.ttf")),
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
    f.families.insert(FontFamily::Proportional, after("small"));
    f.families.insert(big(), after("big"));
    f.families.insert(thick(), after("bold"));
    let m = f.families.entry(FontFamily::Monospace).or_default();
    m.splice(0..0, mono);
    ctx.set_fonts(f);

    ctx.set_theme(Theme::Light);
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(SMALL)),
            (TextStyle::Body, FontId::new(BODY, big())),
            (TextStyle::Button, FontId::proportional(SMALL)),
            (TextStyle::Heading, FontId::new(BODY * 2.0, big())),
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
        let v = &mut s.visuals;
        v.override_text_color = Some(INK);
        v.panel_fill = PAPER;
        v.extreme_bg_color = CARD;
        v.text_cursor.stroke = Stroke::new(2.0, INK);
        v.selection.bg_fill = Color32::from_rgb(0xe0, 0xa6, 0x3a);
        v.selection.stroke = Stroke::new(LINE, INK);
        v.widgets.noninteractive.bg_stroke = Stroke::new(2.0, SHADE);
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = CornerRadius::ZERO;
            w.expansion = 0.0;
        }
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.bg_stroke = Stroke::new(LINE, INK);
        }
    });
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

pub fn boxed(fill: Color32) -> Frame {
    Frame::new()
        .fill(fill)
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
pub fn button(ui: &mut Ui, text: &str, fill: Color32) -> Response {
    button_with(ui, text, fill, Sense::click())
}

/// 마우스로만 누를 수 있음. 키보드로 옮겨 가거나 눌리지 않음.
pub fn mouse_button(ui: &mut Ui, text: &str, fill: Color32) -> Response {
    button_with(ui, text, fill, Sense::CLICK)
}

fn button_with(ui: &mut Ui, text: &str, fill: Color32, sense: Sense) -> Response {
    let color = on(fill);
    // egui의 단추는 상태마다 크기가 달라져 옆과 아래를 밀어냄. 크기는 글로만 정함
    let font = FontId::proportional(SMALL);
    let galley = ui.painter().layout_no_wrap(text.into(), font, color);
    let size = galley.size() + ui.spacing().button_padding * 2.0;
    let (_, r) = ui.allocate_exact_size(size.ceil(), sense);
    face(ui, &r, galley, text, fill);
    r
}

/// 단추의 모습. 자리와 크기는 상태가 바뀌어도 같음.
fn face(ui: &Ui, r: &Response, galley: Arc<Galley>, text: &str, fill: Color32) {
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

/// 정해진 자리를 다 쓰는 큰 단추. 마우스로만 누를 수 있음.
pub fn large_button(ui: &mut Ui, rect: Rect, text: &str, fill: Color32) -> Response {
    let size = if rect.width() > 140.0 { 2.0 } else { 1.0 };
    let font = thick_font(SMALL * size);
    let galley = ui.painter().layout_no_wrap(text.into(), font, on(fill));
    let r = ui.allocate_rect(rect, Sense::CLICK);
    face(ui, &r, galley, text, fill);
    r
}

/// 색 바탕의 짧은 표시.
pub fn badge(ui: &mut Ui, text: &str, fill: Color32) {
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

/// 바탕 위에서 읽히는 글자색.
fn on(fill: Color32) -> Color32 {
    let dark = [RED, GREEN, INK, NIGHT, YELLOW, MUTED].contains(&fill);
    if dark { CARD } else { INK }
}

/// 입체로 보이게 하는 그늘의 색.
fn shade(fill: Color32) -> Color32 {
    match fill {
        CARD | PAPER => SHADE,
        SHADE => EDGE,
        _ => fill.lerp_to_gamma(INK, 0.3),
    }
}

/// 네모의 오른쪽과 아래에 그늘을 넣음. 누르고 있으면 반대쪽.
fn bevel(ui: &Ui, r: Rect, wide: f32, color: Color32, down: bool) {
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
    let inside = UiBuilder::new().max_rect(r.shrink(INSIDE));
    ui.scope_builder(inside, body);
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
    bold(text).size(SMALL * 2.0)
}

/// 고르는 칸. 누르면 `on`을 바꿈.
pub fn check(ui: &mut Ui, on: &mut bool, text: &str, font: FontId) -> Response {
    const BOX: f32 = 18.0;
    let enabled = ui.is_enabled();
    let color = if enabled { INK } else { MUTED };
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
