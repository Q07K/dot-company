//! 픽셀 그림: 사람, 가구, 사무실. 화면을 모르고 색 칸만 채움.

use eframe::egui::{Color32, ColorImage};

const INK: u32 = 0x2a2433;
const WHITE: u32 = 0xf6f3ea;
const RED: u32 = 0xc8402f;
const LEAF: u32 = 0x6cc08c;
const GOLD: u32 = 0xe0a63a;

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hair {
    Side,
    Long,
    Curly,
    Bun,
}

#[derive(Clone, Copy)]
struct Look {
    hair: u32,
    skin: u32,
    shirt: u32,
    shade: u32,
    pants: u32,
    style: Hair,
}

const fn look(hair: u32, skin: u32, shirt: u32, shade: u32, pants: u32, style: Hair) -> Look {
    Look {
        hair,
        skin,
        shirt,
        shade,
        pants,
        style,
    }
}

/// 채용한 차례로 하나씩 씀.
const LOOKS: [Look; 12] = [
    look(0x3d5a4c, 0xf2c9a0, 0x4fb395, 0x37907a, 0x3b4660, Hair::Side),
    look(0x5a2f35, 0xf2c9a0, 0x5273a3, 0x3f5a82, 0x3b4660, Hair::Long),
    look(
        0xc9a46a,
        0xf6d7b8,
        0x7b6f63,
        0x5f554b,
        0x3b4660,
        Hair::Curly,
    ),
    look(0x2f2a3a, 0xe0a878, 0xb8584c, 0x93403a, 0x3b4660, Hair::Bun),
    look(0x6b4630, 0xd99b6c, 0x8b9a5b, 0x6d7b43, 0x3b4660, Hair::Side),
    look(0xa8662c, 0xf0c090, 0xe0a63a, 0xb98022, 0x4c3d4f, Hair::Long),
    look(
        0xd9d2c4,
        0xf6d7b8,
        0x6f93c4,
        0x5273a3,
        0x4a4a5c,
        Hair::Curly,
    ),
    look(0x7a3b2e, 0xd99b6c, 0x7a6bb0, 0x5d5090, 0x3b4660, Hair::Bun),
    look(0x46352c, 0xd99b6c, 0xe6dcc4, 0xcbbb97, 0x3b4660, Hair::Side),
    look(0x1f2430, 0xf2c9a0, 0xc98aa6, 0xa56a86, 0x4c3d4f, Hair::Long),
    look(
        0x5b5678,
        0xf0c090,
        0x4fb395,
        0x37907a,
        0x4a4a5c,
        Hair::Curly,
    ),
    look(0x93403a, 0xf6d7b8, 0x48646a, 0x33494f, 0x4c3d4f, Hair::Bun),
];
const ME: Look = look(0x28232f, 0xf0c49a, 0x3a3f55, 0x2a2e42, 0x2a2e42, Hair::Side);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Desk(usize),
    Rest(usize),
    Meet(usize),
    /// 서류를 들고 내 자리 앞에 섬.
    Report,
}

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

struct Canvas {
    w: i32,
    h: i32,
    /// 모든 그림을 이만큼 옮김.
    at: (i32, i32),
    px: Vec<Color32>,
}

