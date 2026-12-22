//! 사무실 그림과 그 위의 직원. 누르면 그 직원을 돌려줌.

use crate::{
    art::{self, Person, Place, Scene},
    theme::{self, AWAY, CARD, INK, RED, Tint, small},
};
use dot_core::{
    chat::Item,
    company::{Desk, Presence, Wait},
    meeting::Meeting,
    themes::{LOOKS, Theme},
};
use eframe::egui::{
    Align2, Color32, CursorIcon, FontId, Pos2, Rect, Role, ScrollArea, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, Vec2, WidgetInfo, pos2,
    scroll_area::{ScrollBarVisibility, ScrollSource},
    style::ScrollAnimation,
    vec2,
};
use std::sync::Arc;

/// 픽셀 그림은 정수배로만 키움.
const SCALE: f32 = 2.0;
/// 낮은 창에서 가려도 되는 벽 위쪽.
const CUT: i32 = 31;
/// 이보다 멀리 끌어야 사무실이 움직임.
const TREMBLE: f32 = 6.0;

pub fn waits(d: &Desk) -> Option<Wait> {
    d.waits()
}

/// 직원의 마지막 말 첫 줄.
pub fn last_words(d: &Desk) -> Option<&str> {
    d.chat.items.iter().rev().find_map(|i| match i {
        Item::Said { text, .. } => text.lines().find(|l| !l.trim().is_empty()),
        Item::Report { report, .. } if !report.title.is_empty() => Some(&report.title),
        Item::Report { .. } => Some("보고서를 가져왔어요"),
        _ => None,
    })
}

/// 상태에 따라 직원이 있을 곳. 책상보다 직원이 많으면 나머지는 목록에만 나옴.
pub fn places(desks: &[Desk], meeting: Option<&Meeting>) -> Vec<Person> {
    let mut rests = 0..art::RESTS.len();
    let brings = |d: &Desk| meeting.is_some_and(|m| brings_report(m, d));
    let mut report = desks.iter().any(brings);
    let desks = desks.iter().enumerate().take(art::DESKS.len());
    let here = desks.filter(|(_, d)| d.presence != Presence::Out);
    here.map(|(n, d)| {
        let wait = waits(d);
        let open = meeting.filter(|m| m.is_open());
        let chair = open.and_then(|m| m.people.iter().position(|p| p.id == d.employee.id));
        let resting = d.presence == Presence::Idle && wait.is_none() && chair.is_none();
        let brings = brings(d);
        let resting = resting && !brings;
        let rest = if resting { rests.next() } else { None };
        // 내 자리 앞에는 한 사람씩 옴
        let reports = d.report().is_some() && !std::mem::replace(&mut report, true);
        Person {
            look: d.employee.look(),
            desk: n,
            place: match rest {
                _ if brings => Place::Report,
                _ if chair.is_some() => Place::Meet(chair.unwrap_or(0)),
                _ if reports => Place::Report,
                Some(r) => Place::Rest(r),
                None => Place::Desk(n),
            },
            calls: wait.is_some_and(|w| w != Wait::Done),
            talks: open.is_some_and(|m| m.busy() == Some(&d.employee.id)),
        }
    })
    .collect()
}

/// 다 쓴 회의 보고서를 들고 온 직원인지.
pub fn brings_report(m: &Meeting, d: &Desk) -> bool {
    let writer = m.people.first().is_some_and(|p| p.id == d.employee.id);
    let free = waits(d).is_none() && d.presence == Presence::Idle;
    writer && free && !m.is_open() && m.calls_me()
}

/// 사무실에 붙이는 말.
#[derive(Clone, Copy, Default)]
pub struct Sign<'a> {
    /// 내 자리의 말풍선.
    pub me: Option<&'a str>,
    /// 첫 직원 자리를 점선으로 보임.
    pub first_desk: bool,
    pub dark: bool,
    /// 열린 회의나 아직 보지 않은 보고서.
    pub meeting: Option<&'a Meeting>,
}

