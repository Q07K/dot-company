use super::*;

fn read(json: &str) -> Theme {
    let mut t = blank("t");
    t.fill(json, &|_| None).unwrap();
    t
}

/// 글자와 바탕이 읽히는지. 떨어진 짝을 돌려줌.
fn unread(t: &Theme) -> Vec<(Slot, Slot, f32)> {
    let ratio = |a, b| contrast(t.screen(a), t.screen(b));
    let all = PAIRS
        .iter()
        .map(|&(a, b, least)| (a, b, least, ratio(a, b)));
    all.filter(|(_, _, least, r)| r < least)
        .map(|(a, b, _, r)| (a, b, r))
        .collect()
}

#[test]
fn built_in_themes_are_whole() {
    let all = built_in();
    assert!(all.len() >= 3);
    assert_eq!(all[0].id, BASE);
    for t in &all {
        assert_eq!(t.notes, [""; 0], "{}", t.name);
        assert_eq!(unread(t), [], "{}", t.name);
        assert!(t.built_in && !t.name.is_empty() && !t.about.is_empty());
    }
}

#[test]
fn base_theme_says_everything() {
    let v: Value = serde_json::from_str(BUILT_IN[0].1).unwrap();
    for (_, name, _) in SLOTS {
        assert!(v["screen"][name].is_string(), "{name}");
    }
    for (name, _) in OFFICE {
        assert!(v["office"][name].is_string(), "{name}");
    }
    for p in PARTS {
        let own = p.name.starts_with("hat") || p.name.starts_with("coat") || p.name == "corner";
        assert_eq!(v["art"][p.name].is_array(), !own, "{}", p.name);
    }
    assert_eq!(v["people"].as_array().unwrap().len(), LOOKS);
}

