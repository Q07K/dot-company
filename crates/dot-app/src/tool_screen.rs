//! 도구 화면. 직원의 진짜 터미널을 그리고 키를 보냄.

use crate::keys::{InputMode, key, paste, text};
use alacritty_terminal::{
    Term,
    event::{Event as TermEvent, EventListener},
    grid::{Dimensions, Scroll},
    index::Line,
    term::{Config, TermMode, cell::Flags},
    vte::ansi::{Color as TermColor, NamedColor, Processor},
};
use dot_core::herdr::{Attached, ScreenInput};
use eframe::egui::{
    Align2, Color32, Event, EventFilter, FontId, IMEPurpose, ImeEvent, Key, Modifiers, Pos2, Rect,
    Sense, Ui, output::IMEOutput, pos2, vec2,
};
use std::sync::mpsc::{Receiver, Sender, channel};
use tokio::sync::mpsc::{UnboundedReceiver, error::TryRecvError};

const FONT: f32 = 14.0;
const BACK: Color32 = Color32::from_rgb(0x16, 0x21, 0x1f);
const FORE: Color32 = Color32::from_rgb(0xe9, 0xdf, 0xc8);
const CURSOR: Color32 = Color32::from_rgb(0xe0, 0xa6, 0x3a);
const PALETTE: [u32; 16] = [
    0x2a2433, 0xe0705e, 0x6cc08c, 0xe0a63a, 0x6f93c4, 0xc98aa6, 0x4fb395, 0xcbbb97, 0x7b6f63,
    0xff8a78, 0x8fdcaa, 0xffd27a, 0x9bbcf0, 0xe8b0c8, 0x7fdcc0, 0xfffaf0,
];

#[derive(Clone, Copy, PartialEq)]
struct Size {
    cols: u16,
    rows: u16,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.rows.into()
    }
    fn screen_lines(&self) -> usize {
        self.rows.into()
    }
    fn columns(&self) -> usize {
        self.cols.into()
    }
}

/// 터미널이 스스로 하는 대답을 모음.
struct Replies(Sender<String>);

impl EventListener for Replies {
    fn send_event(&self, e: TermEvent) {
        if let TermEvent::PtyWrite(s) = e {
            let _ = self.0.send(s);
        }
    }
}

/// win32 입력 방식을 켜고 끄는 신호를 찾음. 둘로 나뉘어 와도 알아봄.
#[derive(Default)]
struct ModeSwitch {
    win32: bool,
    tail: Vec<u8>,
}

impl ModeSwitch {
    fn feed(&mut self, b: &[u8]) {
        const LEN: usize = 8;
        self.tail.extend(b);
        for w in self.tail.windows(LEN) {
            match w {
                b"\x1b[?9001h" => self.win32 = true,
                b"\x1b[?9001l" => self.win32 = false,
                _ => {}
            }
        }
        let keep = self.tail.len().saturating_sub(LEN - 1);
        self.tail.drain(..keep);
    }
}

/// 줄 수를 늘리면 `Term`은 지나간 줄을 끌어오지만, Windows의 터미널은 아래에 빈 줄을 더함.
/// 그대로 두면 그 뒤에 오는 글이 어긋난 줄에 그려지므로 끌어온 만큼 되돌림.
fn fit(term: &mut Term<Replies>, to: Size) {
    let (past, cols) = (term.grid().history_size(), term.columns() as u16);
    term.resize(Size { cols, ..to });
    let grid = term.grid_mut();
    let pulled = past.saturating_sub(grid.history_size());
    if pulled > 0 {
        grid.scroll_up(&(Line(0)..Line(to.rows.into())), pulled);
        grid.cursor.point.line -= pulled;
        grid.saved_cursor.point.line -= pulled;
    }
    term.resize(to);
}

