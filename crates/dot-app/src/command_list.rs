//! 채팅에서 `/`를 치면 입력 칸 위에 겹쳐 뜨는 명령 목록.

use crate::theme::{self, CARD, INK, MUTED, SAND, STONE, small};
use dot_core::commands::{Command, matching, named};
use eframe::egui::{
    Align, Area, Event, EventFilter, Id, Key, Label, Layout, Modifiers, Order, Rect, RichText,
    Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, WidgetInfo, pos2,
    text::{CCursor, CCursorRange},
    vec2,
};

const HEAD: f32 = 36.0;
const ROW: f32 = 34.0;
/// 한 번에 보이는 줄 수. 찾은 수가 달라도 칸의 크기는 그대로임.
const ROWS: f32 = 8.0;

/// 직원 한 명의 입력 칸에 딸린 목록.
#[derive(Default)]
pub struct CommandList {
    /// 이 글에서 닫았음. 글이 바뀌면 다시 엶.
    shut: Option<String>,
    /// 위아래로 고른 것의 이름. 없으면 맨 위.
    picked: Option<String>,
    /// 고를 때의 글. 더 치면 맨 위부터 다시 고름.
    typed: String,
    /// 목록을 연 뒤 도구에 물어봤는지.
    pub asked: bool,
    /// 글자가 들어간 다음에 누른 것으로 볼 엔터.
    held: bool,
    top: f32,
    /// 줄이 보이는 높이. 창이 작으면 줄어듦.
    tall: f32,
}

/// 첫 낱말을 치는 중인지. 뒤에 붙일 말을 적기 시작하면 명령은 정해진 것임.
fn is_naming(draft: &str) -> bool {
    draft.starts_with('/') && !draft.contains(char::is_whitespace)
}

impl CommandList {
    pub fn is_open(&self, all: &[Command], draft: &str) -> bool {
        !all.is_empty() && is_naming(draft) && self.shut.as_deref() != Some(draft)
    }

    fn at(&self, found: &[&Command]) -> usize {
        let same = |c: &&Command| Some(&c.name) == self.picked.as_ref();
        found.iter().position(same).unwrap_or(0)
    }

    /// 입력 칸보다 먼저 부름. 고르는 데 쓴 키는 입력 칸에 가지 않음.
    pub fn keys(&mut self, ui: &Ui, id: Id, composing: bool, all: &[Command], draft: &mut String) {
        if std::mem::take(&mut self.held) {
            ui.input_mut(|i| i.events.insert(0, enter()));
        }
        if self.typed != *draft {
            self.typed = draft.clone();
            self.picked = None;
            self.top = 0.0;
        }
        if !self.is_open(all, draft) {
            self.asked = false;
            return;
        }
        if composing || !ui.memory(|m| m.has_focus(id)) {
            return;
        }
        let found = matching(all, draft);
        let mut fresh = false;
        let mut done = false;
        let mut chosen = None;
        ui.input_mut(|i| {
            i.events.retain(|e| match e {
                _ if done => true,
                // 아직 입력 칸에 들어가지 않은 글자. 다음 번에 목록이 달라짐
                Event::Text(_) | Event::Paste(_) | Event::Ime(_) => {
                    fresh = true;
                    true
                }
                Event::Key {
                    key,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                    ..
                } => {
                    let at = self.at(&found);
                    match key {
                        Key::ArrowUp => self.pick(&found, at.saturating_sub(1)),
                        Key::ArrowDown => self.pick(&found, at + 1),
                        Key::Escape => {
                            self.shut = Some(draft.clone());
                            done = true;
                        }
                        Key::Enter if fresh => {
                            self.held = true;
                            done = true;
                        }
                        Key::Enter | Key::Tab => match found.get(at) {
                            // 다 친 명령의 엔터는 보내기
                            Some(c) if *key == Key::Enter && c.is(draft) => return true,
                            Some(c) => {
                                chosen = Some(*c);
                                done = true;
                            }
                            None => return *key == Key::Enter,
                        },
                        _ => return true,
                    }
                    false
                }
                _ => true,
            });
        });
        // 입력을 붙든 채로는 화면의 다른 것을 고칠 수 없음
        if let Some(c) = chosen {
            fill(ui, id, draft, c);
        }
        if self.held {
            ui.ctx().request_repaint();
        }
    }