#[test]
fn missing_things_follow_the_base() {
    let t = read(r##"{"name": "내 것", "screen": {"sand": "#ffe0a0"}}"##);
    let base = blank("t");
    assert_eq!(t.name, "내 것");
    assert_eq!(t.screen(Slot::Sand), [0xff, 0xe0, 0xa0]);
    assert_eq!(t.screen(Slot::Paper), base.screen(Slot::Paper));
    assert_eq!((&t.looks, &t.art), (&base.looks, &base.art));
    assert_eq!(t.notes, [""; 0]);
}

#[test]
fn office_color_repaints_the_furniture() {
    let t = read(r##"{"office": {"desk": "#010203"}}"##);
    let base = blank("t");
    let same = |p: Part| t.art(p) == base.art(p);
    assert!(!same(Part::Desk) && same(Part::Clock));
    assert!(t.art(Part::Desk).px.contains(&Dot::Color([1, 2, 3])));
}

#[test]
fn wrong_values_fall_back_one_by_one_and_say_why() {
    let t = read(
        r##"{
            "screen": {"paper": "분홍", "sand": "#ffe0a0", "papper": "#ffffff"},
            "office": {"floor": 3},
            "people": [{"hair": "#zz0000", "shirt": "#102030", "style": "모히칸"}],
            "art": {"desk": [["ink", 0, 0, 5, 5], ["nocolor", 1, 1, 2, 2]],
                    "plant": "나무", "tree": []}
        }"##,
    );
    let base = blank("t");
    assert_eq!(t.screen(Slot::Paper), base.screen(Slot::Paper));
    assert_eq!(t.screen(Slot::Sand), [0xff, 0xe0, 0xa0]);
    assert_eq!(t.office("floor"), base.office("floor"));
    assert_eq!(t.looks[0].hair, base.looks[0].hair);
    assert_eq!(t.looks[0].shirt, [0x10, 0x20, 0x30]);
    // 반쯤 틀린 그림은 섞어 쓰지 않고 통째로 기본 그림을 씀
    assert_eq!(t.art(Part::Desk), base.art(Part::Desk));
    assert_eq!(t.art(Part::Plant), base.art(Part::Plant));
    for word in [
        "paper",
        "papper",
        "floor",
        "zz0000",
        "모히칸",
        "nocolor",
        "plant",
        "tree",
    ] {
        assert!(
            t.notes.iter().any(|n| n.contains(word)),
            "{word}: {:?}",
            t.notes
        );
    }
}

#[test]
fn broken_file_is_an_error_not_a_panic() {
    let mut t = blank("t");
    let before = t.clone();
    for bad in ["", "{", "[]", "3", "{\"name\":"] {
        assert!(t.fill(bad, &|_| None).is_err(), "{bad}");
    }
    assert_eq!(t, before);
    // 터무니없는 자리와 크기
    let far = r##"{"art": {"desk": [["ink", -9999999999, 5, 99999999999, 1e300]]}}"##;
    read(far);
}

#[test]
fn unreadable_text_is_corrected() {
    let t = read(r##"{"screen": {"ink": "#ffffff", "paper": "#ffffff", "muted": "#fefefe"}}"##);
    assert_eq!(unread(&t), []);
    assert!(!t.notes.is_empty());
    let dark = read(r##"{"screen": {"paper": "#10141c", "card": "#1a2030", "shade": "#0c1018"}}"##);
    assert_eq!(unread(&dark), []);
    assert_eq!(dark.screen(Slot::Paper), [0x10, 0x14, 0x1c]);
}

/// 어떤 색을 넣어도 글이 읽히고 허용과 거절이 구분되는지.
#[test]
fn any_colors_end_up_readable() {
    let mut seed = 7u32;
    let mut next = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 24) as u8
    };
    for _ in 0..3000 {
        let mut c = SLOTS.map(|_| [next(), next(), next()]);
        let given = c;
        settle(&mut c);
        let bad = PAIRS
            .iter()
            .filter(|p| contrast(c[p.0 as usize], c[p.1 as usize]) < p.2);
        assert_eq!(bad.count(), 0, "{given:?}");
        assert!(is_green(c[Slot::Green as usize]), "{given:?}");
        assert!(is_red(c[Slot::Red as usize]), "{given:?}");
    }
    // 파일로 읽어도 같음
    for _ in 0..60 {
        let colors = SLOTS.map(|(_, name, _)| {
            let c = [next(), next(), next()];
            format!("\"{name}\": \"{}\"", hex(c))
        });
        let json = format!("{{\"screen\": {{{}}}}}", colors.join(","));
        let t = read(&json);
        assert_eq!(unread(&t), [], "{json}");
        assert!(is_green(t.screen(Slot::Green)), "{json}");
        assert!(is_red(t.screen(Slot::Red)), "{json}");
    }
}

#[test]
fn allow_stays_green_and_refuse_stays_red() {
    let t = read(r##"{"screen": {"green": "#c02020", "red": "#20a040"}}"##);
    assert!(is_green(t.screen(Slot::Green)));
    assert!(is_red(t.screen(Slot::Red)));
    assert_eq!(t.notes.len(), 2);
}

#[test]
fn colors_are_picked_from_a_picture() {
    // 하늘, 풀, 나무, 작은 빨간 점
    let mut px = vec![[90, 170, 230]; 5000];
    px.extend(vec![[70, 160, 80]; 3000]);
    px.extend(vec![[120, 80, 50]; 1500]);
    px.extend(vec![[220, 40, 40]; 300]);
    let found = pick(&px, 6);
    let near = |c: Rgb| {
        found
            .iter()
            .any(|f| (0..3).all(|i| f[i].abs_diff(c[i]) < 12))
    };
    assert!(near([90, 170, 230]) && near([70, 160, 80]) && near([120, 80, 50]));
    assert!(near([220, 40, 40]), "{found:?}");
    assert!(found.len() <= 6);
    assert_eq!(pick(&[], 6), [[0; 3]; 0]);
}

#[test]
fn picked_colors_make_a_readable_theme() {
    let base = blank("t");
    for colors in [
        vec![[90, 170, 230], [70, 160, 80], [120, 80, 50]],
        vec![[5, 5, 9]],
        vec![[250, 250, 250], [255, 0, 255]],
        vec![],
    ] {
        let json = write(&recolor(&colors));
        let t = read(&json);
        assert_eq!(unread(&t), [], "{colors:?}");
        assert!(t.notes.is_empty(), "{colors:?} {:?}", t.notes);
        assert_eq!(colors.is_empty(), t.screen == base.screen);
    }
}

#[test]
fn written_theme_reads_back_the_same() {
    for (id, text) in BUILT_IN {
        let v: Value = serde_json::from_str(text).unwrap();
        let again: Value = serde_json::from_str(&write(&v)).unwrap();
        assert_eq!(v, again, "{id}");
        // 그림 한 칸이 한 줄
        assert!(write(&v).lines().all(|l| l.len() < 200), "{id}");
    }
}

// ---------------------------------------------------------------- 폴더

/// 시험에서 쓰는 그림 파일: 너비, 높이, 그리고 한 가지 색.
fn decode(b: &[u8]) -> Option<Bitmap> {
    let &[w, h, r, g, b, a] = b else { return None };
    Some(Bitmap {
        size: (w.into(), h.into()),
        rgba: [r, g, b, a].repeat(usize::from(w) * usize::from(h)),
    })
}

fn closet() -> (tempfile::TempDir, Closet) {
    let dir = tempfile::tempdir().unwrap();
    let c = Closet::open(dir.path().join("themes"), decode);
    (dir, c)
}

fn find<'a>(c: &'a Closet, id: &str) -> &'a Theme {
    c.all().iter().find(|t| t.id == id).unwrap()
}

#[test]
fn copy_can_be_changed_and_the_original_stays() {
    let (dir, mut c) = closet();
    let id = c.copy(BASE, "내 사무실").unwrap();
    let mine = find(&c, &id);
    assert_eq!((mine.name.as_str(), mine.built_in), ("내 사무실", false));
    assert_eq!(mine.art, find(&c, BASE).art);
    c.paint(&id, Slot::Sand, [250, 210, 170]).unwrap();
    assert_eq!(find(&c, &id).screen(Slot::Sand), [250, 210, 170]);
    assert_ne!(find(&c, BASE).screen(Slot::Sand), [250, 210, 170]);
    assert!(c.paint(BASE, Slot::Sand, [1, 2, 3]).is_err());
    // 껐다 켜도 남음
    let c = Closet::open(dir.path().join("themes"), decode);
    assert_eq!(find(&c, &id).screen(Slot::Sand), [250, 210, 170]);
}

