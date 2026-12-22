use super::*;

#[test]
fn mode_switch_split_in_two() {
    let mut m = ModeSwitch::default();
    m.feed(b"abc\x1b[?90");
    assert!(!m.win32);
    m.feed(b"01h");
    assert!(m.win32);
    m.feed(b"\x1b[?9001l\x1b[?9001h\x1b[?9001l");
    assert!(!m.win32);
}