pub struct ToolScreen {
    term: Term<Replies>,
    parser: Processor,
    replies: Receiver<String>,
    output: UnboundedReceiver<Vec<u8>>,
    input: ScreenInput,
    size: Size,
    switch: ModeSwitch,
    /// 조합 중인 한글.
    preedit: String,
    focused: bool,
    fresh: bool,
    ended: bool,
}

impl ToolScreen {
    pub fn new(a: Attached, cols: u16, rows: u16) -> Self {
        let size = Size { cols, rows };
        let (tx, replies) = channel();
        Self {
            term: Term::new(Config::default(), &size, Replies(tx)),
            parser: Processor::new(),
            replies,
            output: a.output,
            input: a.input,
            size,
            switch: ModeSwitch::default(),
            preedit: String::new(),
            focused: false,
            fresh: true,
            ended: false,
        }
    }

    fn receive(&mut self) {
        loop {
            match self.output.try_recv() {
                Ok(b) => {
                    self.switch.feed(&b);
                    self.parser.advance(&mut self.term, &b);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.ended = true;
                    break;
                }
            }
        }
        while let Ok(s) = self.replies.try_recv() {
            self.input.automatic(s.into_bytes());
        }
    }

    fn mode(&self) -> InputMode {
        let m = self.term.mode();
        InputMode {
            win32: self.switch.win32,
            app_cursor: m.contains(TermMode::APP_CURSOR),
            bracketed_paste: m.contains(TermMode::BRACKETED_PASTE),
        }
    }

    /// 남은 자리를 모두 씀. `grab`이면 처음 그릴 때 키보드를 가져옴.
    pub fn ui(&mut self, ui: &mut Ui, grab: bool) {
        self.receive();
        let font = FontId::monospace(FONT);
        let cell = ui.ctx().fonts_mut(|f| {
            let height = f.row_height(&font).ceil();
            vec2(f.glyph_width(&font, 'M'), height)
        });
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click());
        let size = Size {
            cols: (rect.width() / cell.x).max(20.0) as u16,
            rows: (rect.height() / cell.y).max(4.0) as u16,
        };
        if size != self.size {
            self.size = size;
            fit(&mut self.term, size);
            self.input.resize(size.cols, size.rows);
        }
        let first = std::mem::take(&mut self.fresh);
        if resp.clicked() || (first && grab) {
            resp.request_focus();
        }
        // 방향 키와 탭, Esc를 터미널이 받음
        let filter = EventFilter {
            tab: true,
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: true,
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
        if self.focused != resp.has_focus() {
            self.focused = resp.has_focus();
            self.input.focus(self.focused);
        }
        if resp.hovered() {
            let lines = ui.input(|i| i.smooth_scroll_delta().y / cell.y);
            self.term
                .scroll_display(Scroll::Delta(lines.round() as i32));
        }
        if self.focused {
            self.typed(ui);
        }
        self.paint(ui, rect, cell, &font);
    }

    fn typed(&mut self, ui: &Ui) {
        let m = self.mode();
        let ctrl = |k| key(k, Modifiers::CTRL, m);
        for e in ui.input(|i| i.events.clone()) {
            let bytes = match e {
                Event::Text(t) => Some(text(&t, m)),
                Event::Ime(ImeEvent::Preedit { text, .. }) => {
                    self.preedit = text;
                    None
                }
                Event::Ime(ImeEvent::Commit(t)) => {
                    self.preedit.clear();
                    Some(text(&t, m))
                }
                Event::Copy => ctrl(Key::C),
                Event::Cut => ctrl(Key::X),
                Event::Paste(t) => Some(paste(&t, m)),
                Event::Key {
                    key: k,
                    pressed: true,
                    modifiers,
                    ..
                } => key(k, modifiers, m),
                _ => None,
            };
            if let Some(b) = bytes.filter(|b| !b.is_empty()) {
                self.term.scroll_display(Scroll::Bottom);
                self.input.keys(b);
            }
        }
    }

