//! 픽셀 그림: 사람, 가구, 사무실. 화면을 모르고 색 칸만 채움.
//!
//! 무엇을 어디에 얼마나 크게 놓는지는 여기서 정하고, 색과 모양은 테마에서 가져옴.

use dot_core::themes::{Art, COATS, DARK, Dot, HATS, Hair, LOOKS, Look, Part, Rgb, Theme};
use eframe::egui::{Color32, ColorImage};
use std::sync::Arc;

/// 사무실 그림의 원래 크기. 더 넓으면 바닥과 가구가 이어짐.
pub const PLAN: (i32, i32) = (475, 376);

/// 책상 자리. 앞에서부터 채움.
pub const DESKS: [(i32, i32); 12] = [
    (34, 76),
    (71, 76),
    (152, 76),
    (189, 76),
    (34, 128),
    (71, 128),
    (152, 128),
    (189, 128),
    (276, 76),
    (313, 76),
    (276, 128),
    (313, 128),
];

/// 쉬는 곳의 자리와 앉는지.
pub const RESTS: [(i32, i32, bool); 5] = [
    (288, 286, true),
    (316, 286, true),
    (300, 254, false),
    (276, 256, false),
    (336, 316, false),
];

/// 회의실 의자.
pub const CHAIRS: [(i32, i32); dot_core::meeting::SEATS] =
    [(386, 64), (406, 64), (426, 64), (446, 64)];

/// 보고하러 온 직원이 서는 곳.
pub const REPORT: (i32, i32) = (72, 280);

/// 내 책상에 앉은 나.
pub const BOSS: (i32, i32) = (122, 264);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Desk(usize),
    Rest(usize),
    Meet(usize),
    /// 서류를 들고 내 자리 앞에 섬.
    Report,
}

/// 테마가 바꾸지 않는 색: 볼, 입, 옷깃, 신발.
const BLUSH: Rgb = [0xe5, 0x9a, 0x86];
const MOUTH: Rgb = [0x8e, 0x3b, 0x3b];
const LIPS: Rgb = [0xa3, 0x61, 0x4f];
const COLLAR: Rgb = [0xf4, 0xef, 0xe2];
const SHOE: Rgb = [0x1c, 0x18, 0x22];

/// 그림에 나오는 직원.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Person {
    pub look: usize,
    /// 자기 책상. 쉬는 중이어도 화면은 켜 둠.
    pub desk: usize,
    pub place: Place,
    /// 손을 들고 나를 부름.
    pub calls: bool,
    /// 회의에서 말하는 중.
    pub talks: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scene {
    pub theme: Arc<Theme>,
    pub size: (i32, i32),
    /// 창이 낮으면 벽 위쪽을 이만큼 가림.
    pub cut: i32,
    pub people: Vec<Person>,
    /// 불을 끔.
    pub dark: bool,
}

#[derive(Clone, Copy, Default)]
struct Pose {
    sit: bool,
    raise: bool,
    talk: bool,
}

/// 남길 칸 수와 줄여도 되는 곳.
type Zones<'z> = Option<(i32, &'z [(i32, i32)])>;

struct Canvas<'a> {
    theme: &'a Theme,
    w: i32,
    h: i32,
    /// 모든 그림을 이만큼 옮김.
    at: (i32, i32),
    px: Vec<Color32>,
}

fn color([r, g, b]: Rgb) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// `most`칸에서 `want`칸만 남김. `zones`의 앞에서부터 고르게 뺌.
fn cut(most: i32, want: i32, zones: &[(i32, i32)]) -> Vec<i32> {
    let (less, n) = ((most - want).max(0), zones.len() as i32);
    let gone = |c: i32| {
        zones.iter().enumerate().any(|(i, z)| {
            let share = less / n + i32::from((i as i32) < less % n);
            (z.0..z.1).contains(&c) && c - z.0 < share
        })
    };
    (0..most).filter(|c| !gone(*c)).collect()
}

impl<'a> Canvas<'a> {
    fn new(theme: &'a Theme, w: i32, h: i32, fill: Color32) -> Self {
        let px = vec![fill; (w * h) as usize];
        Self {
            theme,
            w,
            h,
            at: (0, 0),
            px,
        }
    }

