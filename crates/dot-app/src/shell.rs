//! 앱 화면 전체: 층, 회사, 직원, 채팅. 다음 계획에서 왼쪽이 건물과 사무실로 바뀜.

use crate::{
    chat_view::{self, ChatAction, Talk, chat},
    theme::{self, CARD, GREEN, INK, MUTED, NIGHT, PAPER, RED, SHADE, YELLOW, small},
    tool_screen::ToolScreen,
};
use dot_core::{
    building::{BuildingOrder, BuildingView, FloorId, FloorView},
    company::{CoreState, Desk, Order, ScreenWish, View},
    employee::EmployeeId,
};
use eframe::egui::{
    Align, Button, Frame, Id, Label, Layout, Margin, Modal, Panel, ScrollArea, Stroke, TextEdit,
    Ui, vec2,
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{Receiver, channel},
};

/// 층과 직원. 같은 아이디라도 층이 다르면 다른 사람임.
pub type Who = (FloorId, EmployeeId);

#[derive(Default)]
struct MoveIn {
    name: String,
    folder: String,
    picking: Option<Receiver<Option<PathBuf>>>,
}

#[derive(Default)]
pub(crate) struct HireForm {
    name: String,
    id: String,
    role: String,
}

struct EditCompany {
    floor: FloorId,
    name: String,
    notes: String,
}

#[derive(Default)]
pub struct Shell {
    talks: HashMap<Who, Talk>,
    chosen: HashMap<FloorId, EmployeeId>,
    move_in: Option<MoveIn>,
    pub(crate) hire: Option<HireForm>,
    edit: Option<EditCompany>,
    /// 붙어 있는 도구 화면. 앱이 채움.
    pub tool: Option<(Who, ToolScreen)>,
    /// 거절된 명령의 까닭.
    pub refused: Option<String>,
}

impl Shell {
    /// 도구 화면이 필요한 직원. 지금 보고 있는 직원만.
    pub fn wants_screen(&self, v: &BuildingView) -> Option<Who> {
        let (floor, view) = v.here.as_ref()?;
        let desk = self.desk(floor, view)?;
        let open = desk.screen != ScreenWish::Closed;
        open.then(|| (floor.clone(), desk.employee.id.clone()))
    }