#[test]
fn file_changed_by_someone_else_is_seen() {
    let (_dir, mut c) = closet();
    let id = c.copy(BASE, "숲").unwrap();
    assert!(!c.look());
    let file = c.folder(&id).unwrap().join(FILE);
    std::fs::write(&file, r##"{"name": "숲", "office": {"floor": "#00ff00"}}"##).unwrap();
    assert!(c.look());
    assert_eq!(find(&c, &id).office("floor"), [0, 255, 0]);
    assert!(!c.look());
}

#[test]
fn half_written_file_keeps_the_last_good_look() {
    let (_dir, mut c) = closet();
    let id = c.copy(BASE, "숲").unwrap();
    c.paint(&id, Slot::Sand, [250, 210, 170]).unwrap();
    let file = c.folder(&id).unwrap().join(FILE);
    std::fs::write(&file, r#"{"name": "숲", "off"#).unwrap();
    assert!(c.look());
    let t = find(&c, &id);
    assert_eq!(t.screen(Slot::Sand), [250, 210, 170]);
    assert!(!t.notes.is_empty());
}

#[test]
fn changes_can_be_undone_even_after_a_restart() {
    let (dir, mut c) = closet();
    let id = c.copy(BASE, "숲").unwrap();
    let first = find(&c, &id).clone();
    assert!(!first.can_undo);
    c.paint(&id, Slot::Sand, [250, 210, 170]).unwrap();
    let file = c.folder(&id).unwrap().join(FILE);
    std::fs::write(&file, r#"{"name": "다 바꿈"}"#).unwrap();
    c.look();
    assert!(find(&c, &id).can_undo);
    let mut c = Closet::open(dir.path().join("themes"), decode);
    c.undo(&id).unwrap();
    assert_eq!(find(&c, &id).name, "숲");
    assert_eq!(find(&c, &id).screen(Slot::Sand), [250, 210, 170]);
    c.undo(&id).unwrap();
    let now = find(&c, &id);
    assert_eq!((now.screen, now.can_undo), (first.screen, false));
}

#[test]
fn removed_theme_is_gone_but_its_files_can_be_brought_back() {
    let (dir, mut c) = closet();
    let id = c.copy(BASE, "숲").unwrap();
    c.remove(&id).unwrap();
    assert!(c.all().iter().all(|t| t.id != id));
    assert!(!c.look());
    assert!(c.remove(BASE).is_err());
    let left = std::fs::read_dir(dir.path().join("themes/removed")).unwrap();
    assert_eq!(left.count(), 1);
}

#[test]
fn guide_names_everything_that_can_change() {
    let g = guide();
    let names = SLOTS.iter().map(|(_, n, _)| *n);
    let names = names.chain(OFFICE.iter().map(|(n, _)| *n));
    for n in names.chain(PARTS.iter().map(|p| p.name)) {
        assert!(g.contains(&format!("| `{n}` |")), "{n}");
    }
    // 설명에 적은 보기도 그대로 읽힘
    let from = g.find("```json").unwrap() + 7;
    let to = from + g[from..].find("```").unwrap();
    assert_eq!(read(&g[from..to]).notes, [""; 0]);
}

/// 큰 파일을 읽느라 화면이 끊기지 않는지는 앱에서 봄. 여기서는 같은 것을 두 번 읽지 않는지만 봄.
#[test]
fn unchanged_themes_are_the_same_ones() {
    let (_dir, mut c) = closet();
    let id = c.copy(BASE, "숲").unwrap();
    let other = c.copy(BASE, "바다").unwrap();
    let before = c.all().iter().find(|t| t.id == other).unwrap().clone();
    c.paint(&id, Slot::Sand, [250, 210, 170]).unwrap();
    let after = c.all().iter().find(|t| t.id == other).unwrap();
    assert!(Arc::ptr_eq(&before, after));
}

#[test]
fn picture_file_replaces_a_part() {
    let (_dir, mut c) = closet();
    let id = c.copy(BASE, "숲").unwrap();
    let folder = c.folder(&id).unwrap();
    let base = find(&c, BASE).art(Part::Cup).clone();
    // 크기가 다르면 쓰지 않음
    std::fs::write(folder.join("cup.png"), [5, 5, 9, 8, 7, 255]).unwrap();
    assert!(c.look());
    assert_eq!(*find(&c, &id).art(Part::Cup), base);
    assert!(find(&c, &id).notes.iter().any(|n| n.contains("cup")));
    std::fs::write(folder.join("cup.png"), [4, 4, 9, 8, 7, 255]).unwrap();
    assert!(c.look());
    assert_eq!(find(&c, &id).art(Part::Cup).px, [Dot::Color([9, 8, 7]); 16]);
    // 그림이 아닌 파일
    std::fs::write(folder.join("cup.png"), b"not a picture").unwrap();
    assert!(c.look());
    assert_eq!(*find(&c, &id).art(Part::Cup), base);
}
