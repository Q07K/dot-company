//! 테마 관리와, 어떤 테마를 입어도 화면이 같은 자리에 있는지.

use super::tests::*;
use super::*;
use crate::{
    chat_view::tests::desk,
    themes_view::{self, Page, Reference},
};
use dot_core::{
    building::ThemeOrder,
    themes::{BASE, Theme},
};
use eframe::egui::{Color32, ColorImage};
use egui_kittest::{Harness, kittest::Queryable};
use std::sync::Arc;

type H = Harness<'static, S>;

/// 1층이 이 테마를 입음.
pub(super) fn wearing(mut v: BuildingView, theme: &str) -> BuildingView {
    v.floors[0].theme = theme.into();
    v
}

/// 앱에 든 숲속 마을을 복사한 것처럼 보이는 내 테마.
pub(super) fn mine() -> Theme {
    let all = themes();
    let mut t = (**all.iter().find(|t| t.id == "forest").unwrap()).clone();
    (t.id, t.name, t.built_in) = ("1234abcd".into(), "내 숲속 마을".into(), false);
    t.can_undo = true;
    t
}

pub(super) fn settings(view: BuildingView) -> H {
    let mut h = show(view);
    h.set_size([1280.0, 900.0].into());
    h.state_mut().shell.chosen.clear();
    h.state_mut().shell.place = Place::Settings;
    h.run_steps(3);
    h
}

fn with_mine(notes: &[&str]) -> H {
    let mut v = wearing(busy_company(), "1234abcd");
    let mut t = mine();
    t.notes = notes.iter().map(|n| n.to_string()).collect();
    v.themes.push(Arc::new(t));
    settings(v)
}

/// 직접 그린 참고 그림: 하늘, 언덕, 길.
fn picture() -> Reference {
    let (w, h) = (160, 90);
    let mut px = vec![];
    for y in 0..h {
        for x in 0..w {
            let hill = 52 + ((x as f32 / 23.0).sin() * 9.0) as i32;
            px.push(match () {
                () if (x - 128) * (x - 128) + (y - 18) * (y - 18) < 90 => [250, 214, 120],
                () if y < hill => [138, 190, 222],
                () if (x - 60 - (y - 60)).abs() < 9 => [206, 170, 118],
                () => [116, 164, 92],
            });
        }
    }
    let colors = px
        .iter()
        .map(|c: &[u8; 3]| Color32::from_rgb(c[0], c[1], c[2]));
    Reference {
        path: r"D:\그림\언덕.png".into(),
        small: ColorImage::new([w as usize, h as usize], colors.collect()),
        px,
        texture: None,
    }
}

fn making(by: Option<&str>) -> H {
    let mut h = settings(busy_company());
    let r = &mut h.state_mut().shell.themes;
    r.page = Page::New;
    r.form.name = "바람 언덕".into();
    r.form.concept = "풍차가 있는 언덕 마을, 맑은 하늘, 밀짚 지붕".into();
    r.form.references.push(picture());
    r.form.by = by.and_then(EmployeeId::new);
    h.run_steps(4);
    h
}

pub(super) fn theme_rooms() -> Vec<(&'static str, H)> {
    let mut edit = with_mine(&[]);
    edit.state_mut().shell.themes.page = Page::Edit;
    edit.run_steps(3);
    let by = busy_company().here.unwrap().1.desks[0].employee.id.clone();
    vec![
        ("theme-list", settings(busy_company())),
        (
            "theme-mine",
            with_mine(&["people의 2번째 사람의 머리 모양 \"모히칸\"를 모르겠어요"]),
        ),
        ("theme-edit", edit),
        ("theme-new", making(None)),
        ("theme-ask", making(Some(by.as_str()))),
    ]
}

/// `shots`가 부름.
pub(super) fn draw(dir: &std::path::Path) {
    for t in themes() {
        let mut h = settings(wearing(busy_company(), &t.id));
        h.set_size([1280.0, 800.0].into());
        h.run_steps(5);
        let file = format!("theme-{}.png", t.id);
        h.render().unwrap().save(dir.join(file)).unwrap();
    }
    for (name, mut h) in theme_rooms() {
        for size in [[1280.0, 800.0], [800.0, 600.0]] {
            h.set_size(size.into());
            h.run_steps(5);
            let file = format!("{name}-{}.png", size[0]);
            h.render().unwrap().save(dir.join(file)).unwrap();
        }
    }
}

fn theme_orders(h: &H) -> Vec<BuildingOrder> {
    h.state().done.clone()
}

#[test]
fn theme_card_dresses_only_this_floor() {
    let mut h = settings(busy_company());
    h.get_by_label("우주 정거장 입기").click();
    h.run_steps(3);
    let wear = BuildingOrder::On(floor(1), Order::Wear("space".into()));
    assert_eq!(theme_orders(&h), [wear]);
}