    fn paint(&mut self, x: i32, y: i32, w: i32, h: i32, f: impl Fn(Color32) -> Color32) {
        let (x, y) = (x + self.at.0, y + self.at.1);
        for row in y.max(0)..(y + h).min(self.h) {
            for col in x.max(0)..(x + w).min(self.w) {
                let p = &mut self.px[(row * self.w + col) as usize];
                *p = f(*p);
            }
        }
    }

    fn r(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        let c = color(c);
        self.paint(x, y, w, h, |_| c);
    }

    /// 테마의 그림에서 고른 칸만 놓음.
    fn put(&mut self, art: &Art, (x, y): (i32, i32), cols: &[i32], rows: &[i32], who: &Look) {
        for (down, row) in rows.iter().enumerate() {
            for (right, col) in cols.iter().enumerate() {
                let c = match art.px[(row * art.size.0 + col) as usize] {
                    Dot::Clear => continue,
                    Dot::Color(c) => c,
                    Dot::Hair => who.hair,
                    Dot::Skin => who.skin,
                    Dot::Shirt => who.shirt,
                    Dot::Shade => who.shade,
                    Dot::Pants => who.pants,
                };
                self.r(x + right as i32, y + down as i32, 1, 1, c);
            }
        }
    }

    fn part(&mut self, part: Part, x: i32, y: i32) {
        self.fit(part, (x, y), None, None);
    }

    /// 너비와 높이를 줄여 놓음.
    fn fit(&mut self, part: Part, at: (i32, i32), wide: Zones, tall: Zones) {
        let theme = self.theme;
        let art = theme.art(part);
        let keep = |most, z: Zones| {
            let (want, zones) = z.unwrap_or((most, &[]));
            cut(most, want, zones)
        };
        let (cols, rows) = (keep(art.size.0, wide), keep(art.size.1, tall));
        self.put(art, at, &cols, &rows, &theme.me);
    }

    /// 무늬를 이어 붙여 채움.
    fn tile(&mut self, part: Part, (x, y): (i32, i32), (w, h): (i32, i32)) {
        let theme = self.theme;
        let art = theme.art(part);
        let cols: Vec<_> = (0..w).map(|c| c % art.size.0).collect();
        let rows: Vec<_> = (0..h).map(|r| r % art.size.1).collect();
        self.put(art, (x, y), &cols, &rows, &theme.me);
    }

    fn image(self) -> ColorImage {
        ColorImage::new([self.w as usize, self.h as usize], self.px)
    }

    // -------------------------------------------- 사람

    fn person(&mut self, x: i32, y: i32, p: &Look, boss: bool, o: Pose) {
        let theme = self.theme;
        let (ink, red) = (theme.office("ink"), theme.office("red"));
        let mut b = |a: i32, c: i32, w: i32, h: i32, k: Rgb| self.r(x + a, y + c, w, h, k);
        b(1, 1, 14, 11, ink);
        b(2, 0, 12, 1, ink);
        b(2, 11, 12, 9, ink);
        b(0, 12, 16, 8, ink);
        if !o.sit {
            b(3, 19, 10, 7, ink);
        }
        b(2, 1, 12, 10, p.hair);
        if p.style == Hair::Bun {
            b(5, -3, 6, 4, ink);
            b(6, -2, 4, 3, p.hair);
        }
        if p.style == Hair::Curly {
            b(3, -1, 3, 2, ink);
            b(9, -1, 3, 2, ink);
            b(4, 0, 2, 1, p.hair);
            b(9, 0, 2, 1, p.hair);
        }
        b(3, 5, 10, 6, p.skin);
        b(3, 4, 10, 2, p.hair);
        match p.style {
            Hair::Side => b(9, 6, 4, 1, p.hair),
            Hair::Long => {
                b(2, 5, 2, 7, p.hair);
                b(12, 5, 2, 7, p.hair);
            }
            Hair::Curly => b(3, 6, 2, 1, p.hair),
            Hair::Bun => {}
        }
        b(5, 7, 1, 2, ink);
        b(10, 7, 1, 2, ink);
        b(4, 9, 1, 1, BLUSH);
        b(11, 9, 1, 1, BLUSH);
        if o.talk {
            b(7, 9, 2, 2, MOUTH);
        } else {
            b(7, 10, 2, 1, LIPS);
        }
        b(3, 12, 10, 7, p.shirt);
        b(3, 17, 10, 2, p.shade);
        b(1, 13, 2, 5, p.shirt);
        b(1, 18, 2, 1, p.skin);
        if !o.raise {
            b(13, 13, 2, 5, p.shirt);
            b(13, 18, 2, 1, p.skin);
        }
        if boss {
            b(6, 12, 4, 2, COLLAR);
            b(7, 12, 2, 5, red);
        } else {
            b(6, 12, 1, 2, COLLAR);
            b(9, 12, 1, 2, COLLAR);
            b(7, 14, 2, 3, COLLAR);
        }
        if let Some(n) = p.coat {
            self.wear(COATS[n], x, y + 12, p);
        }
        let mut b = |a: i32, c: i32, w: i32, h: i32, k: Rgb| self.r(x + a, y + c, w, h, k);
        if o.raise {
            b(12, 1, 4, 12, ink);
            b(13, 4, 2, 9, p.shirt);
            b(13, 2, 2, 2, p.skin);
        }
        if !o.sit {
            for leg in [4, 9] {
                b(leg, 20, 3, 4, p.pants);
                b(leg, 24, 3, 1, SHOE);
            }
        }
        if let Some(n) = p.hat {
            self.wear(HATS[n], x - 1, y - 3, p);
        }
    }

