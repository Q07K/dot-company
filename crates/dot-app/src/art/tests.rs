use super::*;

fn scene(people: Vec<Person>) -> Scene {
    Scene {
        theme: dot_core::themes::base(),
        size: PLAN,
        cut: 0,
        people,
        dark: false,
    }
}

fn someone(desk: usize, place: Place) -> Person {
    Person {
        look: desk,
        desk,
        place,
        calls: false,
        talks: false,
    }
}

/// 두 그림에서 달라진 곳을 둘러싼 네모.
fn changed(a: &ColorImage, b: &ColorImage) -> Option<(i32, i32, i32, i32)> {
    let w = a.resolution()[0];
    let at = (0..a.pixels().len()).filter(|i| a.pixels()[*i] != b.pixels()[*i]);
    let at: Vec<_> = at.map(|i| ((i % w) as i32, (i / w) as i32)).collect();
    let (xs, ys) = (at.iter().map(|p| p.0), at.iter().map(|p| p.1));
    Some((xs.clone().min()?, ys.clone().min()?, xs.max()?, ys.max()?))
}

#[test]
fn working_person_sits_at_the_desk() {
    let empty = office(&scene(vec![]));
    for (n, (x, y)) in DESKS.into_iter().enumerate() {
        let one = office(&scene(vec![someone(n, Place::Desk(n))]));
        let (left, top, right, bottom) = changed(&empty, &one).unwrap();
        assert!(left >= x && right < x + 36, "{n}");
        assert!(top >= y - 18 && bottom < y + 15, "{n}");
    }
}

#[test]
fn resting_person_keeps_the_desk_on() {
    let empty = office(&scene(vec![]));
    let one = office(&scene(vec![someone(0, Place::Rest(0))]));
    let (left, top, right, bottom) = changed(&empty, &one).unwrap();
    // 책상 화면부터 소파까지
    assert!(left < DESKS[0].0 + 16 && top < DESKS[0].1);
    assert!(right > RESTS[0].0 && bottom > RESTS[0].1);
}

#[test]
fn odd_sizes_are_drawn() {
    for (w, h, cut) in [(1, 1, 0), (333, 345, 31), (1200, 700, 0)] {
        let mut s = scene(vec![]);
        (s.size, s.cut) = ((w, h), cut);
        assert_eq!(office(&s).resolution(), [w as usize, h as usize]);
    }
}

#[test]
fn first_twelve_faces_are_different() {
    let faces: Vec<_> = (0..12)
        .map(|n| face(&dot_core::themes::base(), n).pixels().to_vec())
        .collect();
    for (n, f) in faces.iter().enumerate() {
        assert!(!faces[..n].contains(f), "{n}");
    }
}