#[derive(Default)]
pub struct Office {
    drawn: Option<(Scene, TextureHandle)>,
    /// 좁은 창에서 고른 직원이 보이게 한 번 옮김.
    shown: Option<usize>,
    /// 지난번에 그린 자리. 알림을 이 위에 띄움.
    pub area: Option<Rect>,
    /// 채팅을 열기 전에 보던 자리. 채팅 중에 사람이 옮기면 돌아가지 않음.
    before: Vec2,
    moved: bool,
    dragging: bool,
}

/// 사무실에서 누른 것.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Person(usize),
    EmptyDesk,
    MeetingRoom,
}

impl Office {
    /// 자리에 맞는 그림을 만들어 둠. 위에서 가린 칸 수를 돌려줌.
    fn draw(&mut self, ui: &Ui, area: Vec2, people: Vec<Person>, dark: bool) -> i32 {
        let (wide, tall) = (area.x.ceil() as i32, area.y.ceil() as i32);
        let cut = (art::PLAN.1 - tall).clamp(0, CUT);
        let scene = Scene {
            theme: theme::worn(),
            size: (wide.max(art::PLAN.0), tall.max(art::PLAN.1 - CUT)),
            cut,
            people,
            dark,
        };
        if self.drawn.as_ref().is_none_or(|(s, _)| *s != scene) {
            let image = art::office(&scene);
            let t = ui
                .ctx()
                .load_texture("office", image, TextureOptions::NEAREST);
            self.drawn = Some((scene, t));
        }
        cut
    }

    /// 다른 방 뒤로 어둡게 보이는 사무실. 끌거나 누를 수 없음.
    pub fn behind(&mut self, ui: &Ui, desks: &[Desk], meeting: Option<&Meeting>) {
        let area = ui.available_rect_before_wrap();
        self.area = Some(area);
        self.draw(ui, area.size() / SCALE, places(desks, meeting), true);
        let Some((scene, texture)) = &self.drawn else {
            return;
        };
        let size = vec2(scene.size.0 as f32, scene.size.1 as f32) * SCALE;
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let p = ui.painter().with_clip_rect(area);
        let rect = Rect::from_min_size(area.min.round(), size);
        p.image(texture.id(), rect, uv, Color32::WHITE);
    }