#[test]
fn built_in_theme_is_copied_and_then_changed() {
    let mut h = settings(busy_company());
    assert!(h.query_by_label("고치기").is_none());
    h.get_by_label("복사해서 고치기").click();
    h.run_steps(3);
    let copy = ThemeOrder::Copy {
        from: BASE.into(),
        name: "내 도트 회사".into(),
        floor: Some(floor(1)),
    };
    assert_eq!(theme_orders(&h), [BuildingOrder::Theme(copy)]);
    let s = h.state_mut();
    s.view.themes.push(Arc::new(mine()));
    s.view.floors[0].theme = "1234abcd".into();
    h.run_steps(3);
    h.get_by_label("테마 고치기");
}

#[test]
fn removing_a_theme_asks_first() {
    let mut h = with_mine(&[]);
    h.get_by_label("지우기...").click();
    h.run_steps(3);
    assert_eq!(theme_orders(&h), []);
    h.get_by_label("지우기").click();
    h.run_steps(3);
    let gone = BuildingOrder::Theme(ThemeOrder::Remove("1234abcd".into()));
    assert_eq!(theme_orders(&h), [gone]);
}

#[test]
fn reasons_for_corrections_are_shown() {
    let h = with_mine(&["글이 잘 읽히게 ink 색을 고쳤어요"]);
    h.get_by_label_contains("글이 잘 읽히게");
}

#[test]
fn lost_theme_falls_back_and_says_so() {
    let h = settings(wearing(busy_company(), "deadbeef"));
    h.get_by_label_contains("찾지 못해");
}

#[test]
fn color_code_is_saved_when_the_field_is_left() {
    let mut h = with_mine(&[]);
    h.get_by_label("고치기").click();
    h.run_steps(3);
    let code = |h: &H| {
        h.get_by_role_and_label(eframe::egui::accesskit::Role::TextInput, "색 번호")
            .rect()
    };
    let before = code(&h);
    h.get_by_role_and_label(eframe::egui::accesskit::Role::TextInput, "색 번호")
        .focus();
    h.run_steps(2);
    h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::A);
    h.event(eframe::egui::Event::Text("#f0d0a0".into()));
    h.run_steps(2);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(3);
    let paint = ThemeOrder::Paint(
        "1234abcd".into(),
        dot_core::themes::Slot::Sand,
        [0xf0, 0xd0, 0xa0],
    );
    assert_eq!(theme_orders(&h), [BuildingOrder::Theme(paint)]);
    assert_eq!(code(&h), before);
}

#[test]
fn colors_alone_go_to_nobody() {
    let mut h = making(None);
    h.get_by_label_contains("밖으로 보내지 않아요");
    h.get_by_label("만들어 입기").click();
    h.run_steps(3);
    let orders = theme_orders(&h);
    let [
        BuildingOrder::Theme(ThemeOrder::Make {
            by,
            colors,
            references,
            ..
        }),
    ] = &orders[..]
    else {
        panic!("{orders:?}");
    };
    assert!(by.is_none() && colors.len() >= 3 && references.len() == 1);
    assert_eq!(h.state().shell.place, Place::Settings);
}

#[test]
fn employee_gets_the_concept_after_the_screen_says_where_it_goes() {
    let by = busy_company().here.unwrap().1.desks[0].employee.clone();
    let mut h = making(None);
    h.get_by_label(&format!("{}에게 맡기기", by.name)).click();
    h.run_steps(3);
    // 무엇이 누구에게, 어느 서비스로 가는지
    let words = format!("받는 곳: {} · Claude Code", by.name);
    h.get_by_label_contains(&words);
    h.get_by_label_contains("참고 그림 1장이 이 도구의 서비스로 전송돼요");
    assert_eq!(theme_orders(&h), []);
    h.get_by_label("만들고 맡기기").click();
    h.run_steps(3);
    assert_eq!(theme_orders(&h).len(), 1);
    // 그 직원의 채팅과 사무실을 함께 보며 기다림
    assert_eq!(h.state().shell.place, Place::Office);
    assert_eq!(h.state().shell.chosen[&floor(1)], by.id);
}

#[test]
fn floors_do_not_share_themes() {
    let mut h = show(wearing(building(1, desk(&[])), "space"));
    assert_eq!(theme::worn().id, "space");
    h.state_mut().view.at = Some(floor(2));
    h.state_mut().view.here = building(2, desk(&[])).here;
    h.run_steps(2);
    assert_eq!(theme::worn().id, BASE);
}

#[test]
fn settings_need_a_company() {
    let mut h = show(empty_views().remove(0).1);
    assert!(h.query_by_label("설정").is_none());
    h.state_mut().shell.place = Place::Settings;
    h.run_steps(2);
    assert_eq!(h.state().shell.place, Place::Office);
}

#[test]
fn reference_picture_gives_its_colors_and_ignores_see_through_dots() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hill.png");
    let mut p = image::RgbaImage::from_pixel(400, 200, image::Rgba([90, 170, 230, 255]));
    for (x, y, c) in p.enumerate_pixels_mut() {
        match () {
            () if x < 60 => *c = image::Rgba([255, 0, 255, 0]),
            () if y > 120 => *c = image::Rgba([70, 160, 80, 255]),
            () => {}
        }
    }
    p.save(&path).unwrap();
    let r = themes_view::read(&path).unwrap();
    assert_eq!(r.small.resolution(), [160, 80]);
    let found = dot_core::themes::pick(&r.px, 6);
    assert_eq!(found, [[90, 170, 230], [70, 160, 80]]);
    std::fs::write(&path, b"not a picture").unwrap();
    assert!(themes_view::read(&path).is_err());
}

