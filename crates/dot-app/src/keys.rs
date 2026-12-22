//! 키와 글자를 터미널 입력으로 바꿈.
//!
//! win32 형식은 `CSI Vk;Sc;Uc;Kd;Cs;Rc _`. 한글처럼 키가 없는 글자는 `Vk`와 `Sc`가 0임.

use eframe::egui::{Key, Modifiers};

const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InputMode {
    pub win32: bool,
    pub app_cursor: bool,
    pub bracketed_paste: bool,
}

pub fn text(s: &str, m: InputMode) -> Vec<u8> {
    if !m.win32 {
        return s.as_bytes().to_vec();
    }
    s.encode_utf16()
        .flat_map(|unit| press(0, 0, unit.into(), 0))
        .collect()
}

/// 글자로 따로 오는 키는 None.
pub fn key(k: Key, mods: Modifiers, m: InputMode) -> Option<Vec<u8>> {
    let arrow = |end: char| {
        let start = if m.app_cursor { "\x1bO" } else { "\x1b[" };
        format!("{start}{end}")
    };
    // 가상 키, 스캔 코드, 글자, 확장 키인지, 보통 신호
    let (vk, scan, unit, extended, plain) = match k {
        Key::Enter => (13, 28, 13, false, "\r".to_string()),
        Key::Escape => (27, 1, 27, false, "\x1b".into()),
        Key::Backspace => (8, 14, 8, false, "\x7f".into()),
        Key::Tab if mods.shift => (9, 15, 9, false, "\x1b[Z".into()),
        Key::Tab => (9, 15, 9, false, "\t".into()),
        Key::Delete => (46, 83, 0, true, "\x1b[3~".into()),
        Key::ArrowUp => (38, 72, 0, true, arrow('A')),
        Key::ArrowDown => (40, 80, 0, true, arrow('B')),
        Key::ArrowRight => (39, 77, 0, true, arrow('C')),
        Key::ArrowLeft => (37, 75, 0, true, arrow('D')),
        Key::Home => (36, 71, 0, true, arrow('H')),
        Key::End => (35, 79, 0, true, arrow('F')),
        Key::PageUp => (33, 73, 0, true, "\x1b[5~".into()),
        Key::PageDown => (34, 81, 0, true, "\x1b[6~".into()),
        _ if mods.ctrl => {
            let &[letter @ b'A'..=b'Z'] = k.name().as_bytes() else {
                return None;
            };
            let code = letter - 64;
            let plain = char::from(code).to_string();
            (letter.into(), 0, code.into(), false, plain)
        }
        _ => return None,
    };
    if !m.win32 {
        return Some(plain.into_bytes());
    }
    let held = u32::from(mods.shift) * 0x10
        + u32::from(mods.ctrl) * 0x08
        + u32::from(mods.alt) * 0x02
        + u32::from(extended) * 0x100;
    Some(press(vk, scan, unit, held))
}

/// 누름과 뗌.
fn press(vk: u32, scan: u32, unit: u32, held: u32) -> Vec<u8> {
    let one = |down: u8| format!("\x1b[{vk};{scan};{unit};{down};{held};1_");
    (one(1) + &one(0)).into_bytes()
}

pub fn paste(s: &str, m: InputMode) -> Vec<u8> {
    let mut s = s.replace("\r\n", "\r").replace('\n', "\r");
    // 붙인 글이 스스로 붙이기를 끝내고 명령을 치지 못하게 함
    while s.contains(PASTE_END) {
        s = s.replace(PASTE_END, "");
    }
    s.retain(|c| c != '\x1b');
    if m.bracketed_paste {
        s = format!("{PASTE_START}{s}{PASTE_END}");
    }
    s.into_bytes()
}

#[cfg(test)]
mod tests;