    fn paint(&self, ui: &Ui, rect: Rect, cell: eframe::egui::Vec2, font: &FontId) {
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, BACK);
        let content = self.term.renderable_content();
        let offset = content.display_offset as i32;
        let place = |line: i32, col: usize| -> Pos2 {
            rect.min + vec2(col as f32 * cell.x, (line + offset) as f32 * cell.y)
        };

        // 한 줄에서 색이 같은 글자를 모아 그림
        let mut run = String::new();
        let mut start = (pos2(0.0, 0.0), FORE);
        let mut next = None;
        let flush = |run: &mut String, (at, color): (Pos2, Color32)| {
            if !run.trim().is_empty() {
                p.text(at, Align2::LEFT_TOP, run.as_str(), font.clone(), color);
            }
            run.clear();
        };
        for c in content.display_iter {
            if c.flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let (line, col) = (c.point.line.0, c.point.column.0);
            let at = place(line, col);
            let wide = c.flags.contains(Flags::WIDE_CHAR);
            let (mut fg, mut bg) = (color(c.fg), color(c.bg));
            if c.flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }
            if c.flags.contains(Flags::DIM) {
                fg = fg.gamma_multiply(0.6);
            }
            let width = cell.x * if wide { 2.0 } else { 1.0 };
            if bg != BACK {
                let r = Rect::from_min_size(at, vec2(width + 0.5, cell.y));
                p.rect_filled(r, 0.0, bg);
            }
            if wide || next != Some((line, col)) || start.1 != fg {
                flush(&mut run, start);
                start = (at, fg);
            }
            if wide {
                let mid = at + vec2(cell.x, 0.0);
                p.text(mid, Align2::CENTER_TOP, c.c, font.clone(), fg);
                next = None;
            } else {
                run.push(c.c);
                next = Some((line, col + 1));
            }
        }
        flush(&mut run, start);

        let cursor = content.cursor.point;
        let at = place(cursor.line.0, cursor.column.0);
        let bar = Rect::from_min_size(at, vec2(2.0, cell.y));
        if self.preedit.is_empty() {
            p.rect_filled(bar, 0.0, CURSOR);
        } else {
            let g = p.layout_no_wrap(self.preedit.clone(), font.clone(), BACK);
            p.rect_filled(
                Rect::from_min_size(at, vec2(g.size().x, cell.y)),
                0.0,
                CURSOR,
            );
            p.galley(at, g, BACK);
        }
        if self.ended {
            p.text(
                rect.right_bottom() - vec2(8.0, 6.0),
                Align2::RIGHT_BOTTOM,
                "화면이 끝났어요",
                FontId::proportional(12.0),
                CURSOR,
            );
        }
        if self.focused {
            ui.ctx().output_mut(|o| {
                o.ime = Some(IMEOutput {
                    purpose: IMEPurpose::Terminal,
                    rect,
                    cursor_rect: bar,
                    should_interrupt_composition: false,
                });
            });
        }
    }
}

fn rgb(v: u32) -> Color32 {
    let [_, r, g, b] = v.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

fn color(c: TermColor) -> Color32 {
    match c {
        TermColor::Spec(c) => Color32::from_rgb(c.r, c.g, c.b),
        TermColor::Named(n) if (n as usize) < 16 => rgb(PALETTE[n as usize]),
        TermColor::Named(NamedColor::Background) => BACK,
        TermColor::Named(_) => FORE,
        TermColor::Indexed(i @ 0..16) => rgb(PALETTE[usize::from(i)]),
        TermColor::Indexed(i @ 16..232) => {
            let level = |n: u8| if n == 0 { 0 } else { 55 + n * 40 };
            let n = i - 16;
            Color32::from_rgb(level(n / 36), level(n / 6 % 6), level(n % 6))
        }
        TermColor::Indexed(i) => Color32::from_gray(8 + (i - 232) * 10),
    }
}

#[cfg(test)]
mod tests;