    /// 남은 자리를 모두 씀. `whole`은 오른쪽 칸에 가린 데까지의 너비. 가린 곳은 끌어서 봄.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        whole: f32,
        desks: &[Desk],
        chosen: Option<usize>,
        sign: Sign,
    ) -> Option<Click> {
        self.area = Some(ui.available_rect_before_wrap());
        let find = chosen != self.shown;
        self.shown = chosen;
        let area = vec2(whole, ui.available_height()) / SCALE;
        let cut = self.draw(ui, area, places(desks, sign.meeting), sign.dark);
        let (scene, texture) = self.drawn.as_ref()?;
        let size = vec2(scene.size.0 as f32, scene.size.1 as f32) * SCALE;
        // 그림은 창보다 한 칸까지 클 수 있음. 그만큼 끌려 움직이지 않게 함
        let least = vec2(art::PLAN.0 as f32, (art::PLAN.1 - CUT) as f32) * SCALE;
        let room = (area * SCALE).max(least);
        let scroll = ScrollArea::both()
            .id_salt("office")
            .auto_shrink(false)
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
            .scroll_source(ScrollSource::MOUSE_WHEEL);
        let scroll = if find && chosen.is_none() && !self.moved {
            scroll.scroll_offset(self.before)
        } else {
            scroll
        };
        let out = scroll.show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (rect, floor) = ui.allocate_exact_size(room, Sense::drag());
            let floor = floor.on_hover_cursor(CursorIcon::Grab);
            // 직원을 누를 때 손이 조금 떨려도 사무실이 따라 움직이지 않게 함
            let from = ui.input(|i| i.pointer.press_origin());
            let far = |from: Pos2| {
                let now = floor.interact_pointer_pos();
                now.is_some_and(|p| p.distance(from) > TREMBLE)
            };
            self.dragging = floor.dragged() && (self.dragging || from.is_some_and(far));
            if self.dragging {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                ui.scroll_with_delta_animation(floor.drag_delta(), ScrollAnimation::none());
            }
            let rect = Rect::from_min_size(rect.min.round(), size);
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
            let map = Map {
                origin: rect.min,
                cut,
            };
            if sign.dark {
                return None;
            }
            rooms(ui, map);
            if sign.first_desk {
                let desk = map.rect(30, 57, 43, 41);
                let line = Stroke::new(4.0, CARD);
                let corners = [
                    desk.left_top(),
                    desk.right_top(),
                    desk.right_bottom(),
                    desk.left_bottom(),
                    desk.left_top(),
                ];
                let dashes = eframe::egui::Shape::dashed_line(&corners, line, 8.0, 6.0);
                ui.painter().extend(dashes);
                tag(ui, map.at(31, 100), "첫 직원 자리", CARD);
            }
            let room = !desks.is_empty() && meeting_room(ui, map);
            let mut clicked = room.then_some(Click::MeetingRoom);
            if let Some(n) = people(ui, map, desks, sign.meeting, chosen, find) {
                clicked = Some(Click::Person(n));
            }
            if !desks.is_empty() && empty_desk(ui, map, desks.len()) {
                clicked = Some(Click::EmptyDesk);
            }
            if let Some(text) = sign.me {
                bubble(ui, map.at(art::BOSS.0 + 8, art::BOSS.1 - 3), text, false);
            }
            clicked
        });
        let moved = ui.input(|i| {
            let here = i
                .pointer
                .latest_pos()
                .is_some_and(|p| out.inner_rect.contains(p));
            here && i.smooth_scroll_delta() != Vec2::ZERO
        });
        if chosen.is_none() {
            self.before = out.state.clamped_offset();
            self.moved = false;
        } else {
            self.moved |= moved || self.dragging;
        }
        out.inner
    }
}

/// 그림 칸을 화면 자리로 바꿈.
#[derive(Clone, Copy)]
struct Map {
    origin: Pos2,
    cut: i32,
}

impl Map {
    fn at(self, x: i32, y: i32) -> Pos2 {
        self.origin + vec2(x as f32, (y - self.cut) as f32) * SCALE
    }

    fn rect(self, x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w as f32, h as f32) * SCALE)
    }
}

fn rooms(ui: &Ui, map: Map) {
    for (name, x, y) in [
        ("일하는 곳", 10, 33),
        ("회의실", 371, 33),
        ("내 자리", 10, 217),
        ("쉬는 곳", 263, 213),
        ("자료실", 372, 217),
    ] {
        tag(ui, map.at(x, y), name, CARD);
    }
}

/// 다음 직원이 앉을 책상. 누르면 채용.
fn empty_desk(ui: &mut Ui, map: Map, staff: usize) -> bool {
    let Some(&(x, y)) = art::DESKS.get(staff) else {
        return false;
    };
    let spot = map.rect(x, y - 6, 36, 22);
    let r = ui.interact(spot, ui.scope_id().with("empty desk"), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, "빈 책상"));
    if r.hovered() || r.has_focus() {
        ring(ui, spot);
        name_under(
            ui,
            spot.center_bottom() + vec2(0.0, 3.0),
            "여기 앉힐 직원 채용",
            CARD,
        );
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    r.clicked()
}

fn meeting_room(ui: &mut Ui, map: Map) -> bool {
    let spot = map.rect(370, 42, 105, 112);
    let r = ui.interact(spot, ui.scope_id().with("meeting room"), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, "회의실 들어가기"));
    if r.hovered() || r.has_focus() {
        ring(ui, spot);
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    r.clicked()
}