    fn wear(&mut self, part: Part, x: i32, y: i32, who: &Look) {
        let art = self.theme.art(part);
        let (cols, rows) = (
            cut(art.size.0, art.size.0, &[]),
            cut(art.size.1, art.size.1, &[]),
        );
        self.put(art, (x, y), &cols, &rows, who);
    }

    fn staff(&mut self, x: i32, y: i32, look: usize, pose: Pose) {
        let theme = self.theme;
        self.person(x, y, &theme.looks[look % LOOKS], false, pose);
    }

    // -------------------------------------------- 가구

    fn window(&mut self, x: i32) {
        self.part(Part::Window, x - 2, 7);
    }

    fn plant(&mut self, x: i32, y: i32) {
        self.part(Part::Plant, x - 3, y - 8);
    }

    fn shelf(&mut self, x: i32, y: i32, w: i32) {
        let wide = Some((w + 2, &[(36, 40)][..]));
        self.fit(Part::Shelf, (x - 1, y - 5), wide, None);
    }

    fn sofa(&mut self, x: i32, y: i32, w: i32) {
        let wide = Some((w + 2, &[(8, 20), (40, 52)][..]));
        self.fit(Part::Sofa, (x - 1, y - 5), wide, None);
    }

    fn coffee_table(&mut self, x: i32, y: i32, w: i32) {
        let wide = Some((w + 2, &[(10, 24)][..]));
        self.fit(Part::CoffeeTable, (x - 1, y - 1), wide, None);
    }

    /// 가로로 놓인 허리 높이 칸막이.
    fn low_wall(&mut self, x: i32, y: i32, w: i32) {
        self.fit(Part::LowWall, (x, y), Some((w, &[(20, 90)][..])), None);
    }

    fn side_wall(&mut self, x: i32, y: i32, h: i32) {
        let tall = Some((h + 6, &[(40, 140)][..]));
        self.fit(Part::SideWall, (x, y), None, tall);
    }

    fn meeting_room(&mut self, people: &[Person]) {
        let theme = self.theme;
        self.part(Part::MeetingFloor, 370, 42);
        self.part(Part::Board, 400, 6);
        for p in people {
            let Place::Meet(n) = p.place else { continue };
            let pose = Pose {
                sit: true,
                raise: p.calls,
                talk: p.talks,
            };
            let (x, y) = CHAIRS[n];
            self.staff(x, y, p.look, pose);
        }
        self.part(Part::MeetingTable, 383, 81);
        self.part(Part::Chair, 396, 107);
        self.part(Part::Chair, 430, 107);
        let glass = color(theme.office("glass"));
        self.paint(370, 142, 72, 12, |p| p.lerp_to_gamma(glass, 0.35));
        let frame = theme.office("glass_frame");
        for (x, y, w, h) in [
            (368, 36, 2, 120),
            (368, 141, 74, 1),
            (368, 154, 74, 2),
            (392, 141, 1, 13),
            (417, 141, 1, 13),
            (441, 141, 2, 15),
            (475, 36, 2, 120),
        ] {
            self.r(x, y, w, h, frame);
        }
    }