/// 휴대폰 사진은 옆으로 누운 채 저장되고, 세우는 방향이 따로 적혀 있음.
#[test]
fn photo_is_read_and_stood_upright() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("photo.jpg");
    let sky = [90, 170, 230];
    let mut p = image::RgbImage::from_pixel(400, 200, image::Rgb(sky));
    for (x, _, c) in p.enumerate_pixels_mut() {
        if x >= 240 {
            *c = image::Rgb([70, 160, 80]);
        }
    }
    let mut plain = std::io::Cursor::new(vec![]);
    p.write_to(&mut plain, image::ImageFormat::Jpeg).unwrap();
    let plain = plain.into_inner();
    // 방향 6: 오른쪽으로 90도 돌려서 봄
    let exif =
        b"\xff\xe1\x00\x22Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    for (bytes, size) in [
        (plain.clone(), [160, 80]),
        ([&plain[..2], exif, &plain[2..]].concat(), [80, 160]),
    ] {
        std::fs::write(&path, bytes).unwrap();
        let r = themes_view::read(&path).unwrap();
        assert_eq!(r.small.resolution(), size);
        let found = dot_core::themes::pick(&r.px, 6);
        let near = |c: [u8; 3]| found[0].iter().zip(c).all(|(a, b)| a.abs_diff(b) < 8);
        assert!(near(sky), "{found:?}");
        // 왼쪽에 있던 하늘이 위로 감
        let top = r.px[size[0] - 1];
        let blue = top[2] > top[1];
        assert_eq!(blue, size == [80, 160]);
    }
}

/// 테마 폴더에 넣은 진짜 PNG가 화면의 그림이 됨.
#[test]
fn png_in_the_theme_folder_becomes_furniture() {
    use dot_core::themes::{Closet, Dot, Part};
    let dir = tempfile::tempdir().unwrap();
    let mut c = Closet::open(dir.path().join("themes"), themes_view::decode);
    let id = c.copy(BASE, "시험").unwrap();
    let file = c.folder(&id).unwrap().join("cup.png");
    let red = image::Rgba([200, 30, 40, 255]);
    image::RgbaImage::from_pixel(4, 4, red).save(file).unwrap();
    assert!(c.look());
    let t = c.all().iter().find(|t| t.id == id).unwrap();
    assert_eq!(t.art(Part::Cup).px, [Dot::Color([200, 30, 40]); 16]);
    assert_eq!(t.notes, [""; 0]);
}

#[test]
fn undo_and_new_name_are_sent() {
    let mut h = with_mine(&[]);
    h.get_by_label("되돌리기").click();
    h.run_steps(3);
    let undo = BuildingOrder::Theme(ThemeOrder::Undo("1234abcd".into()));
    assert_eq!(theme_orders(&h), std::slice::from_ref(&undo));
    h.get_by_label("고치기").click();
    h.run_steps(3);
    let role = eframe::egui::accesskit::Role::TextInput;
    h.get_by_role_and_label(role, "테마 이름").focus();
    h.run_steps(2);
    h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::A);
    h.event(eframe::egui::Event::Text("버섯 마을".into()));
    h.run_steps(2);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(3);
    let name = ThemeOrder::Rename("1234abcd".into(), "버섯 마을".into());
    assert_eq!(theme_orders(&h), [undo, BuildingOrder::Theme(name)]);
}

#[test]
fn color_bar_saves_once_when_let_go_and_moves_nothing() {
    use eframe::egui::{Event, Modifiers, PointerButton, accesskit::Role, pos2};
    let mut h = with_mine(&[]);
    h.get_by_label("고치기").click();
    h.run_steps(3);
    let places =
        |h: &H| ["색상", "채도", "밝기"].map(|n| h.get_by_role_and_label(Role::Slider, n).rect());
    let before = places(&h);
    let bar = before[0];
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let at = |part: f32| pos2(bar.left() + bar.width() * part, bar.center().y);
    h.event(Event::PointerMoved(at(0.2)));
    h.run_steps(1);
    h.event(button(at(0.2), true));
    h.run_steps(1);
    for part in [0.3, 0.4, 0.5, 0.6] {
        h.event(Event::PointerMoved(at(part)));
        h.run_steps(1);
        assert_eq!(places(&h), before);
    }
    assert_eq!(theme_orders(&h), []);
    h.event(button(at(0.6), false));
    h.run_steps(3);
    let orders = theme_orders(&h);
    let [BuildingOrder::Theme(ThemeOrder::Paint(_, _, [r, _, b]))] = orders[..] else {
        panic!("{orders:?}");
    };
    // 막대의 가운데를 지나면 파란 쪽
    assert!(b > r);
    assert_eq!(places(&h), before);
}