    fn desk<'v>(&self, floor: &FloorId, view: &'v View) -> Option<&'v Desk> {
        let chosen = self.chosen.get(floor);
        let found = view.desks.iter().find(|d| Some(&d.employee.id) == chosen);
        found.or(view.desks.first())
    }

    pub fn ui(&mut self, ui: &mut Ui, v: &BuildingView) -> Vec<BuildingOrder> {
        theme::background(ui);
        let mut out = vec![];
        let side = Frame::new().fill(NIGHT).inner_margin(Margin::same(12));
        Panel::left("floors")
            .exact_size(230.0)
            .resizable(false)
            .frame(side)
            .show(ui, |ui| {
                ScrollArea::vertical().show(ui, |ui| self.side(ui, v, &mut out));
            });
        if let Some(why) = self.refused.clone() {
            let bar = Frame::new()
                .fill(RED)
                .inner_margin(Margin::symmetric(16, 8));
            Panel::top("refused").frame(bar).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(small(why).color(CARD));
                    if theme::button(ui, "알겠어요", CARD).clicked() {
                        self.refused = None;
                    }
                });
            });
        }
        match &v.here {
            Some((floor, view)) => self.here(ui, floor, view, &mut out),
            None => nobody(ui, v, &mut out),
        }
        self.dialogs(ui, v, &mut out);
        out
    }

    // ------------------------------------------------ 왼쪽

    fn side(&mut self, ui: &mut Ui, v: &BuildingView, out: &mut Vec<BuildingOrder>) {
        ui.set_width(ui.available_width());
        ui.label(eframe::egui::RichText::new("DOT.COMPANY").color(PAPER));
        ui.add_space(4.0);
        // 높은 층이 위에 옴
        let mut floors: Vec<_> = v.floors.iter().collect();
        floors.sort_by_key(|f| std::cmp::Reverse(f.floor.number));
        for f in floors {
            floor_button(ui, f, v.at.as_ref() == Some(&f.floor.id), out);
        }
        if theme::button(ui, "회사 들이기", CARD).clicked() {
            self.move_in = Some(MoveIn::default());
        }
        let Some((floor, view)) = &v.here else { return };
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(small(&view.name).color(PAPER));
            if ui.link(small("회사 정보").color(YELLOW)).clicked() {
                self.edit = Some(EditCompany {
                    floor: floor.clone(),
                    name: view.name.clone(),
                    notes: view.notes.clone(),
                });
            }
        });
        let here = self.desk(floor, view).map(|d| d.employee.id.clone());
        for d in &view.desks {
            let (word, _) = chat_view::presence(&d.presence);
            let chosen = here.as_ref() == Some(&d.employee.id);
            let text = format!("{}  ·  {word}", d.employee.name);
            if row(ui, &text, chosen).clicked() {
                self.chosen.insert(floor.clone(), d.employee.id.clone());
            }
        }
        if theme::button(ui, "채용", CARD).clicked() {
            self.hire = Some(HireForm::default());
        }
    }

    // ------------------------------------------------ 오른쪽

    fn here(&mut self, ui: &mut Ui, floor: &FloorId, view: &View, out: &mut Vec<BuildingOrder>) {
        let trouble = match view.core {
            CoreState::Ready => None,
            CoreState::Connecting => Some("직원들이 있는 곳과 잇는 중이에요".to_string()),
            CoreState::Missing => {
                Some("herdr-core와 끊겼어요. 다시 이어질 때까지 말을 보낼 수 없어요".into())
            }
        };
        let unsaved = view.save_error.as_ref();
        let unsaved = unsaved.map(|e| format!("저장하지 못했어요: {e}"));
        for text in [trouble, unsaved].into_iter().flatten() {
            let bar = Frame::new()
                .fill(YELLOW)
                .inner_margin(Margin::symmetric(16, 8));
            Panel::top(Id::unique(&text)).frame(bar).show(ui, |ui| {
                ui.add(Label::new(small(&text)).wrap());
            });
        }
        let Some(desk) = self.desk(floor, view) else {
            ui.centered_and_justified(|ui| ui.label("아직 직원이 없어요. 왼쪽에서 채용해 주세요"));
            return;
        };
        let id = desk.employee.id.clone();
        let who = (floor.clone(), id.clone());
        let screen = self
            .tool
            .as_mut()
            .filter(|(w, _)| *w == who)
            .map(|(_, s)| s);
        let talk = self.talks.entry(who).or_default();
        let action = ui
            .push_id((floor.as_str(), id.as_str()), |ui| {
                chat(ui, desk, talk, screen)
            })
            .inner;
        let order = match action {
            ChatAction::None => return,
            ChatAction::Say(text) => Order::Say { to: id, text },
            ChatAction::Answer(ask, answer) => Order::Answer {
                to: id,
                ask,
                answer,
            },
            ChatAction::OpenScreen => Order::OpenScreen(id),
            ChatAction::CloseScreen => Order::CloseScreen(id),
            ChatAction::ClockIn => Order::ClockIn(id),
            ChatAction::ClockOut => Order::ClockOut(id),
            ChatAction::StartFresh => Order::StartFresh(id),
        };
        out.push(BuildingOrder::On(floor.clone(), order));
    }

    // ------------------------------------------------ 창

    fn dialogs(&mut self, ui: &mut Ui, v: &BuildingView, out: &mut Vec<BuildingOrder>) {
        if let Some(mut m) = self.move_in.take() {
            let mut keep = true;
            dialog(ui, "move in", "회사 들이기", &mut keep, |ui, keep| {
                field(ui, "회사 이름", &mut m.name);
                field(ui, "일할 폴더", &mut m.folder);
                if theme::button(ui, "폴더 고르기", SHADE).clicked() && m.picking.is_none() {
                    m.picking = Some(pick_folder(ui.ctx().clone()));
                }
                if let Some(rx) = &m.picking
                    && let Ok(found) = rx.try_recv()
                {
                    m.picking = None;
                    if let Some(p) = found {
                        m.folder = p.display().to_string();
                    }
                }
                let ready = !m.name.trim().is_empty() && !m.folder.trim().is_empty();
                if go(ui, "들이기", ready) {
                    out.push(BuildingOrder::MoveIn {
                        name: m.name.trim().into(),
                        folder: m.folder.trim().into(),
                    });
                    *keep = false;
                }
            });
            self.move_in = keep.then_some(m);
        }
        let Some((floor, view)) = &v.here else {
            (self.hire, self.edit) = (None, None);
            return;
        };
        if let Some(mut h) = self.hire.take() {
            let mut keep = true;
            dialog(ui, "hire", "채용", &mut keep, |ui, keep| {
                field(ui, "이름", &mut h.name);
                field(ui, "아이디 (영어 소문자, 숫자, -)", &mut h.id);
                field(ui, "맡을 일", &mut h.role);
                let id = EmployeeId::new(h.id.trim());
                let taken = view
                    .desks
                    .iter()
                    .any(|d| Some(&d.employee.id) == id.as_ref());
                if taken {
                    ui.label(small("이미 있는 아이디예요").color(RED));
                } else if id.is_none() && !h.id.is_empty() {
                    let text = "아이디는 영어 소문자, 숫자, -로 24자까지예요";
                    ui.label(small(text).color(RED));
                }
                let filled = !h.name.trim().is_empty() && !h.role.trim().is_empty();
                let ready = filled && !taken && id.is_some();
                if go(ui, "채용하기", ready)
                    && let Some(id) = id
                {
                    let hire = Order::Hire {
                        id: id.clone(),
                        name: h.name.trim().into(),
                        role: h.role.trim().into(),
                    };
                    for o in [hire, Order::ClockIn(id.clone())] {
                        out.push(BuildingOrder::On(floor.clone(), o));
                    }
                    self.chosen.insert(floor.clone(), id);
                    *keep = false;
                }
            });
            self.hire = keep.then_some(h);
        }
        // 다른 층으로 갔으면 고치던 것을 그 층에 저장하지 않음
        if let Some(mut e) = self.edit.take().filter(|e| e.floor == *floor) {
            let mut keep = true;
            dialog(ui, "company", "회사 정보", &mut keep, |ui, keep| {
                ui.add(Label::new(small(view.folder.display().to_string()).color(MUTED)).wrap());
                field(ui, "회사 이름", &mut e.name);
                ui.label(small("모두에게 알릴 것 (다음 출근부터)"));
                ui.add(
                    TextEdit::multiline(&mut e.notes)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );
                if go(ui, "저장", !e.name.trim().is_empty()) {
                    let o = Order::EditCompany {
                        name: e.name.trim().into(),
                        notes: e.notes.clone(),
                    };
                    out.push(BuildingOrder::On(floor.clone(), o));
                    *keep = false;
                }
                ui.separator();
                let text = "문을 닫으면 직원이 모두 퇴근해요. 대화와 파일은 남아요";
                ui.label(small(text).color(MUTED));
                if theme::button(ui, "이 층 문 닫기", CARD).clicked() {
                    out.push(BuildingOrder::CloseDoor(floor.clone()));
                    *keep = false;
                }
            });
            self.edit = keep.then_some(e);
        }
    }
}