    fn lounge(&mut self) {
        self.part(Part::LoungeRug, 262, 212);
        self.part(Part::Counter, 269, 224);
        self.part(Part::Fridge, 339, 224);
        self.sofa(281, 296, 60);
        self.coffee_table(295, 327, 32);
        self.part(Part::Cup, 302, 329);
        self.part(Part::Cup, 315, 330);
        self.plant(268, 344);
    }

    /// 창이 원래 그림보다 넓을 때 오른쪽을 채움.
    fn beyond(&mut self, w: i32) {
        for x in (490..w).step_by(88) {
            self.window(x);
            self.window(x + 44);
        }
        for x in (496..w).step_by(88) {
            self.plant(x, 66);
            self.sofa(x + 20, 72, 46);
            self.coffee_table(x + 27, 104, 32);
            self.part(Part::Paper, x + 34, 106);
            self.low_wall(x - 12, 158, 76);
        }
        for x in (476..w).step_by(50) {
            self.shelf(x, 232, 42);
            self.shelf(x, 276, 42);
        }
    }

    fn office(&mut self, w: i32, h: i32, people: &[Person]) {
        self.tile(Part::Wall, (0, 0), (w, 42));
        self.tile(Part::Floor, (0, 42), (w, h - 42));
        self.tile(Part::Path, (0, 176), (w, 22));
        self.tile(Part::Path, (118, 62), (24, 184));
        for x in [24, 68, 158, 202, 276, 320] {
            self.window(x);
        }
        self.part(Part::Clock, 123, 8);
        self.beyond(w);

        // 일하는 곳
        for (n, (x, y)) in DESKS.into_iter().enumerate() {
            let here = people.iter().find(|p| p.place == Place::Desk(n));
            if let Some(p) = here {
                let pose = Pose {
                    sit: true,
                    raise: p.calls,
                    talk: p.calls,
                };
                self.staff(x + 10, y - 15, p.look, pose);
            }
            let on = people.iter().any(|p| p.desk == n);
            let desk = if on { Part::Desk } else { Part::DeskOff };
            self.part(desk, x - 1, y - 8);
        }
        self.plant(14, 66);
        self.plant(236, 66);
        self.low_wall(10, 158, 96);
        self.low_wall(154, 158, 96);
        self.side_wall(252, 56, 104);
        self.low_wall(262, 158, 32);
        self.low_wall(332, 158, 30);
        self.meeting_room(people);

        // 내 자리
        self.low_wall(10, 206, 96);
        self.low_wall(154, 206, 96);
        self.side_wall(252, 206, 152);
        self.part(Part::BossRug, 62, 246);
        self.shelf(16, 232, 38);
        self.plant(20, 336);
        self.plant(232, 336);
        let sit = Pose {
            sit: true,
            ..Pose::default()
        };
        let theme = self.theme;
        self.person(BOSS.0, BOSS.1, &theme.me, true, sit);
        self.part(Part::BossDesk, 97, 277);
        if let Some(p) = people.iter().find(|p| p.place == Place::Report) {
            let talk = Pose {
                talk: true,
                ..Pose::default()
            };
            let (x, y) = REPORT;
            self.staff(x, y, p.look, talk);
            self.part(Part::Report, x + 12, y + 12);
        }
        self.sofa(206, 262, 38);
        self.coffee_table(214, 293, 22);
        self.part(Part::Cup, 223, 294);

        // 쉬는 곳
        self.lounge();
        let shade = self.theme.office("sofa_dark");
        for p in people {
            let Place::Rest(n) = p.place else { continue };
            let (x, y, sit) = RESTS[n];
            let pose = Pose {
                sit,
                ..Pose::default()
            };
            self.staff(x, y, p.look, pose);
            if sit {
                self.r(x, y + 20, 16, 2, shade);
            }
        }
        self.side_wall(364, 206, 152);

        // 자료실
        for x in [376, 426] {
            self.shelf(x, 232, 42);
            self.shelf(x, 276, 42);
        }
        self.part(Part::ReadingTable, 391, 327);
        self.plant(456, 342);
    }
}