    fn pick(&mut self, found: &[&Command], at: usize) {
        let at = at.min(found.len().saturating_sub(1));
        self.picked = found.get(at).map(|c| c.name.clone());
        let y = at as f32 * ROW;
        let low = (y + ROW - self.tall).max(0.0);
        self.top = self.top.clamp(low.min(y), y);
    }

    /// "/ 명령" 버튼. 목록을 여닫음.
    pub fn button(&mut self, ui: &mut Ui, id: Id, all: &[Command], draft: &mut String) {
        let open = self.is_open(all, draft);
        let free = draft.is_empty() || is_naming(draft);
        ui.add_enabled_ui(free, |ui| {
            let fill = if open { SAND } else { CARD };
            if !theme::button(ui, "/ 명령", fill).clicked() {
                return;
            }
            if open {
                self.shut = Some(draft.clone());
                return;
            }
            self.shut = None;
            if draft.is_empty() {
                draft.push('/');
            }
            focus_end(ui, id, draft);
        });
    }

    /// 입력 칸 아래의 한 줄.
    pub fn tip(&self, all: &[Command], draft: &str) -> String {
        if self.is_open(all, draft) {
            let found = matching(all, draft);
            let whole = found.get(self.at(&found)).is_none_or(|c| c.is(draft));
            let enter = if whole { "보내기" } else { "넣기" };
            return format!("↑↓ 고르기 · Enter {enter} · Esc 닫기");
        }
        let Some(c) = named(all, draft) else {
            return "Enter 보내기 · Shift+Enter 줄바꿈".into();
        };
        let mut parts = vec![c.about.as_str(), c.hint.as_str()];
        if c.screen {
            parts.push("도구 화면이 열려요");
        }
        parts.retain(|p| !p.is_empty());
        parts.join(" · ")
    }

    /// `room`의 아래에 붙여 그림. 그 밑은 입력 칸이 있는 곳.
    pub fn show(
        &mut self,
        ui: &Ui,
        id: Id,
        room: Rect,
        title: &str,
        all: &[Command],
        draft: &mut String,
    ) {
        if !self.is_open(all, draft) {
            return;
        }
        // 화살표와 Tab, Esc로 입력 칸을 떠나지 않게 함
        let stay = EventFilter {
            tab: true,
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: true,
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(id, stay));
        let found = matching(all, draft);
        // 자리가 아무리 좁아도 한 줄은 보임
        let rows = (room.height() - 16.0 - HEAD - 6.0).clamp(ROW, ROW * ROWS);
        let tall = HEAD + rows + 6.0;
        let low = room.bottom() - 8.0;
        let rect = Rect::from_min_max(
            pos2(room.left() + 16.0, low - tall),
            pos2(room.right() - 16.0, low),
        )
        .round();
        let count = match &*self.typed {
            "/" => format!("{}개 · 계속 치면 찾아요", found.len()),
            _ => format!("{}개 찾음", found.len()),
        };
        let mut chosen = None;
        Area::new(ui.scope_id().with("commands"))
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .constrain(false)
            .show(ui.ctx(), |ui| {
                // 빈 곳을 눌러도 뒤의 대화가 눌리지 않게 함
                ui.allocate_rect(rect, Sense::click_and_drag());
                ui.painter().rect_filled(rect, 0.0, CARD);
                let head = Rect::from_min_size(rect.min, vec2(rect.width(), HEAD));
                line(ui, head, |ui| {
                    ui.label(small(count).color(MUTED));
                    let left = Layout::left_to_right(Align::Center);
                    ui.with_layout(left, |ui| ui.label(theme::bold(title)));
                });
                let y = head.bottom();
                ui.painter()
                    .hline(rect.x_range(), y, Stroke::new(2.0, theme::EDGE));
                let list =
                    Rect::from_min_max(pos2(rect.left() + 3.0, y + 1.0), rect.max - vec2(3.0, 3.0));
                self.tall = list.height();
                let mut ui = ui.new_child(UiBuilder::new().max_rect(list));
                chosen = self.rows(&mut ui, &found);
                ui.painter()
                    .rect_stroke(rect, 0.0, theme::line(), StrokeKind::Inside);
            });
        if let Some(c) = chosen {
            fill(ui, id, draft, c);
            return;
        }
        let mut foot = ui.max_rect();
        foot.min.y = room.bottom();
        let out = |p| !rect.contains(p) && !foot.contains(p);
        let left = ui.input(|i| i.pointer.any_click() && i.pointer.interact_pos().is_some_and(out));
        if left {
            self.shut = Some(draft.clone());
        }
    }