/// 열지 못한 층이거나 아직 회사가 없음.
/// 화면 전체에 한마디만 보임.
pub fn notice(ui: &mut Ui, text: &str) {
    theme::background(ui);
    ui.centered_and_justified(|ui| ui.label(text));
}

fn nobody(ui: &mut Ui, v: &BuildingView, out: &mut Vec<BuildingOrder>) {
    let at = v.floors.iter().find(|f| Some(&f.floor.id) == v.at.as_ref());
    ui.add_space(ui.available_height() * 0.35);
    ui.vertical_centered(|ui| {
        let Some(f) = at else {
            ui.label("왼쪽에서 회사를 들여 주세요");
            return;
        };
        if f.opening {
            ui.label("문을 여는 중이에요");
            return;
        }
        ui.label("이 층을 열지 못했어요");
        if let Some(why) = &f.broken {
            ui.add(Label::new(small(why).color(RED)).wrap());
        }
        if theme::button(ui, "다시 열기", GREEN).clicked() {
            out.push(BuildingOrder::GoTo(f.floor.id.clone()));
        }
    });
}

fn floor_button(ui: &mut Ui, f: &FloorView, here: bool, out: &mut Vec<BuildingOrder>) {
    let mut text = format!("{}층  {}", f.floor.number, f.name);
    if f.floor.closed {
        text += "  ·  문 닫음";
    } else if f.broken.is_some() {
        text += "  ·  열지 못함";
    } else if f.opening {
        text += "  ·  여는 중";
    } else if f.waiting > 0 {
        text += &format!("  ·  {}", f.waiting);
    }
    if row(ui, &text, here).clicked() {
        let id = f.floor.id.clone();
        out.push(if f.floor.closed {
            BuildingOrder::Reopen(id)
        } else {
            BuildingOrder::GoTo(id)
        });
    }
}

fn row(ui: &mut Ui, text: &str, chosen: bool) -> eframe::egui::Response {
    let (fill, color) = if chosen { (PAPER, INK) } else { (NIGHT, PAPER) };
    let line = Stroke::new(2.0, if chosen { INK } else { MUTED });
    let b = Button::new(small(text).color(color))
        .fill(fill)
        .stroke(line)
        .truncate()
        .min_size(vec2(ui.available_width(), 0.0));
    ui.add(b)
}

fn dialog(
    ui: &mut Ui,
    id: &str,
    title: &str,
    keep: &mut bool,
    body: impl FnOnce(&mut Ui, &mut bool),
) {
    let shown = Modal::new(Id::unique(id))
        .frame(theme::boxed(PAPER).inner_margin(Margin::same(18)))
        .show(ui.ctx(), |ui| {
            ui.set_width(380.0);
            ui.horizontal(|ui| {
                ui.label(title);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::button(ui, "그만두기", CARD).clicked() {
                        *keep = false;
                    }
                });
            });
            body(ui, keep);
        });
    // 쓰던 것을 잃지 않게 바깥을 눌러서는 닫히지 않음
    if ui.input(|i| i.key_pressed(eframe::egui::Key::Escape)) && shown.is_top_modal {
        *keep = false;
    }
}

fn field(ui: &mut Ui, name: &str, value: &mut String) {
    let label = ui.label(small(name));
    ui.add(
        TextEdit::singleline(value)
            .margin(Margin::symmetric(8, 6))
            .desired_width(f32::INFINITY),
    )
    .labelled_by(label.id);
}

fn go(ui: &mut Ui, text: &str, ready: bool) -> bool {
    ui.add_enabled_ui(ready, |ui| theme::button(ui, text, GREEN).clicked())
        .inner
}

/// 화면이 멈추지 않게 따로 돌림.
fn pick_folder(ctx: eframe::egui::Context) -> Receiver<Option<PathBuf>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(rfd::FileDialog::new().pick_folder());
        ctx.request_repaint();
    });
    rx
}

#[cfg(test)]
mod tests;