fn color(c: u32) -> Color32 {
    let [_, r, g, b] = c.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

impl Canvas {
    fn new(w: i32, h: i32, fill: Color32) -> Self {
        let px = vec![fill; (w * h) as usize];
        Self {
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

    fn r(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let c = color(c);
        self.paint(x, y, w, h, |_| c);
    }

    fn image(self) -> ColorImage {
        ColorImage::new([self.w as usize, self.h as usize], self.px)
    }

    // -------------------------------------------- 사람

    fn person(&mut self, x: i32, y: i32, p: &Look, boss: bool, o: Pose) {
        let mut b = |a: i32, c: i32, w: i32, h: i32, k: u32| self.r(x + a, y + c, w, h, k);
        b(1, 1, 14, 11, INK);
        b(2, 0, 12, 1, INK);
        b(2, 11, 12, 9, INK);
        b(0, 12, 16, 8, INK);
        if !o.sit {
            b(3, 19, 10, 7, INK);
        }
        b(2, 1, 12, 10, p.hair);
        if p.style == Hair::Bun {
            b(5, -3, 6, 4, INK);
            b(6, -2, 4, 3, p.hair);
        }
        if p.style == Hair::Curly {
            b(3, -1, 3, 2, INK);
            b(9, -1, 3, 2, INK);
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
        b(5, 7, 1, 2, INK);
        b(10, 7, 1, 2, INK);
        b(4, 9, 1, 1, 0xe59a86);
        b(11, 9, 1, 1, 0xe59a86);
        if o.talk {
            b(7, 9, 2, 2, 0x8e3b3b);
        } else {
            b(7, 10, 2, 1, 0xa3614f);
        }
        b(3, 12, 10, 7, p.shirt);
        b(3, 17, 10, 2, p.shade);
        b(1, 13, 2, 5, p.shirt);
        b(1, 18, 2, 1, p.skin);
        if o.raise {
            b(12, 1, 4, 12, INK);
            b(13, 4, 2, 9, p.shirt);
            b(13, 2, 2, 2, p.skin);
        } else {
            b(13, 13, 2, 5, p.shirt);
            b(13, 18, 2, 1, p.skin);
        }
        if boss {
            b(6, 12, 4, 2, 0xf4efe2);
            b(7, 12, 2, 5, RED);
        } else {
            b(6, 12, 1, 2, 0xf4efe2);
            b(9, 12, 1, 2, 0xf4efe2);
            b(7, 14, 2, 3, 0xf4efe2);
        }
        if !o.sit {
            for leg in [4, 9] {
                b(leg, 20, 3, 4, p.pants);
                b(leg, 24, 3, 1, 0x1c1822);
            }
        }
    }

    // -------------------------------------------- 가구

    fn floor(&mut self, y: i32, w: i32, h: i32) {
        const LINE: u32 = 0xa97c4d;
        self.r(0, y, w, h, 0xc79a67);
        for row in 0..=h / 8 {
            let top = y + row * 8;
            self.r(0, top, w, 1, LINE);
            for x in ((row % 2 * 14)..w).step_by(28) {
                self.r(x, top, 1, 8, LINE);
                self.r(x + 4, top + 4, 9, 1, 0xbd8f5d);
            }
        }
    }

    fn wall(&mut self, w: i32, h: i32) {
        self.r(0, 0, w, h, 0x48646a);
        self.r(0, 0, w, 3, 0x5a7a80);
        self.r(0, h - 5, w, 5, 0x33494f);
        self.r(0, h - 5, w, 1, 0x6b8c90);
    }

    fn window(&mut self, x: i32, y: i32) {
        let (w, h) = (34, 18);
        self.r(x - 2, y - 2, w + 4, h + 4, INK);
        self.r(x - 1, y - 1, w + 2, h + 2, 0xe6dcc4);
        self.r(x, y, w, h, 0xf0b778);
        self.r(x, y + 8, w, h - 8, 0xe48f6a);
        for (a, b, q) in [(2, 9, 6), (9, 15, 5), (15, 11, 7), (24, 17, 6)] {
            self.r(x + a, y + h - b, q, b, 0x5b5678);
            for i in (2..b - 1).step_by(3) {
                self.r(x + a + 1 + i % 2, y + h - b + i, 1, 1, 0xffe19a);
            }
        }
        self.r(x + w / 2 - 1, y, 1, h, 0xe6dcc4);
    }

    fn board(&mut self, x: i32, y: i32) {
        let (w, h) = (58, 18);
        self.r(x - 2, y - 2, w + 4, h + 5, INK);
        self.r(x - 1, y - 1, w + 2, h + 2, 0xb9b2a4);
        self.r(x, y, w, h, WHITE);
        self.r(x + 3, y + 2, 23, 2, RED);
        for i in 0..3 {
            let dot = if i < 2 { 0x37907a } else { 0xc9c2b4 };
            self.r(x + 3, y + 6 + i * 4, 2, 2, dot);
            self.r(x + 7, y + 6 + i * 4, 17 - i * 3, 1, 0x5b5678);
        }
        self.r(x + 35, y + 3, 8, 4, 0x5273a3);
        self.r(x + 43, y + 5, 4, 1, INK);
        self.r(x + 47, y + 3, 8, 4, GOLD);
        self.r(x + 41, y + 9, 8, 4, 0x37907a);
        self.r(x + w - 12, y + h, 8, 1, RED);
    }

    fn plant(&mut self, x: i32, y: i32) {
        self.r(x, y + 10, 10, 8, INK);
        self.r(x + 1, y + 11, 8, 6, 0xb8584c);
        self.r(x + 1, y + 2, 8, 9, INK);
        self.r(x + 2, y + 1, 6, 9, 0x3f8f63);
        self.r(x - 1, y + 4, 4, 4, 0x56a877);
        self.r(x + 7, y + 3, 4, 4, 0x56a877);
        self.r(x + 4, y - 1, 2, 5, LEAF);
    }

    fn table(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.r(x - 1, y - 1, w + 2, h + 10, INK);
        self.r(x, y, w, h, 0x8a5a3c);
        self.r(x + 2, y + 1, w - 4, 2, 0xa8714d);
        self.r(x, y + h, w, 8, 0x5f3b2a);
    }

    fn paper(&mut self, x: i32, y: i32) {
        self.r(x, y, 7, 5, WHITE);
        self.r(x + 1, y + 1, 4, 1, 0x8a8494);
        self.r(x + 1, y + 3, 5, 1, 0x8a8494);
    }

    fn report(&mut self, x: i32, y: i32) {
        self.r(x - 1, y - 1, 10, 12, INK);
        self.r(x, y, 8, 10, WHITE);
        self.r(x + 1, y + 2, 5, 1, RED);
        self.r(x + 1, y + 4, 6, 1, 0x8a8494);
        self.r(x + 1, y + 6, 4, 1, 0x8a8494);
    }

    fn cup(&mut self, x: i32, y: i32) {
        self.r(x, y, 4, 4, WHITE);
        self.r(x + 1, y, 2, 1, 0x5f3b2a);
    }

    fn laptop(&mut self, x: i32, y: i32) {
        self.r(x, y, 11, 7, INK);
        self.r(x + 1, y + 1, 9, 5, 0xb9c4c8);
        self.r(x + 5, y + 3, 1, 1, 0xffffff);
    }

    fn desk(&mut self, x: i32, y: i32, on: bool) {
        self.r(x - 1, y - 1, 38, 17, INK);
        self.r(x, y, 36, 9, 0xb98a5c);
        self.r(x, y + 9, 36, 6, 0x8a5a3c);
        self.r(x + 2, y - 5, 14, 10, INK);
        self.r(x + 3, y - 4, 12, 8, if on { 0x25423f } else { 0x4b4a58 });
        if on {
            self.r(x + 4, y - 3, 7, 1, LEAF);
            self.r(x + 4, y - 1, 9, 1, LEAF);
            self.r(x + 4, y + 1, 5, 1, GOLD);
        }
        self.r(x + 22, y + 2, 9, 4, 0xe6dcc4);
        self.cup(x + 31, y + 1);
    }

    fn chair(&mut self, x: i32, y: i32) {
        self.r(x - 1, y, 18, 12, INK);
        self.r(x, y + 1, 16, 10, 0x5a4a6a);
        self.r(x + 2, y + 3, 12, 5, 0x6d5b80);
        self.r(x + 7, y + 12, 2, 4, INK);
    }

    fn shelf(&mut self, x: i32, y: i32, w: i32) {
        const BOOKS: [u32; 5] = [RED, GOLD, 0x4fb395, 0x6f93c4, 0xe6dcc4];
        self.r(x - 1, y - 1, w + 2, 30, INK);
        self.r(x, y, w, 28, 0x7a5038);
        for row in 0..3 {
            self.r(x + 2, y + 2 + row * 9, w - 4, 7, 0x3d2a24);
            for i in (0..w - 6).step_by(3) {
                let book = BOOKS[((i + row * 2) % 5) as usize];
                self.r(x + 3 + i, y + 3 + row * 9 + i % 2, 2, 6 - i % 2, book);
            }
        }
    }

    fn sofa(&mut self, x: i32, y: i32, w: i32) {
        self.r(x - 1, y - 1, w + 2, 22, INK);
        self.r(x, y, w, 20, 0xb8584c);
        let half = (w - 6) / 2;
        self.r(x + 2, y + 2, half, 11, 0xd07a6a);
        self.r(x + 4 + half, y + 2, half, 11, 0xd07a6a);
        self.r(x, y + 16, w, 4, 0x93403a);
    }

    fn boss_desk(&mut self, x: i32, y: i32) {
        self.r(x - 1, y - 1, 66, 26, INK);
        self.r(x, y, 64, 12, 0x8a5a3c);
        self.r(x + 2, y + 1, 60, 2, 0xa8714d);
        self.r(x, y + 12, 64, 12, 0x5f3b2a);
        self.r(x + 26, y + 15, 12, 6, 0x7a5038);
        self.paper(x + 6, y + 4);
        self.paper(x + 9, y + 2);
        self.r(x + 48, y + 3, 11, 6, RED);
        self.r(x + 49, y + 4, 9, 2, 0xe0705e);
        self.cup(x + 38, y + 3);
    }

    fn rug(&mut self, x: i32, y: i32, w: i32, h: i32, edge: u32, fill: u32) {
        self.r(x, y, w, h, edge);
        self.r(x + 2, y + 2, w - 4, h - 4, fill);
    }

    /// 가로로 놓인 허리 높이 칸막이.
    fn low_wall(&mut self, x: i32, y: i32, w: i32) {
        self.r(x, y, w, 8, 0x6b8c90);
        self.r(x, y, w, 2, 0xa5bfbd);
        self.r(x, y + 8, w, 1, 0x4d5f5c);
    }

    fn side_wall(&mut self, x: i32, y: i32, h: i32) {
        self.r(x, y, 4, h, 0xa5bfbd);
        self.r(x + 3, y, 1, h, 0x6b8c90);
        self.r(x, y + h, 4, 6, 0x6b8c90);
    }

    fn coffee_table(&mut self, x: i32, y: i32, w: i32) {
        self.r(x - 1, y - 1, w + 2, 15, INK);
        self.r(x, y, w, 10, 0xb98a5c);
    }

    fn meeting_room(&mut self, people: &[Person]) {
        const FRAME: u32 = 0x7f9c98;
        self.r(370, 42, 105, 112, 0xa9bab4);
        for i in 0..11 {
            self.r(370, 52 + i * 10, 105, 1, 0x9cafa9);
        }
        self.board(402, 8);
        for p in people {
            let Place::Meet(n) = p.place else { continue };
            let pose = Pose {
                sit: true,
                raise: p.calls,
                talk: p.talks,
            };
            let (x, y) = CHAIRS[n];
            self.person(x, y, &LOOKS[p.look % LOOKS.len()], false, pose);
        }
        self.table(384, 82, 78, 14);
        self.paper(394, 85);
        self.laptop(414, 86);
        self.cup(430, 85);
        self.paper(444, 87);
        self.chair(397, 107);
        self.chair(431, 107);
        let glass = color(0xdfeeea);
        self.paint(370, 142, 72, 12, |p| p.lerp_to_gamma(glass, 0.35));
        self.r(368, 36, 2, 120, FRAME);
        self.r(368, 141, 74, 1, FRAME);
        self.r(368, 154, 74, 2, FRAME);
        for x in [392, 417] {
            self.r(x, 141, 1, 13, FRAME);
        }
        self.r(441, 141, 2, 15, FRAME);
        self.r(475, 36, 2, 120, FRAME);
    }

    fn lounge(&mut self) {
        self.rug(262, 212, 98, 156, 0x7f9f97, 0x8dada4);
        self.r(269, 231, 64, 21, INK);
        self.r(270, 232, 62, 10, 0xe6dcc4);
        self.r(270, 242, 62, 9, 0x8a5a3c);
        self.r(274, 224, 14, 14, INK);
        self.r(275, 225, 12, 12, 0x5b5678);
        self.r(277, 227, 5, 3, GOLD);
        for x in [294, 302, 310] {
            self.cup(x, 233);
        }
        self.r(339, 224, 16, 28, INK);
        self.r(340, 225, 14, 26, 0xd8e4e4);
        self.r(342, 227, 10, 9, 0x6f93c4);
        self.sofa(281, 296, 60);
        self.coffee_table(295, 327, 32);
        self.cup(302, 329);
        self.cup(315, 330);
        self.plant(268, 344);
    }

    /// 창이 원래 그림보다 넓을 때 오른쪽을 채움.
    fn beyond(&mut self, w: i32) {
        for x in (490..w).step_by(88) {
            self.window(x, 9);
            self.window(x + 44, 9);
        }
        for x in (496..w).step_by(88) {
            self.plant(x, 66);
            self.sofa(x + 20, 72, 46);
            self.coffee_table(x + 27, 104, 32);
            self.paper(x + 34, 106);
            self.low_wall(x - 12, 158, 76);
        }
        for x in (476..w).step_by(50) {
            self.shelf(x, 232, 42);
            self.shelf(x, 276, 42);
        }
    }

    fn office(&mut self, w: i32, h: i32, people: &[Person]) {
        const PATH: u32 = 0xd9b27c;
        self.wall(w, 42);
        self.floor(42, w, h - 42);
        self.r(0, 176, w, 22, PATH);
        self.r(118, 62, 24, 184, PATH);
        for x in [24, 68, 158, 202, 276, 320] {
            self.window(x, 9);
        }
        self.r(123, 8, 14, 14, INK);
        self.r(124, 9, 12, 12, WHITE);
        self.r(129, 11, 1, 5, INK);
        self.r(129, 15, 4, 1, RED);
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
                self.person(x + 10, y - 15, &LOOKS[p.look % LOOKS.len()], false, pose);
            }
            self.desk(x, y, people.iter().any(|p| p.desk == n));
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
        self.rug(62, 246, 136, 104, 0x94544a, 0xa5655a);
        self.shelf(16, 232, 38);
        self.plant(20, 336);
        self.plant(232, 336);
        let sit = Pose {
            sit: true,
            ..Pose::default()
        };
        self.person(BOSS.0, BOSS.1, &ME, true, sit);
        self.boss_desk(98, 282);
        if let Some(p) = people.iter().find(|p| p.place == Place::Report) {
            let talk = Pose {
                talk: true,
                ..Pose::default()
            };
            let (x, y) = REPORT;
            self.person(x, y, &LOOKS[p.look % LOOKS.len()], false, talk);
            self.report(x + 13, y + 13);
        }
        self.sofa(206, 262, 38);
        self.coffee_table(214, 293, 22);
        self.cup(223, 294);

        // 쉬는 곳
        self.lounge();
        for p in people {
            let Place::Rest(n) = p.place else { continue };
            let (x, y, sit) = RESTS[n];
            let pose = Pose {
                sit,
                ..Pose::default()
            };
            self.person(x, y, &LOOKS[p.look % LOOKS.len()], false, pose);
            if sit {
                self.r(x, y + 20, 16, 2, 0x93403a);
            }
        }
        self.side_wall(364, 206, 152);

        // 자료실
        for x in [376, 426] {
            self.shelf(x, 232, 42);
            self.shelf(x, 276, 42);
        }
        self.table(392, 328, 60, 12);
        self.laptop(416, 330);
        self.paper(400, 331);
        self.paper(434, 332);
        self.plant(456, 342);
    }
}

pub fn office(s: &Scene) -> ColorImage {
    let (w, h) = s.size;
    let mut c = Canvas::new(w, h, Color32::BLACK);
    c.at.1 = -s.cut;
    c.office(w, h + s.cut, &s.people);
    if s.dark {
        for p in &mut c.px {
            *p = p.lerp_to_gamma(Color32::from_rgb(0x16, 0x21, 0x1f), 0.6);
        }
    }
    c.image()
}

/// 회의실 안. 직원들과 나. `talks`는 말하는 직원.
pub fn meeting(w: i32, looks: &[usize], talks: Option<usize>) -> ColorImage {
    let mut c = Canvas::new(w, MEETING, Color32::BLACK);
    c.wall(w, 22);
    c.r(0, 22, w, MEETING - 22, 0x8fa3a0);
    c.board(8, 3);
    // 칠판을 가리지 않되, 여럿이면 모두 보이게 당김
    let left = (w - 22 * (looks.len() as i32 + 1) - 6).min(76);
    for (n, look) in looks.iter().enumerate() {
        let pose = Pose {
            sit: true,
            talk: talks == Some(n),
            raise: false,
        };
        let x = left + 22 * n as i32;
        c.person(x, 8, &LOOKS[look % LOOKS.len()], false, pose);
    }
    let sit = Pose {
        sit: true,
        ..Pose::default()
    };
    let me = left + 22 * looks.len() as i32;
    c.person(me, 8, &ME, true, sit);
    c.table(left - 8, 27, me - left + 32, 9);
    c.paper(left + 4, 29);
    c.laptop(left + 26, 28);
    c.image()
}

/// 회의실 안 그림의 높이.
pub const MEETING: i32 = 41;

/// 서류를 들고 앞에 선 직원의 크기.
pub const VISITOR: (i32, i32) = (24, 25);

pub fn visitor(look: usize) -> ColorImage {
    let mut c = Canvas::new(VISITOR.0, VISITOR.1, Color32::TRANSPARENT);
    c.at.1 = 3;
    let talk = Pose {
        talk: true,
        ..Pose::default()
    };
    c.person(0, 0, &LOOKS[look % LOOKS.len()], false, talk);
    c.report(14, 11);
    c.image()
}

/// 얼굴 사진. 18×17칸.
pub fn face(look: usize) -> ColorImage {
    let mut c = Canvas::new(18, 17, color(0x9db5ae));
    c.at = (1, 3);
    let look = &LOOKS[look % LOOKS.len()];
    c.person(0, 0, look, false, Pose::default());
    c.image()
}

#[cfg(test)]
mod tests;
