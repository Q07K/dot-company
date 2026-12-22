use super::*;
use alacritty_terminal::index::Column;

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

/// 줄 수가 늘면 진짜 터미널은 아래에 빈 줄을 더함. 지나간 줄을 끌어오면 그 뒤의 글이 어긋남.
#[test]
fn growing_adds_lines_below() {
    let small = Size { cols: 20, rows: 4 };
    let mut t = Term::new(Config::default(), &small, Replies(channel().0));
    let mut p = Processor::<alacritty_terminal::vte::ansi::StdSyncHandler>::new();
    p.advance(&mut t, b"\x1b[H\x1b[2Jready\r\n\r\nC:>");
    fit(&mut t, Size { cols: 30, rows: 9 });
    p.advance(&mut t, b"\x1b[3;4Hab");
    let line = |t: &Term<Replies>, n: i32| {
        let g = t.grid();
        let cells = (0..g.columns()).map(|c| g[Line(n)][Column(c)].c);
        cells.collect::<String>().trim_end().to_string()
    };
    assert_eq!(
        [line(&t, 0), line(&t, 1), line(&t, 2)],
        ["ready", "", "C:>ab"]
    );
    // 지나간 줄은 위로 올려 볼 수 있게 남음
    p.advance(&mut t, b"\r\n1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7");
    let before = t.grid().history_size();
    fit(&mut t, Size { cols: 30, rows: 12 });
    assert_eq!(t.grid().history_size(), before);
    assert_eq!((line(&t, 8), line(&t, 9)), ("7".into(), "".into()));
}