    fn rows<'a>(&mut self, ui: &mut Ui, found: &[&'a Command]) -> Option<&'a Command> {
        ui.spacing_mut().item_spacing.y = 0.0;
        if found.is_empty() {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.label(small("맞는 명령이 없어요").color(MUTED));
            });
            return None;
        }
        let at = self.at(found);
        let mut chosen = None;
        let out = ScrollArea::vertical()
            .id_salt("commands")
            .auto_shrink(false)
            .vertical_scroll_offset(self.top)
            .show_rows(ui, ROW, found.len(), |ui, shown| {
                theme::keep_bar_room(ui);
                for n in shown {
                    if row(ui, found[n], n == at) {
                        chosen = Some(found[n]);
                    }
                }
            });
        self.top = out.state.clamped_offset().y;
        chosen
    }
}

fn enter() -> Event {
    Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// 오른쪽부터 채우는 한 줄. 자리는 이미 잡혀 있음.
fn line(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui)) {
    let inside = rect.shrink2(vec2(12.0, 0.0));
    let layout = Layout::right_to_left(Align::Center);
    add(&mut ui.new_child(UiBuilder::new().max_rect(inside).layout(layout)));
}

fn row(ui: &mut Ui, c: &Command, on: bool) -> bool {
    /// 설명이 시작하는 곳. 이름이 더 길면 밀려남.
    const NAME: f32 = 132.0;
    let size = vec2(ui.available_width(), ROW);
    let (rect, r) = ui.allocate_exact_size(size, Sense::CLICK);
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &c.name));
    if on {
        ui.painter().rect_filled(rect, 0.0, SAND);
    }
    if r.hovered() {
        let ring = Stroke::new(2.0, INK);
        ui.painter()
            .rect_stroke(rect, 0.0, ring, StrokeKind::Inside);
        ui.set_cursor_icon(eframe::egui::CursorIcon::PointingHand);
    }
    line(ui, rect, |ui| {
        if c.mine {
            theme::badge(ui, "내 명령", CARD);
        } else if c.screen {
            theme::badge(ui, "화면 열림", STONE);
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let from = ui.cursor().left();
            let one = |t: RichText| Label::new(t).truncate().selectable(false);
            ui.add(one(RichText::new(&c.name)));
            let used = ui.cursor().left() - from;
            ui.add_space((NAME - used).max(0.0));
            ui.add(one(small(&c.about).color(MUTED)));
        });
    });
    r.clicked()
}

fn fill(ui: &Ui, id: Id, draft: &mut String, c: &Command) {
    *draft = format!("{} ", c.name);
    focus_end(ui, id, draft);
}

/// 입력 칸으로 돌아가 글 끝에 커서를 둠.
fn focus_end(ui: &Ui, id: Id, draft: &str) {
    let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    let end = CCursor::new(draft.chars().count());
    state.cursor.set_char_range(Some(CCursorRange::one(end)));
    state.store(ui.ctx(), id);
    ui.memory_mut(|m| m.request_focus(id));
}
