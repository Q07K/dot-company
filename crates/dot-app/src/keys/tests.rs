use super::*;

const PLAIN: InputMode = InputMode {
    win32: false,
    app_cursor: false,
    bracketed_paste: false,
};
const WIN32: InputMode = InputMode {
    win32: true,
    ..PLAIN
};

fn says(k: Key, mods: Modifiers, m: InputMode) -> String {
    String::from_utf8(key(k, mods, m).unwrap()).unwrap()
}

#[test]
fn hangul_win32() {
    assert_eq!(
        text("값", WIN32),
        b"\x1b[0;0;44050;1;0;1_\x1b[0;0;44050;0;0;1_"
    );
}

#[test]
fn enter_win32() {
    let want = "\x1b[13;28;13;1;0;1_\x1b[13;28;13;0;0;1_";
    assert_eq!(says(Key::Enter, Modifiers::NONE, WIN32), want);
}

#[test]
fn hangul_plain() {
    assert_eq!(text("값", PLAIN), "값".as_bytes());
}

#[test]
fn arrows_follow_mode() {
    let app = InputMode {
        app_cursor: true,
        ..PLAIN
    };
    assert_eq!(says(Key::ArrowUp, Modifiers::NONE, PLAIN), "\x1b[A");
    assert_eq!(says(Key::ArrowUp, Modifiers::NONE, app), "\x1bOA");
}

#[test]
fn ctrl_c_plain() {
    assert_eq!(key(Key::C, Modifiers::CTRL, PLAIN).unwrap(), [3]);
    // 보통 글자는 글자 이벤트로 따로 옴
    assert_eq!(key(Key::C, Modifiers::NONE, PLAIN), None);
}

#[test]
fn paste_strips_end_mark() {
    let m = InputMode {
        bracketed_paste: true,
        ..PLAIN
    };
    // 지운 자리가 이어져 다시 끝 표시가 되는 것도 막음
    let sneaky = "하나\r\n둘\x1b[201~\x1b[20\x1b[201~1~셋";
    let got = String::from_utf8(paste(sneaky, m)).unwrap();
    assert_eq!(got.matches("\x1b[201~").count(), 1);
    assert!(got.starts_with("\x1b[200~하나\r둘") && got.ends_with("셋\x1b[201~"));
    assert_eq!(paste("가\n나", PLAIN), "가\r나".as_bytes());
}
