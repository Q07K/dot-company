//! 색, 글꼴, 네모난 단추와 칸.

use eframe::egui::{
    self, Button, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId,
    Frame, Margin, Response, RichText, Sense, Stroke, TextStyle, Theme, Ui, style::ScrollStyle,
    vec2,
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

/// 한 픽셀 글꼴이라 12의 배수에서 또렷함.
pub const SMALL: f32 = 12.0;
/// Galmuri14는 15에서 또렷함.
pub const BODY: f32 = 15.0;
const LINE: f32 = 3.0;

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
        s.spacing.scroll = ScrollStyle::solid();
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
        v.widgets.inactive.bg_stroke = Stroke::new(2.0, INK);
        v.widgets.hovered.bg_stroke = Stroke::new(2.0, INK);
    });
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
    let dark = [RED, GREEN, INK].contains(&fill);
    let color = if dark { CARD } else { INK };
    let b = Button::new(small(text).color(color))
        .fill(fill)
        .stroke(line())
        .sense(sense);
    let r = ui.add(b);
    if r.hovered() && ui.is_enabled() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r
}

/// 색 바탕의 짧은 표시.
pub fn badge(ui: &mut Ui, text: &str, fill: Color32) {
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(2.0, INK))
        .inner_margin(Margin::symmetric(6, 3))
        .show(ui, |ui| ui.label(small(text).color(CARD)));
}