pub fn office(s: &Scene) -> ColorImage {
    let (w, h) = s.size;
    let mut c = Canvas::new(&s.theme, w, h, Color32::BLACK);
    c.at.1 = -s.cut;
    c.office(w, h + s.cut, &s.people);
    if s.dark {
        for p in &mut c.px {
            *p = p.lerp_to_gamma(color(DARK), 0.6);
        }
    }
    c.image()
}

/// 회의실 안. 직원들과 나. `talks`는 말하는 직원.
pub fn meeting(theme: &Theme, w: i32, looks: &[usize], talks: Option<usize>) -> ColorImage {
    let mut c = Canvas::new(theme, w, MEETING, Color32::BLACK);
    let wall = theme.art(Part::Wall);
    let cols: Vec<_> = (0..w).map(|x| x % wall.size.0).collect();
    let rows = cut(wall.size.1, 22, &[(3, 37)]);
    c.put(wall, (0, 0), &cols, &rows, &theme.me);
    c.r(0, 22, w, MEETING - 22, theme.office("meeting_dark"));
    c.part(Part::Board, 6, 1);
    // 칠판을 가리지 않되, 여럿이면 모두 보이게 당김
    let left = (w - 22 * (looks.len() as i32 + 1) - 6).min(76);
    for (n, look) in looks.iter().enumerate() {
        let pose = Pose {
            sit: true,
            talk: talks == Some(n),
            raise: false,
        };
        let x = left + 22 * n as i32;
        c.staff(x, 8, *look, pose);
    }
    let sit = Pose {
        sit: true,
        ..Pose::default()
    };
    let me = left + 22 * looks.len() as i32;
    c.person(me, 8, &theme.me, true, sit);
    let wide = Some((me - left + 34, &[(50, 116)][..]));
    c.fit(Part::CouncilTable, (left - 9, 26), wide, None);
    c.image()
}

/// 테마를 고를 때 보이는 작은 사무실의 크기.
pub const SAMPLE: (i32, i32) = (118, 46);

pub fn sample(theme: &Theme) -> ColorImage {
    let (w, h) = SAMPLE;
    let mut c = Canvas::new(theme, w, h, Color32::BLACK);
    let wall = theme.art(Part::Wall);
    let cols: Vec<_> = (0..w).map(|x| x % wall.size.0).collect();
    c.put(
        wall,
        (0, 0),
        &cols,
        &cut(wall.size.1, 20, &[(3, 37)]),
        &theme.me,
    );
    c.tile(Part::Floor, (0, 20), (w, h - 20));
    c.part(Part::Window, 18, -4);
    c.part(Part::Window, 74, -4);
    c.plant(4, 22);
    let sit = Pose {
        sit: true,
        ..Pose::default()
    };
    c.staff(28, 13, 0, sit);
    c.part(Part::Desk, 17, 20);
    c.staff(61, 17, 1, Pose::default());
    c.sofa(82, 25, 38);
    c.image()
}

/// 회의실 안 그림의 높이.
pub const MEETING: i32 = 41;

/// 서류를 들고 앞에 선 직원의 크기.
pub const VISITOR: (i32, i32) = (24, 25);

pub fn visitor(theme: &Theme, look: usize) -> ColorImage {
    let mut c = Canvas::new(theme, VISITOR.0, VISITOR.1, Color32::TRANSPARENT);
    c.at.1 = 3;
    let talk = Pose {
        talk: true,
        ..Pose::default()
    };
    c.staff(0, 0, look, talk);
    c.part(Part::Report, 13, 10);
    c.image()
}

/// 얼굴 사진. 18×17칸.
pub fn face(theme: &Theme, look: usize) -> ColorImage {
    let mut c = Canvas::new(theme, 18, 17, color(theme.office("portrait")));
    c.at = (1, 3);
    c.staff(0, 0, look, Pose::default());
    c.image()
}

#[cfg(test)]
mod tests;