fn ring(ui: &Ui, spot: Rect) {
    let p = ui.painter();
    let line = Stroke::new(4.0, CARD);
    p.rect_stroke(spot.expand(3.0), 0.0, line, StrokeKind::Outside);
    let edge = Stroke::new(3.0, INK);
    p.rect_stroke(spot.expand(7.0), 0.0, edge, StrokeKind::Outside);
}

fn people(
    ui: &mut Ui,
    map: Map,
    desks: &[Desk],
    meeting: Option<&Meeting>,
    chosen: Option<usize>,
    find: bool,
) -> Option<usize> {
    let mut clicked = None;
    let here = places(desks, meeting);
    let shown = desks.iter().enumerate().take(art::DESKS.len());
    for (n, d) in shown.clone() {
        let place = here.iter().find(|p| p.desk == n).map(|p| p.place);
        let (x, y) = art::DESKS[n];
        let spot = match place {
            Some(Place::Rest(r)) => {
                let (x, y, sit) = art::RESTS[r];
                map.rect(x - 2, y - 5, 20, if sit { 27 } else { 32 })
            }
            Some(Place::Meet(n)) => map.rect(art::CHAIRS[n].0 - 2, art::CHAIRS[n].1 - 5, 20, 24),
            Some(Place::Report) => map.rect(art::REPORT.0 - 2, art::REPORT.1 - 5, 26, 32),
            _ => map.rect(x, y - 19, 36, 35),
        };
        let id = ui.scope_id().with(("seat", d.employee.id.as_str()));
        let r = ui.interact(spot, id, Sense::click());
        let label = format!("{} 자리", d.employee.name);
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
        if r.clicked() {
            clicked = Some(n);
        }
        if chosen == Some(n) || r.hovered() || r.has_focus() {
            ring(ui, spot);
        }
        if chosen == Some(n) && find {
            ui.scroll_to_rect(spot.expand2(vec2(40.0, 60.0)), None);
        }
        if r.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let color = if place.is_some() { CARD } else { AWAY };
        let under = pos2(spot.center().x, spot.bottom() + 3.0);
        name_under(ui, under, &d.employee.name, color);
    }
    // 말풍선이 다른 직원에 가리지 않게 나중에 그림
    for (n, d) in shown {
        let person = here.iter().find(|p| p.desk == n);
        let tip = match person.map(|p| p.place) {
            Some(Place::Report) => map.at(art::REPORT.0 + 8, art::REPORT.1 - 4),
            Some(Place::Meet(n)) => map.at(art::CHAIRS[n].0 + 8, art::CHAIRS[n].1 - 4),
            _ => map.at(art::DESKS[n].0 + 18, art::DESKS[n].1 - 18),
        };
        let (text, red) = match waits(d) {
            Some(Wait::Approval) => ("결재 부탁드려요!", true),
            Some(Wait::Question) => ("여쭤볼 게 있어요", true),
            Some(Wait::Trouble) => ("문제가 생겼어요", true),
            Some(Wait::Done) if d.report().is_some() => ("보고드릴게요", false),
            Some(Wait::Done) => ("다 했어요", false),
            None if person.is_some_and(|p| p.talks) => ("말하는 중", false),
            None if meeting.is_some_and(|m| brings_report(m, d)) => ("회의 보고서예요", false),
            None => continue,
        };
        bubble(ui, tip, text, red);
    }
    clicked
}

fn tag(ui: &Ui, at: Pos2, text: &str, color: Tint) {
    let color = Color32::from(color);
    let font = FontId::proportional(theme::SMALL);
    let text = ui.painter().layout_no_wrap(text.into(), font, color);
    let rect = Rect::from_min_size(at.round(), text.size() + vec2(12.0, 4.0));
    ui.painter().rect_filled(rect, 0.0, INK);
    ui.painter().galley(rect.min + vec2(6.0, 2.0), text, color);
}

fn name_under(ui: &Ui, top: Pos2, name: &str, color: Tint) {
    let name: String = name.chars().take(12).collect();
    let font = FontId::proportional(theme::SMALL);
    let wide = ui
        .painter()
        .layout_no_wrap(name.clone(), font, color.into());
    let left = top.x - (wide.size().x + 12.0) / 2.0;
    tag(ui, pos2(left, top.y), &name, color);
}

/// `tip`을 가리키는 말풍선.
fn bubble(ui: &Ui, tip: Pos2, text: &str, red: bool) {
    let (fill, color) = if red { (RED, CARD) } else { (CARD, INK) };
    let color = Color32::from(color);
    let p = ui.painter();
    let font = FontId::proportional(theme::SMALL);
    let size = p.layout_no_wrap(text.into(), font.clone(), color).size() + vec2(24.0, 14.0);
    let bottom = tip.y - 12.0;
    let left = (tip.x - size.x / 2.0).max(ui.clip_rect().left().min(tip.x - 20.0) + 4.0);
    let rect = Rect::from_min_size(pos2(left, bottom - size.y).round(), size.round());
    let tail = Rect::from_min_size(pos2(tip.x - 8.0, rect.bottom()).round(), vec2(16.0, 10.0));
    p.rect_filled(tail, 0.0, INK);
    p.rect_filled(rect, 0.0, INK);
    p.rect_filled(rect.shrink(4.0), 0.0, fill);
    let mouth = Rect::from_min_max(tail.min + vec2(4.0, -4.0), tail.max - vec2(4.0, 4.0));
    p.rect_filled(mouth, 0.0, fill);
    p.text(
        rect.center().round(),
        Align2::CENTER_CENTER,
        text,
        font,
        color,
    );
}

/// 얼굴 사진. 테마마다 한 번 만든 그림을 다시 씀.
pub fn portrait(ui: &mut Ui, look: usize, scale: f32) {
    let theme = theme::worn();
    let key = eframe::egui::Id::unique(("face", look % LOOKS));
    let old = ui.data(|d| d.get_temp::<(Arc<Theme>, TextureHandle)>(key));
    let old = old.filter(|(t, _)| *t == theme);
    let (_, texture) = old.unwrap_or_else(|| {
        let face = art::face(&theme, look);
        let t = ui.ctx().load_texture("face", face, TextureOptions::NEAREST);
        ui.data_mut(|d| d.insert_temp(key, (theme.clone(), t.clone())));
        (theme.clone(), t)
    });
    let size = vec2(18.0, 17.0) * scale;
    let (rect, _) = ui.allocate_exact_size(size + vec2(6.0, 6.0), Sense::hover());
    let rect = Rect::from_min_size(rect.min.round(), rect.size());
    ui.painter().rect_filled(rect, 0.0, INK);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter()
        .image(texture.id(), rect.shrink(3.0), uv, Color32::WHITE);
}

/// 목록에 보일 까닭과 한 줄.
pub fn reason(d: &Desk, w: Wait) -> (&'static str, String) {
    match w {
        Wait::Approval => {
            let title = d.chat.items.iter().find_map(|i| match i {
                Item::Asked {
                    ask, answer: None, ..
                } => Some(crate::approval_card::title(ask)),
                _ => None,
            });
            (
                "결재 요청",
                title.unwrap_or_else(|| "허락을 기다려요".into()),
            )
        }
        Wait::Question => ("질문", "도구가 묻는 것이 있어요".into()),
        Wait::Done => {
            let kind = match d.report() {
                Some(_) => "업무 보고",
                None => "보고서 없음",
            };
            (kind, last_words(d).unwrap_or("일을 끝냈어요").into())
        }
        Wait::Trouble => ("문제 있음", "일이 멈췄어요. 채팅을 봐 주세요".into()),
    }
}

/// 한 줄로 자른 작은 글. 줄 전체를 누르는 곳에 쓰므로 글이 누름을 가로채지 않게 함.
pub fn one_line(ui: &mut Ui, text: &str, color: Tint) {
    let label = eframe::egui::Label::new(small(text).color(color));
    ui.add(label.truncate().selectable(false));
}
