//! 테마. 색과 그림만 바꾸고 자리와 크기는 바꾸지 않음. 파일의 꼴은 `themes/GUIDE.md`.
//!
//! 틀린 값은 하나씩 기본 테마의 것으로 바꾸고 까닭을 `notes`에 남김. 틀린 파일 때문에 앱이 멈추지 않음.

use serde_json::{Map, Value, json};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::SystemTime,
};
use uuid::Uuid;

pub type Rgb = [u8; 3];

/// 바꾸지 않은 것이 따르는 테마.
pub const BASE: &str = "base";
/// 앱에 들어 있는 테마. 첫 번째가 기본 테마.
const BUILT_IN: [(&str, &str); 4] = [
    (BASE, include_str!("themes/base.json")),
    ("forest", include_str!("themes/forest.json")),
    ("space", include_str!("themes/space.json")),
    ("hanok", include_str!("themes/hanok.json")),
];
/// 사람과 도구가 읽는 설명. 이름과 크기의 표는 `guide`가 붙임.
const GUIDE: &str = include_str!("themes/GUIDE.md");
/// 테마 폴더 안의 파일 이름.
pub const FILE: &str = "theme.json";

// ---------------------------------------------------------------- 정해진 것: 색 자리

macro_rules! slots {
    ($($id:ident $name:literal $label:literal,)*) => {
        /// 화면의 색 자리. 무슨 색인지는 테마가 정함.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Slot { $($id,)* }
        /// 파일에 적는 이름과 사람에게 보이는 이름.
        pub const SLOTS: [(Slot, &str, &str); [$($name),*].len()] =
            [$((Slot::$id, $name, $label),)*];
    };
}

slots! {
    Ink "ink" "글자와 테두리",
    Paper "paper" "종이",
    Card "card" "밝은 칸",
    Shade "shade" "종이의 그늘",
    Edge "edge" "가는 줄",
    Muted "muted" "덜 중요한 글",
    Sand "sand" "고른 것, 새 소식",
    Mine "mine" "내 말, 잘된 것",
    Removed "removed" "지운 줄",
    Stone "stone" "쉬는 것",
    Gold "gold" "강조",
    Yellow "yellow" "지금 층, 표시",
    Green "green" "허용, 앞으로 가기",
    Red "red" "거절, 경고",
    Night "night" "맨 위 띠",
    Teal "teal" "층 띠",
    Bright "bright" "띠 위의 글",
    Mist "mist" "띠 위의 덜 중요한 글",
    Away "away" "퇴근한 직원의 이름표",
    Wood "wood" "결재함의 책상",
    Brick "brick" "도구 표시 1",
    Blue "blue" "도구 표시 2",
}

/// 글자, 바탕, 지켜야 할 대비. 3은 크고 굵은 글이나 그림에만 씀.
/// 앞에서부터 고침. 뒤의 것을 고쳐도 앞의 것이 다시 틀어지지 않는 차례임.
const PAIRS: [(Slot, Slot, f32); 25] = {
    use Slot::*;
    [
        (Ink, Paper, 7.0),
        (Ink, Card, 7.0),
        (Ink, Shade, 5.5),
        (Ink, Sand, 5.5),
        (Ink, Mine, 5.5),
        (Ink, Removed, 5.5),
        (Ink, Stone, 5.5),
        (Ink, Gold, 4.5),
        (Muted, Paper, 4.5),
        (Muted, Card, 4.5),
        (Muted, Shade, 4.0),
        (Muted, Sand, 4.0),
        (Red, Card, 4.5),
        (Red, Paper, 4.0),
        (Red, Sand, 3.3),
        (Green, Card, 4.5),
        (Yellow, Card, 3.0),
        (Brick, Card, 3.0),
        (Blue, Card, 3.0),
        (Bright, Night, 7.0),
        (Bright, Teal, 4.5),
        (Mist, Night, 4.5),
        (Mist, Teal, 3.5),
        (Away, Ink, 4.5),
        (Edge, Paper, 1.3),
    ]
};

// ---------------------------------------------------------------- 정해진 것: 사무실의 색

/// 사무실 그림에 쓰는 색의 이름과 뜻.
pub const OFFICE: [(&str, &str); 56] = [
    ("ink", "모든 그림의 테두리"),
    ("white", "종이, 컵, 칠판"),
    ("cream", "창틀, 조리대, 키보드"),
    ("red", "빨간 소품"),
    ("red_light", "빨간 소품의 밝은 면"),
    ("gold", "노란 소품"),
    ("mint", "청록 소품"),
    ("green", "초록 소품"),
    ("blue", "파란 소품"),
    ("blue_light", "밝은 파란 소품"),
    ("slate", "창밖의 건물, 기계"),
    ("gray", "종이 위의 글"),
    ("gray_light", "칠판의 흐린 표시"),
    ("metal", "칠판의 틀"),
    ("steel", "냉장고"),
    ("steel_dark", "노트북"),
    ("floor", "바닥"),
    ("floor_line", "바닥의 줄"),
    ("floor_grain", "바닥의 무늬"),
    ("path", "복도"),
    ("wall", "벽"),
    ("wall_light", "벽의 위쪽"),
    ("wall_dark", "벽의 아래쪽"),
    ("sky", "창밖 하늘의 위쪽"),
    ("sky_low", "창밖 하늘의 아래쪽"),
    ("light", "창밖의 불빛"),
    ("divider", "낮은 칸막이"),
    ("divider_light", "낮은 칸막이의 윗면"),
    ("divider_dark", "낮은 칸막이의 그늘"),
    ("desk", "책상의 윗면"),
    ("wood", "책상의 앞면, 탁자의 윗면"),
    ("wood_light", "탁자의 밝은 줄"),
    ("wood_dark", "탁자의 앞면"),
    ("shelf", "책장"),
    ("shelf_dark", "책장의 안쪽"),
    ("chair", "의자"),
    ("chair_light", "의자의 밝은 면"),
    ("sofa", "소파"),
    ("sofa_light", "소파의 방석"),
    ("sofa_dark", "소파의 그늘"),
    ("pot", "화분"),
    ("leaf", "잎"),
    ("leaf_light", "밝은 잎, 화면의 글"),
    ("leaf_dark", "짙은 잎"),
    ("screen_on", "켜진 화면"),
    ("screen_off", "꺼진 화면"),
    ("rug", "내 자리의 양탄자"),
    ("rug_edge", "내 자리 양탄자의 테두리"),
    ("lounge", "쉬는 곳의 양탄자"),
    ("lounge_edge", "쉬는 곳 양탄자의 테두리"),
    ("meeting", "회의실 바닥"),
    ("meeting_line", "회의실 바닥의 줄"),
    ("meeting_dark", "회의실 그림의 바닥"),
    ("glass_frame", "회의실 유리의 틀"),
    ("glass", "회의실의 유리"),
    ("portrait", "얼굴 사진의 바탕"),
];
/// 불을 끈 사무실에 덮는 색.
pub const DARK: Rgb = [0x16, 0x21, 0x1f];

// ---------------------------------------------------------------- 정해진 것: 그림

pub struct Spec {
    pub part: Part,
    pub name: &'static str,
    pub about: &'static str,
    pub size: (i32, i32),
}

macro_rules! parts {
    ($($id:ident $name:literal $w:literal $h:literal $about:literal,)*) => {
        /// 바꿀 수 있는 그림. 크기와 놓이는 자리는 정해져 있음.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Part { $($id,)* }
        pub const PARTS: [Spec; [$($name),*].len()] = [$(Spec {
            part: Part::$id,
            name: $name,
            about: $about,
            size: ($w, $h),
        },)*];
    };
}

parts! {
    Floor "floor" 28 16 "바닥 무늬. 사방으로 이어 붙임",
    Path "path" 24 22 "복도 무늬. 사방으로 이어 붙임",
    Wall "wall" 88 42 "벽 무늬. 옆으로 이어 붙임. 회의실 그림에서는 위 3줄 아래의 20줄을 뺌",
    Window "window" 38 22 "벽의 창문",
    Clock "clock" 14 14 "벽시계",
    Board "board" 62 23 "회의실의 칠판",
    Desk "desk" 38 24 "직원이 일하는 책상. 위 3줄은 비워 두어도 됨",
    DeskOff "desk_off" 38 24 "빈 책상",
    BossDesk "boss_desk" 66 30 "내 책상. 위 4줄은 비워 두어도 됨",
    Chair "chair" 18 16 "회의실 의자의 뒷모습",
    MeetingTable "meeting_table" 80 24 "회의실 탁자",
    CouncilTable "council_table" 122 19 "회의실 그림의 탁자. 사람 수에 맞춰 50칸부터 66칸을 줄임",
    ReadingTable "reading_table" 62 22 "자료실 탁자",
    CoffeeTable "coffee_table" 34 15 "소파 앞 탁자. 가운데를 줄여 씀",
    Shelf "shelf" 44 34 "책장. 위 4줄은 비워 두어도 됨",
    Sofa "sofa" 62 26 "소파. 두 방석의 가운데를 줄여 씀. 위 4줄은 비워 두어도 됨",
    Counter "counter" 64 28 "쉬는 곳의 조리대와 커피 기계",
    Fridge "fridge" 16 28 "냉장고",
    Plant "plant" 16 26 "화분. 위 7줄은 비워 두어도 됨",
    LowWall "low_wall" 96 9 "가로 칸막이. 가운데를 줄여 씀",
    SideWall "side_wall" 4 158 "세로 칸막이. 가운데를 줄여 씀",
    MeetingFloor "meeting_floor" 105 112 "회의실 바닥",
    BossRug "boss_rug" 136 104 "내 자리의 양탄자",
    LoungeRug "lounge_rug" 98 156 "쉬는 곳의 양탄자",
    Paper "paper" 7 5 "탁자 위의 종이",
    Cup "cup" 4 4 "컵",
    Report "report" 10 12 "직원이 들고 오는 보고서",
    Hat1 "hat1" 18 14 "머리에 쓰는 것 1. 얼굴은 4~13칸, 9~14줄",
    Hat2 "hat2" 18 14 "머리에 쓰는 것 2",
    Hat3 "hat3" 18 14 "머리에 쓰는 것 3",
    Hat4 "hat4" 18 14 "머리에 쓰는 것 4",
    Coat1 "coat1" 16 8 "옷 위에 덧입는 것 1",
    Coat2 "coat2" 16 8 "옷 위에 덧입는 것 2",
    Coat3 "coat3" 16 8 "옷 위에 덧입는 것 3",
    Coat4 "coat4" 16 8 "옷 위에 덧입는 것 4",
    Corner "corner" 8 8 "종이 칸 왼쪽 위 모서리의 장식. 나머지 모서리에는 뒤집어 씀",
}

pub const HATS: [Part; 4] = [Part::Hat1, Part::Hat2, Part::Hat3, Part::Hat4];
pub const COATS: [Part; 4] = [Part::Coat1, Part::Coat2, Part::Coat3, Part::Coat4];

/// 그림 한 칸.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dot {
    #[default]
    Clear,
    Color(Rgb),
    /// 입은 사람의 색.
    Hair,
    Skin,
    Shirt,
    Shade,
    Pants,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Art {
    pub size: (i32, i32),
    /// 왼쪽 위부터 한 줄씩.
    pub px: Vec<Dot>,
}

impl Art {
    fn new(size: (i32, i32)) -> Self {
        let px = vec![Dot::Clear; (size.0 * size.1) as usize];
        Self { size, px }
    }

    pub fn is_empty(&self) -> bool {
        self.px.iter().all(|d| *d == Dot::Clear)
    }

    fn fill(&mut self, [x, y, w, h]: [i32; 4], dot: Dot) {
        for row in y.max(0)..y.saturating_add(h).min(self.size.1) {
            for col in x.max(0)..x.saturating_add(w).min(self.size.0) {
                self.px[(row * self.size.0 + col) as usize] = dot;
            }
        }
    }
}

// ---------------------------------------------------------------- 정해진 것: 사람

/// 사람의 모습 수. 채용한 차례로 하나씩 씀.
pub const LOOKS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hair {
    Side,
    Long,
    Curly,
    Bun,
}

const HAIRS: [(&str, Hair); 4] = [
    ("side", Hair::Side),
    ("long", Hair::Long),
    ("curly", Hair::Curly),
    ("bun", Hair::Bun),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    pub hair: Rgb,
    pub skin: Rgb,
    pub shirt: Rgb,
    pub shade: Rgb,
    pub pants: Rgb,
    pub style: Hair,
    /// `HATS`와 `COATS`의 차례.
    pub hat: Option<usize>,
    pub coat: Option<usize>,
}

const NOBODY: Look = Look {
    hair: [0; 3],
    skin: [0; 3],
    shirt: [0; 3],
    shade: [0; 3],
    pants: [0; 3],
    style: Hair::Side,
    hat: None,
    coat: None,
};

// ---------------------------------------------------------------- 테마 하나

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub about: String,
    pub built_in: bool,
    /// 기본값으로 바꾼 것과 그 까닭.
    pub notes: Vec<String>,
    /// 고치기 전으로 돌아갈 수 있는지.
    pub can_undo: bool,
    screen: [Rgb; SLOTS.len()],
    office: BTreeMap<String, Rgb>,
    pub looks: Vec<Look>,
    pub me: Look,
    art: Vec<Art>,
}

/// 이름으로 그림 파일을 찾음. 파일이 없으면 None.
type Pictures<'a> = &'a dyn Fn(&Spec) -> Option<Result<Art, String>>;

/// 까닭이 이보다 많으면 나머지는 수만 알림.
const MOST_NOTES: usize = 12;
const MOST_BOXES: usize = 4000;

/// 기본 테마의 값만 든 테마.
fn blank(id: &str) -> Theme {
    let mut t = Theme {
        id: id.into(),
        name: String::new(),
        about: String::new(),
        built_in: false,
        notes: vec![],
        can_undo: false,
        screen: [[0; 3]; SLOTS.len()],
        office: BTreeMap::new(),
        looks: vec![NOBODY; LOOKS],
        me: NOBODY,
        art: PARTS.iter().map(|p| Art::new(p.size)).collect(),
    };
    let base = serde_json::from_str(BUILT_IN[0].1).expect("앱에 든 기본 테마");
    t.apply(&base, &base, &|_| None);
    t
}

/// 기본 테마.
pub fn base() -> Arc<Theme> {
    static BASE_THEME: OnceLock<Arc<Theme>> = OnceLock::new();
    let first = || Arc::new(built_in().swap_remove(0));
    BASE_THEME.get_or_init(first).clone()
}

/// 앱에 들어 있는 테마들. 첫 번째가 기본 테마.
fn built_in() -> Vec<Theme> {
    let all = BUILT_IN.iter().map(|(id, text)| {
        let mut t = blank(id);
        t.fill(text, &|_| None).expect("앱에 든 테마");
        t.built_in = true;
        t
    });
    all.collect()
}

impl Theme {
    pub fn screen(&self, s: Slot) -> Rgb {
        self.screen[s as usize]
    }

    /// `OFFICE`에 있는 이름만 부름.
    pub fn office(&self, name: &str) -> Rgb {
        self.office.get(name).copied().unwrap_or_default()
    }

    pub fn art(&self, p: Part) -> &Art {
        &self.art[p as usize]
    }

    /// 파일의 내용을 기본 테마 위에 덮음. 읽을 수 없는 파일이면 아무것도 바꾸지 않음.
    fn fill(&mut self, text: &str, pictures: Pictures) -> Result<(), String> {
        let v: Value = serde_json::from_str(text)
            .map_err(|e| format!("theme.json의 {}번째 줄을 읽을 수 없어요", e.line()))?;
        if !v.is_object() {
            return Err("theme.json이 { 로 시작하지 않아요".into());
        }
        let base = serde_json::from_str(BUILT_IN[0].1).expect("앱에 든 기본 테마");
        self.apply(&base, &v, pictures);
        Ok(())
    }

    fn apply(&mut self, base: &Value, v: &Value, pictures: Pictures) {
        let mut notes = Notes::default();
        let known = ["name", "about", "screen", "office", "people", "me", "art"];
        notes.unknown("", v, &known);
        let words = |key: &str, most: usize| {
            let text = v.get(key).and_then(Value::as_str).unwrap_or_default();
            let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
            line.chars().take(most).collect::<String>()
        };
        (self.name, self.about) = (words("name", 24), words("about", 80));

        let names: Vec<_> = SLOTS.iter().map(|(_, n, _)| *n).collect();
        notes.unknown("screen", &v["screen"], &names);
        for (slot, name, _) in SLOTS {
            if let Some(c) = notes.color("screen", name, &v["screen"][name]) {
                self.screen[slot as usize] = c;
            }
        }
        self.correct(&mut notes);

        let names: Vec<_> = OFFICE.iter().map(|(n, _)| *n).collect();
        notes.unknown("office", &v["office"], &names);
        for (name, _) in OFFICE {
            if let Some(c) = notes.color("office", name, &v["office"][name]) {
                self.office.insert(name.into(), c);
            }
        }

        match &v["people"] {
            Value::Null => {}
            Value::Array(all) if !all.is_empty() => {
                // 열둘보다 적게 적으면 되풀이함
                for (n, look) in self.looks.iter_mut().enumerate() {
                    let at = n % all.len();
                    let quiet = &mut Notes::default();
                    let notes = if n < all.len() { &mut notes } else { quiet };
                    person(look, &all[at], &format!("people의 {}번째", at + 1), notes);
                }
            }
            _ => notes.add("people이 [ ] 목록이 아니어서 기본 테마의 사람을 써요".into()),
        }
        person(&mut self.me, &v["me"], "me", &mut notes);

        let names: Vec<_> = PARTS.iter().map(|p| p.name).collect();
        notes.unknown("art", &v["art"], &names);
        for p in &PARTS {
            // 기본 그림도 이 테마의 색으로 칠함
            let own = match pictures(p) {
                Some(a) => Some(a),
                None if v["art"][p.name].is_null() => None,
                None => Some(self.draw(p, &v["art"][p.name])),
            };
            let art = match own {
                Some(Ok(a)) => a,
                own => {
                    if let Some(Err(why)) = own {
                        let name = p.name;
                        notes.add(format!("그림 {name}: {why}. 기본 그림을 써요"));
                    }
                    let same = self.draw(p, &base["art"][p.name]);
                    same.unwrap_or_else(|_| Art::new(p.size))
                }
            };
            self.art[p.part as usize] = art;
        }
        self.notes = notes.done();
    }

    /// `["색", x, y, w, h]`를 차례로 칠함.
    fn draw(&self, p: &Spec, v: &Value) -> Result<Art, String> {
        let mut art = Art::new(p.size);
        let Some(all) = v.as_array() else {
            let none = v.is_null().then_some(art);
            return none.ok_or_else(|| "[ ] 목록이 아니에요".into());
        };
        if all.len() > MOST_BOXES {
            return Err(format!("네모가 {MOST_BOXES}개를 넘어요"));
        }
        for (n, b) in all.iter().enumerate() {
            let n = n + 1;
            let wrong = || format!("{n}번째 네모가 [\"색\", x, y, 너비, 높이] 꼴이 아니에요");
            let b = b.as_array().filter(|b| b.len() == 5).ok_or_else(wrong)?;
            let name = b[0].as_str().ok_or_else(wrong)?;
            let dot = self
                .dot(name)
                .ok_or_else(|| format!("{n}번째 네모의 색 {name:?}를 모르겠어요"))?;
            let mut r = [0; 4];
            for (r, v) in r.iter_mut().zip(&b[1..]) {
                let v = v.as_f64().ok_or_else(wrong)?;
                // 그림 밖은 어차피 그리지 않음
                *r = v.round().clamp(-10_000.0, 10_000.0) as i32;
            }
            art.fill(r, dot);
        }
        Ok(art)
    }

    fn dot(&self, name: &str) -> Option<Dot> {
        Some(match name {
            "clear" => Dot::Clear,
            "hair" => Dot::Hair,
            "skin" => Dot::Skin,
            "shirt" => Dot::Shirt,
            "shirt_dark" => Dot::Shade,
            "pants" => Dot::Pants,
            _ => {
                let named = self.office.get(name).copied();
                Dot::Color(named.or_else(|| parse(name))?)
            }
        })
    }

    /// 글이 읽히지 않거나 허용과 거절을 가릴 수 없으면 색을 고침.
    fn correct(&mut self, notes: &mut Notes) {
        let mut colors = self.screen;
        settle(&mut colors);
        let base = base_screen();
        for (slot, name, label) in SLOTS {
            let n = slot as usize;
            if colors[n] == self.screen[n] || self.screen == base {
                continue;
            }
            let (was, now) = (hex(self.screen[n]), hex(colors[n]));
            let why = match slot {
                Slot::Green if !is_green(self.screen[n]) => "허용 버튼은 늘 초록이어야 해서",
                Slot::Red if !is_red(self.screen[n]) => "거절과 경고는 늘 빨강이어야 해서",
                _ => "글이 잘 읽히게",
            };
            notes.add(format!(
                "{why} {name}({label}) 색을 {was}에서 {now}로 고쳤어요"
            ));
        }
        self.screen = colors;
    }
}

fn person(look: &mut Look, v: &Value, at: &str, notes: &mut Notes) {
    if v.is_null() {
        return;
    }
    if !v.is_object() {
        notes.add(format!(
            "{at} 사람이 {{ }} 꼴이 아니어서 기본 테마의 사람을 써요"
        ));
        return;
    }
    let known = [
        "hair",
        "skin",
        "shirt",
        "shirt_dark",
        "pants",
        "style",
        "hat",
        "coat",
    ];
    notes.unknown(at, v, &known);
    for (name, to) in [
        ("hair", &mut look.hair),
        ("skin", &mut look.skin),
        ("shirt", &mut look.shirt),
        ("shirt_dark", &mut look.shade),
        ("pants", &mut look.pants),
    ] {
        if let Some(c) = notes.color(at, name, &v[name]) {
            *to = c;
        }
    }
    // 옷의 색만 적으면 그늘은 앱이 만듦
    if v["shirt_dark"].is_null() && v["shirt"].is_string() {
        look.shade = mix(look.shirt, [0; 3], 0.22);
    }
    if let Some(s) = v["style"].as_str() {
        match HAIRS.iter().find(|(n, _)| *n == s) {
            Some((_, h)) => look.style = *h,
            None => notes.add(format!("{at} 사람의 머리 모양 {s:?}를 모르겠어요")),
        }
    }
    for (name, to) in [("hat", &mut look.hat), ("coat", &mut look.coat)] {
        match &v[name] {
            Value::Null => {}
            n => match n.as_u64() {
                Some(0) => *to = None,
                Some(n @ 1..=4) => *to = Some(n as usize - 1),
                _ => notes.add(format!("{at} 사람의 {name}은 0부터 4까지예요")),
            },
        }
    }
}

#[derive(Default)]
struct Notes {
    all: Vec<String>,
    more: usize,
}

impl Notes {
    fn add(&mut self, text: String) {
        if self.all.len() < MOST_NOTES {
            self.all.push(text);
        } else {
            self.more += 1;
        }
    }

    fn done(mut self) -> Vec<String> {
        if self.more > 0 {
            self.all
                .push(format!("이 밖에 {}곳이 더 있어요", self.more));
        }
        self.all
    }

    /// 적지 않았으면 None. 틀렸으면 까닭을 남기고 None.
    fn color(&mut self, at: &str, name: &str, v: &Value) -> Option<Rgb> {
        if v.is_null() {
            return None;
        }
        let c = v.as_str().and_then(parse);
        if c.is_none() {
            let v: String = v.to_string().chars().take(30).collect();
            self.add(format!(
                "{at}의 {name} 값 {v}은(는) #rrggbb 꼴이 아니어서 기본 색을 써요"
            ));
        }
        c
    }

    fn unknown(&mut self, at: &str, v: &Value, known: &[&str]) {
        match v {
            Value::Null => {}
            Value::Object(m) => {
                for k in m.keys().filter(|k| !known.contains(&k.as_str())) {
                    let k: String = k.chars().take(30).collect();
                    let at = if at.is_empty() { "theme.json" } else { at };
                    self.add(format!("{at}에 적힌 {k:?}는 모르는 이름이라 쓰지 않아요"));
                }
            }
            _ => self.add(format!("{at}이 {{ }} 꼴이 아니어서 쓰지 않아요")),
        }
    }
}

// ---------------------------------------------------------------- 색

pub fn parse(s: &str) -> Option<Rgb> {
    let d = s.strip_prefix('#')?;
    if d.len() != 6 || !d.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(d, 16).ok()?;
    let [_, r, g, b] = n.to_be_bytes();
    Some([r, g, b])
}

pub fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| {
        let (a, b) = (f32::from(a[i]), f32::from(b[i]));
        (a + (b - a) * t).round() as u8
    })
}

/// WCAG의 밝기.
fn light(c: Rgb) -> f32 {
    let [r, g, b] = c.map(|v| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// WCAG의 대비. 1부터 21까지.
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// 색상(0~360), 채도(0~1), 밝기(0~1).
pub fn hsv([r, g, b]: Rgb) -> (f32, f32, f32) {
    let [r, g, b] = [r, g, b].map(|v| f32::from(v) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let hue = match () {
        () if d == 0.0 => 0.0,
        () if max == r => 60.0 * ((g - b) / d).rem_euclid(6.0),
        () if max == g => 60.0 * ((b - r) / d + 2.0),
        () => 60.0 * ((r - g) / d + 4.0),
    };
    (hue, if max == 0.0 { 0.0 } else { d / max }, max)
}

pub fn from_hsv(h: f32, s: f32, v: f32) -> Rgb {
    [5.0, 3.0, 1.0].map(|n: f32| {
        let k = (n + h / 60.0).rem_euclid(6.0);
        let c = v - v * s * k.min(4.0 - k).clamp(0.0, 1.0);
        (c * 255.0).round() as u8
    })
}

fn is_green(c: Rgb) -> bool {
    let (h, s, _) = hsv(c);
    (85.0..=175.0).contains(&h) && s >= 0.2
}

fn is_red(c: Rgb) -> bool {
    let (h, s, _) = hsv(c);
    !(20.0..=340.0).contains(&h) && s >= 0.2
}

/// `ok`가 될 때까지 `to`에 가깝게 함. `to`는 늘 `ok`여야 함.
fn toward(c: Rgb, to: Rgb, ok: impl Fn(Rgb) -> bool) -> Rgb {
    let steps = (0..20).map(|n| mix(c, to, n as f32 / 20.0));
    steps.into_iter().find(|c| ok(*c)).unwrap_or(to)
}

/// 바탕에서 가장 먼 검정이나 하양.
fn pole(bg: Rgb) -> Rgb {
    let (black, white) = ([0; 3], [255; 3]);
    if contrast(black, bg) >= contrast(white, bg) {
        black
    } else {
        white
    }
}

/// 글자를 고치고, 그래도 안 되면 바탕을 고침.
fn readable(text: Rgb, bg: Rgb, least: f32) -> (Rgb, Rgb) {
    let far = pole(bg);
    if contrast(far, bg) >= least {
        return (toward(text, far, |c| contrast(c, bg) >= least), bg);
    }
    let bg = toward(bg, pole(far), |c| contrast(far, c) >= least);
    (far, bg)
}

/// 색상은 두고 밝기와 채도만 바꿔 읽히게 함.
fn vivid(c: Rgb, (low, high): (f32, f32), brighter: bool, ok: impl Fn(Rgb) -> bool) -> Rgb {
    if ok(c) {
        return c;
    }
    let (h, s, v) = hsv(c);
    // 빨강은 0도를 사이에 둠
    let h = if h - 360.0 >= low { h - 360.0 } else { h }.clamp(low, high);
    let steps = (1..=40).map(|n| {
        let t = n as f32 / 20.0;
        let up = t.min(1.0);
        match brighter {
            true => {
                let s = s.max(0.22);
                from_hsv(h, s + (0.22 - s) * (t - 1.0).max(0.0), v + (1.0 - v) * up)
            }
            false => from_hsv(h, s.max(0.3), v * (1.0 - t / 2.0)),
        }
    });
    let mut last = c;
    for c in steps {
        last = c;
        if ok(c) {
            break;
        }
    }
    last
}

/// `PAIRS`가 모두 지켜지게 고침. 이미 지켜지는 색은 그대로 둠.
fn settle(c: &mut [Rgb; SLOTS.len()]) {
    use Slot::*;
    let base = base_screen();
    let least = |a: Slot, b: Slot| {
        let mut all = PAIRS.iter();
        all.find(|p| p.0 == a && p.1 == b).map_or(1.0, |p| p.2)
    };
    /// 글자 `a`가 지켜야 할 바탕을 모두 지키는지.
    fn ok(c: &[Rgb; SLOTS.len()], a: Slot, text: Rgb) -> bool {
        let mut mine = PAIRS.iter().filter(|p| p.0 == a);
        mine.all(|p| contrast(text, c[p.1 as usize]) >= p.2)
    }
    if !is_green(c[Green as usize]) {
        c[Green as usize] = base[Green as usize];
    }
    if !is_red(c[Red as usize]) {
        c[Red as usize] = base[Red as usize];
    }
    let (ink, paper) = readable(c[Ink as usize], c[Paper as usize], least(Ink, Paper));
    (c[Ink as usize], c[Paper as usize]) = (ink, paper);
    // 바탕들은 종이에 가깝게
    for bg in [Card, Shade, Sand, Mine, Removed, Stone, Gold] {
        let n = least(Ink, bg);
        c[bg as usize] = toward(c[bg as usize], paper, |b| contrast(ink, b) >= n);
    }
    for (text, to) in [(Muted, ink), (Edge, ink), (Away, c[Card as usize])] {
        c[text as usize] = toward(c[text as usize], to, |t| ok(c, text, t));
    }
    let far = pole(c[Card as usize]);
    for t in [Yellow, Brick, Blue] {
        c[t as usize] = toward(c[t as usize], far, |x| ok(c, t, x));
    }
    let up = far == [255; 3];
    c[Red as usize] = vivid(c[Red as usize], (-15.0, 15.0), up, |x| ok(c, Red, x));
    c[Green as usize] = vivid(c[Green as usize], (90.0, 170.0), up, |x| ok(c, Green, x));
    let (bright, night) = readable(c[Bright as usize], c[Night as usize], least(Bright, Night));
    (c[Bright as usize], c[Night as usize]) = (bright, night);
    let n = least(Bright, Teal);
    c[Teal as usize] = toward(c[Teal as usize], night, |b| contrast(bright, b) >= n);
    c[Mist as usize] = toward(c[Mist as usize], bright, |t| ok(c, Mist, t));
}

fn base_screen() -> [Rgb; SLOTS.len()] {
    let base: Value = serde_json::from_str(BUILT_IN[0].1).expect("앱에 든 기본 테마");
    SLOTS.map(|(_, name, _)| {
        let c = base["screen"][name].as_str().and_then(parse);
        c.unwrap_or_default()
    })
}

// ---------------------------------------------------------------- 참고 그림에서 색 뽑기

/// 많이 쓰인 색과 눈에 띄게 다른 색을 `most`개까지. 많이 쓰인 것이 앞에 옴.
pub fn pick(px: &[Rgb], most: usize) -> Vec<Rgb> {
    // 비슷한 색끼리 모음
    let mut bins: BTreeMap<[u8; 3], ([u64; 3], u64)> = BTreeMap::new();
    for c in px {
        let (sum, count) = bins.entry(c.map(|v| v >> 4)).or_default();
        (0..3).for_each(|i| sum[i] += u64::from(c[i]));
        *count += 1;
    }
    let bins = bins.into_values();
    let bins: Vec<(Rgb, u64)> = bins
        .map(|(sum, n)| (sum.map(|s| (s / n) as u8), n))
        .collect();
    let far = |a: Rgb, b: Rgb| {
        let d = (0..3).map(|i| f64::from(a[i].abs_diff(b[i])).powi(2));
        d.sum::<f64>()
    };
    let mut found: Vec<Rgb> = vec![];
    while found.len() < most {
        let score = |&(c, n): &(Rgb, u64)| {
            let near = found.iter().map(|f| far(*f, c)).fold(f64::MAX, f64::min);
            match near {
                _ if found.is_empty() => n as f64,
                n if n < 32.0 * 32.0 => 0.0,
                near => n as f64 * near,
            }
        };
        let best = bins.iter().map(|b| (score(b), b.0));
        match best.max_by(|a, b| a.0.total_cmp(&b.0)) {
            Some((s, c)) if s > 0.0 => found.push(c),
            _ => break,
        }
    }
    found
}

/// 뽑은 색으로 만든 테마의 내용. 그림은 그대로이고 색만 바뀜.
pub fn recolor(colors: &[Rgb]) -> Value {
    let Some(&floor) = colors.first() else {
        return json!({});
    };
    let wall = *colors.get(1).unwrap_or(&floor);
    let wood = *colors.get(2).unwrap_or(&floor);
    let bold = |c: &Rgb| hsv(*c).1 * hsv(*c).2;
    let accent = colors.iter().copied();
    let accent = accent.max_by(|a, b| bold(a).total_cmp(&bold(b)));
    let accent = accent.unwrap_or(floor);
    // 밝고 어두운 차이는 기본 테마를 따르고 색상만 옮김
    let like = |base: Rgb, c: Rgb| {
        let ((_, _, v), (h, s, own)) = (hsv(base), hsv(c));
        from_hsv(h, s.min(0.62), v * 0.65 + own * 0.35 * (v + 0.3).min(1.0))
    };
    let base = blank(BASE);
    let mut office = Map::new();
    for (from, names) in [
        (floor, &["floor", "floor_line", "floor_grain", "path"][..]),
        (
            wall,
            &[
                "wall",
                "wall_light",
                "wall_dark",
                "divider",
                "divider_light",
                "divider_dark",
                "lounge",
                "lounge_edge",
                "meeting",
                "meeting_line",
                "portrait",
            ],
        ),
        (
            wood,
            &[
                "desk",
                "wood",
                "wood_light",
                "wood_dark",
                "shelf",
                "shelf_dark",
            ],
        ),
        (
            accent,
            &["sofa", "sofa_light", "sofa_dark", "rug", "rug_edge", "pot"],
        ),
    ] {
        for name in names {
            office.insert((*name).into(), hex(like(base.office(name), from)).into());
        }
    }
    let mut screen = base.screen;
    let soft = |c: Rgb, most: f32, v: f32| {
        let (h, s, _) = hsv(c);
        from_hsv(h, s.min(most), v)
    };
    for (slot, c) in [
        (Slot::Paper, soft(floor, 0.10, 0.96)),
        (Slot::Shade, soft(floor, 0.16, 0.90)),
        (Slot::Card, soft(floor, 0.04, 1.0)),
        (Slot::Edge, soft(floor, 0.24, 0.78)),
        (Slot::Sand, soft(accent, 0.34, 0.96)),
        (Slot::Gold, soft(accent, 0.60, 0.90)),
        (Slot::Night, like(base.screen(Slot::Night), wall)),
        (Slot::Teal, like(base.screen(Slot::Teal), wall)),
        (Slot::Wood, like(base.screen(Slot::Wood), wood)),
    ] {
        screen[slot as usize] = c;
    }
    settle(&mut screen);
    let changed = SLOTS
        .iter()
        .filter(|(s, ..)| screen[*s as usize] != base.screen(*s));
    let screen: Map<_, _> = changed
        .map(|(s, name, _)| (name.to_string(), hex(screen[*s as usize]).into()))
        .collect();
    json!({ "screen": screen, "office": office })
}

// ---------------------------------------------------------------- 쓰기

/// 사람이 읽고 고치기 쉬운 꼴. 네모 하나, 사람 하나가 한 줄.
pub fn write(v: &Value) -> String {
    let none = Map::new();
    let all = v.as_object().unwrap_or(&none);
    let first = ["name", "about", "screen", "office", "people", "me", "art"];
    let keys = first.into_iter().filter(|k| all.contains_key(*k));
    let rest = all.keys().map(String::as_str);
    let keys: Vec<_> = keys.chain(rest.filter(|k| !first.contains(k))).collect();
    let mut out = String::from("{");
    for (n, k) in keys.iter().enumerate() {
        out += if n == 0 { "\n  " } else { ",\n  " };
        out += &format!("{}: ", Value::from(*k));
        put(&mut out, &all[*k], 2);
    }
    out + "\n}\n"
}

/// `deep`은 지금 칸의 들여쓰기.
fn put(out: &mut String, v: &Value, deep: usize) {
    let flat = |v: &Value| !v.is_array() && !v.is_object();
    let pad = " ".repeat(deep + 2);
    match v {
        Value::Array(a) if !a.iter().all(flat) => {
            for (n, v) in a.iter().enumerate() {
                *out += if n == 0 { "[\n" } else { ",\n" };
                *out += &pad;
                match v {
                    Value::Object(m) => *out += &inline(m),
                    v => put(out, v, deep + 2),
                }
            }
            *out += &format!("\n{}]", " ".repeat(deep));
        }
        Value::Object(m) if deep == 2 && !m.is_empty() => {
            let person = m.contains_key("hair") || m.contains_key("skin");
            if person {
                *out += &inline(m);
                return;
            }
            for (n, (k, v)) in m.iter().enumerate() {
                *out += if n == 0 { "{\n" } else { ",\n" };
                *out += &format!("{pad}{}: ", Value::from(k.as_str()));
                put(out, v, deep + 2);
            }
            *out += &format!("\n{}}}", " ".repeat(deep));
        }
        Value::Array(a) => {
            let all = a.iter().map(Value::to_string);
            *out += &format!("[{}]", all.collect::<Vec<_>>().join(", "));
        }
        v => *out += &v.to_string(),
    }
}

fn inline(m: &Map<String, Value>) -> String {
    let all = m
        .iter()
        .map(|(k, v)| format!("{}: {v}", Value::from(k.as_str())));
    format!("{{ {} }}", all.collect::<Vec<_>>().join(", "))
}

// ---------------------------------------------------------------- 옷장: 테마 폴더

/// 테마 폴더마다 넣어 두는 설명.
pub fn guide() -> String {
    let mut out = GUIDE.to_string();
    out += "\n## screen의 색\n\n| 이름 | 쓰는 곳 |\n| --- | --- |\n";
    SLOTS
        .iter()
        .for_each(|(_, name, label)| out += &format!("| `{name}` | {label} |\n"));
    out += "\n글이 읽히지 않는 색은 앱이 고칩니다. 허용은 늘 초록, 거절과 경고는 늘 빨강 계열이어야 합니다.\n";
    out += "\n## office의 색\n\n| 이름 | 쓰는 곳 |\n| --- | --- |\n";
    OFFICE
        .iter()
        .for_each(|(name, label)| out += &format!("| `{name}` | {label} |\n"));
    out += "\n## art의 그림\n\n| 이름 | 너비 x 높이 | 무엇 |\n| --- | --- | --- |\n";
    for p in &PARTS {
        let (w, h) = p.size;
        out += &format!("| `{}` | {w} x {h} | {} |\n", p.name, p.about);
    }
    out
}

/// 참고 그림을 두는 곳.
const REFERENCES: &str = "references";

/// 직원에게 테마를 맡기는 말.
pub fn ask(folder: &Path, name: &str, concept: &str, references: usize) -> String {
    let at = |file: &str| folder.join(file).display().to_string();
    let mut text = format!(
        "이 앱의 화면 테마 \"{name}\"의 그림을 그려 주세요.\n\n\
         1. 먼저 {} 를 읽어 주세요. 꼴과 이름, 그림의 크기가 적혀 있어요.\n\
         2. {} 의 색을 다듬고 그림을 넣어 주세요. 저장할 때마다 제 화면이 바로 바뀌어요.\n\
         3. 결재가 여러 번 오지 않게 파일은 한두 번에 나눠 통째로 써 주세요.\n\
         4. 이 폴더 밖의 파일은 고치지 말아 주세요.\n",
        at("GUIDE.md"),
        at(FILE)
    );
    if !concept.trim().is_empty() {
        text += &format!("\n컨셉: {}\n", concept.trim());
    }
    if references > 0 {
        text += &format!(
            "\n참고 그림 {references}장: {}\n분위기와 색만 참고하고, 로고나 캐릭터를 그대로 옮기지는 말아 주세요.\n",
            at(REFERENCES)
        );
    }
    text
}

/// 지운 테마를 두는 곳. 사람이 되살릴 수 있게 파일은 남김.
const REMOVED: &str = "removed";
/// 고치기 전의 파일을 두는 곳.
const HISTORY: &str = "history";
const MOST_HISTORY: usize = 30;
const MOST_BYTES: u64 = 4 << 20;

type Stamp = Vec<(String, SystemTime, u64)>;

/// 내 테마 하나의 폴더에서 마지막으로 본 것.
#[derive(Default)]
struct Seen {
    stamp: Stamp,
    /// 마지막으로 잘 읽힌 `theme.json`.
    good: String,
}

/// 앱에 든 테마와 내 테마. 내 테마는 `<폴더>/<아이디>/theme.json`.
/// 그림 파일을 푼 것.
pub struct Bitmap {
    pub size: (u32, u32),
    /// 왼쪽 위부터. 빨강, 초록, 파랑, 진하기.
    pub rgba: Vec<u8>,
}

/// 그림 파일을 푸는 일은 앱이 넘겨 줌. 여기서는 그림 라이브러리를 쓰지 않음.
pub type Decode = fn(&[u8]) -> Option<Bitmap>;

pub struct Closet {
    dir: PathBuf,
    decode: Decode,
    all: Vec<Arc<Theme>>,
    seen: BTreeMap<String, Seen>,
}

impl Closet {
    pub fn open(dir: PathBuf, decode: Decode) -> Self {
        let mut c = Self {
            dir,
            decode,
            all: built_in().into_iter().map(Arc::new).collect(),
            seen: BTreeMap::new(),
        };
        c.look();
        c
    }

    /// 앱에 든 테마가 앞에, 내 테마는 만든 차례로 뒤에.
    pub fn all(&self) -> &[Arc<Theme>] {
        &self.all
    }

    pub fn folder(&self, id: &str) -> Option<PathBuf> {
        self.seen.contains_key(id).then(|| self.dir.join(id))
    }

    /// 폴더를 다시 봄. 바뀐 것이 있으면 true.
    pub fn look(&mut self) -> bool {
        let mut here: Vec<(SystemTime, String, Stamp)> = vec![];
        for d in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let Ok(id) = d.file_name().into_string() else {
                continue;
            };
            let fits = id.len() <= 40
                && !id.is_empty()
                && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
            let taken = id == REMOVED || BUILT_IN.iter().any(|(b, _)| *b == id);
            if !fits || taken {
                continue;
            }
            let stamp = stamp(&d.path());
            if stamp.iter().any(|(name, ..)| name == FILE) {
                let made = d.metadata().and_then(|m| m.created());
                here.push((made.unwrap_or(SystemTime::UNIX_EPOCH), id, stamp));
            }
        }
        here.sort();
        let mut changed = false;
        let ids: Vec<_> = here.iter().map(|(_, id, _)| id.clone()).collect();
        self.seen.retain(|id, _| {
            let stays = ids.contains(id);
            changed |= !stays;
            stays
        });
        self.all.retain(|t| t.built_in || ids.contains(&t.id));
        for (_, id, stamp) in here {
            if self.seen.get(&id).is_none_or(|s| s.stamp != stamp) {
                changed = true;
                self.read(&id, stamp);
            }
        }
        changed
    }

    fn read(&mut self, id: &str, stamp: Stamp) {
        let dir = self.dir.join(id);
        let text = text_of(&dir.join(FILE));
        let decode = self.decode;
        let pictures = |p: &Spec| picture(&dir, p, decode);
        let new = !self.seen.contains_key(id);
        let seen = self.seen.entry(id.into()).or_default();
        seen.stamp = stamp;
        let mut t = blank(id);
        let read = text.and_then(|text| t.fill(&text, &pictures).map(|()| text));
        match read {
            Ok(text) => {
                // 되돌릴 수 있게 고치기 전의 것을 남김
                if !new && seen.good != text && !seen.good.is_empty() {
                    let _ = remember(&dir, &seen.good);
                }
                seen.good = text;
            }
            Err(why) => {
                // 쓰다 만 파일일 수 있음. 마지막으로 잘 읽힌 모습을 그대로 둠
                if new {
                    let last = history(&dir).pop();
                    seen.good = last.and_then(|p| text_of(&p).ok()).unwrap_or_default();
                }
                let _ = t.fill(&seen.good, &pictures);
                t.notes
                    .insert(0, format!("{why}. 마지막으로 읽힌 모습을 보여요"));
            }
        }
        if t.name.is_empty() {
            t.name = "이름 없는 테마".into();
        }
        t.can_undo = !history(&dir).is_empty();
        let t = Arc::new(t);
        match self.all.iter_mut().find(|old| old.id == id) {
            Some(old) => *old = t,
            None => self.all.push(t),
        }
    }

    /// 새 테마의 아이디를 돌려줌.
    pub fn make(&mut self, name: &str, about: &str, mut v: Value) -> io::Result<String> {
        v["name"] = name.into();
        v["about"] = about.into();
        let id = Uuid::new_v4().simple().to_string()[..8].to_string();
        let dir = self.dir.join(&id);
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("GUIDE.md"), guide())?;
        save(&dir.join(FILE), &write(&v))?;
        self.look();
        Ok(id)
    }

    /// 뽑은 색으로 새 테마를 만들고 참고 그림을 그 폴더에 넣어 둠. 원래 그림은 그대로 둠.
    pub fn make_from(
        &mut self,
        name: &str,
        concept: &str,
        colors: &[Rgb],
        references: &[PathBuf],
    ) -> io::Result<String> {
        let id = self.make(name, concept, recolor(colors))?;
        let dir = self.dir.join(&id).join(REFERENCES);
        for (n, from) in references.iter().enumerate() {
            fs::create_dir_all(&dir)?;
            // 원래 이름에는 개인 정보가 있을 수 있음
            let kind = from.extension().unwrap_or_default().to_string_lossy();
            fs::copy(from, dir.join(format!("{}.{kind}", n + 1)))?;
        }
        Ok(id)
    }

    pub fn copy(&mut self, from: &str, name: &str) -> io::Result<String> {
        let v = self.content(from)?;
        let about = v["about"].as_str().unwrap_or_default().to_string();
        let id = self.make(name, &about, v)?;
        if let Some(old) = self.folder(from) {
            for p in &PARTS {
                let file = format!("{}.png", p.name);
                if old.join(&file).is_file() {
                    fs::copy(old.join(&file), self.dir.join(&id).join(&file))?;
                }
            }
            self.look();
        }
        Ok(id)
    }

    fn content(&self, id: &str) -> io::Result<Value> {
        let built = BUILT_IN.iter().find(|(b, _)| *b == id).map(|(_, t)| *t);
        let mine = self.seen.get(id).map(|s| s.good.as_str());
        let text = built.or(mine).ok_or(io::ErrorKind::NotFound)?;
        Ok(serde_json::from_str(text)?)
    }

    /// 내 테마의 내용을 고침. 앱에 든 테마는 고칠 수 없음.
    fn change(&mut self, id: &str, f: impl FnOnce(&mut Value)) -> io::Result<()> {
        let dir = self.folder(id).ok_or(io::ErrorKind::NotFound)?;
        // 그사이 도구가 고친 것을 덮어쓰지 않게 다시 읽음
        self.look();
        let mut v = self.content(id)?;
        f(&mut v);
        save(&dir.join(FILE), &write(&v))?;
        self.look();
        Ok(())
    }

    pub fn paint(&mut self, id: &str, slot: Slot, c: Rgb) -> io::Result<()> {
        let name = SLOTS[slot as usize].1;
        self.change(id, |v| set(v, "screen", name, hex(c)))
    }

    /// `OFFICE`에 있는 색 하나를 바꿈.
    pub fn paint_office(&mut self, id: &str, name: &str, c: Rgb) -> io::Result<()> {
        self.change(id, |v| set(v, "office", name, hex(c)))
    }

    pub fn rename(&mut self, id: &str, name: &str) -> io::Result<()> {
        self.change(id, |v| v["name"] = name.into())
    }

    /// 마지막으로 고치기 전의 `theme.json`으로 돌아감.
    pub fn undo(&mut self, id: &str) -> io::Result<()> {
        let dir = self.folder(id).ok_or(io::ErrorKind::NotFound)?;
        let last = history(&dir).pop().ok_or(io::ErrorKind::NotFound)?;
        let text = text_of(&last).map_err(io::Error::other)?;
        save(&dir.join(FILE), &text)?;
        fs::remove_file(last)?;
        if let Some(s) = self.seen.get_mut(id) {
            // 되돌린 것을 다시 고친 것으로 치지 않음
            s.good = text;
        }
        self.look();
        Ok(())
    }

    /// 목록에서 뺌. 파일은 `removed` 폴더로 옮김.
    pub fn remove(&mut self, id: &str) -> io::Result<()> {
        let dir = self.folder(id).ok_or(io::ErrorKind::NotFound)?;
        let bin = self.dir.join(REMOVED);
        fs::create_dir_all(&bin)?;
        fs::rename(dir, bin.join(id))?;
        self.look();
        Ok(())
    }
}

fn set(v: &mut Value, group: &str, name: &str, to: String) {
    if !v[group].is_object() {
        v[group] = json!({});
    }
    v[group][name] = to.into();
}

fn stamp(dir: &Path) -> Stamp {
    let ours = |name: &str| {
        let picture = name.strip_suffix(".png");
        name == FILE || picture.is_some_and(|n| PARTS.iter().any(|p| p.name == n))
    };
    let files = fs::read_dir(dir).into_iter().flatten().flatten();
    let files = files.filter_map(|f| {
        let name = f.file_name().into_string().ok().filter(|n| ours(n))?;
        // 폴더에 적힌 때는 늦게 바뀔 수 있어 파일에 물음
        let m = fs::metadata(f.path()).ok().filter(|m| m.is_file())?;
        Some((name, m.modified().ok()?, m.len()))
    });
    let mut files: Stamp = files.collect();
    files.sort();
    files
}

fn text_of(path: &Path) -> Result<String, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let long = fs::metadata(path).is_ok_and(|m| m.len() > MOST_BYTES);
    if long {
        return Err(format!("{name}이 너무 커요"));
    }
    let text = fs::read_to_string(path).map_err(|_| format!("{name}을 읽을 수 없어요"))?;
    // 메모장이 앞에 붙이는 표시
    Ok(text.trim_start_matches('\u{feff}').into())
}

/// 오래된 것부터.
fn history(dir: &Path) -> Vec<PathBuf> {
    let files = fs::read_dir(dir.join(HISTORY)).into_iter().flatten();
    let files = files.flatten().map(|f| f.path());
    let mut files: Vec<_> = files
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    files
}

fn remember(dir: &Path, text: &str) -> io::Result<()> {
    let old = history(dir);
    fs::create_dir_all(dir.join(HISTORY))?;
    let number = |p: &PathBuf| p.file_stem()?.to_str()?.parse::<u32>().ok();
    let next = old.last().and_then(number).unwrap_or(0) + 1;
    save(&dir.join(HISTORY).join(format!("{next:06}.json")), text)?;
    let extra = (old.len() + 1).saturating_sub(MOST_HISTORY);
    old[..extra].iter().try_for_each(fs::remove_file)
}

/// 쓰다가 꺼져도 옛 파일이 남게, 다른 이름으로 쓰고 바꿈.
fn save(path: &Path, text: &str) -> io::Result<()> {
    let temp = path.with_extension("new");
    fs::write(&temp, text)?;
    fs::rename(temp, path)
}

/// 그림 파일로 넣은 것.
fn picture(dir: &Path, p: &Spec, decode: Decode) -> Option<Result<Art, String>> {
    let path = dir.join(format!("{}.png", p.name));
    let long = fs::metadata(&path).ok()?.len() > MOST_BYTES;
    let read = || {
        let bytes = if long { None } else { fs::read(&path).ok() };
        let b = bytes
            .and_then(|b| decode(&b))
            .ok_or("PNG로 읽을 수 없어요")?;
        let (w, h) = p.size;
        if b.size != (w as u32, h as u32) || b.rgba.len() != (w * h * 4) as usize {
            return Err(format!("크기가 {w}x{h}이어야 해요"));
        }
        let dot = |c: &[u8; 4]| match c[3] {
            // 반쯤 비치는 칸은 없음
            0..128 => Dot::Clear,
            _ => Dot::Color([c[0], c[1], c[2]]),
        };
        Ok(Art {
            size: p.size,
            px: b.rgba.as_chunks::<4>().0.iter().map(dot).collect(),
        })
    };
    Some(read())
}

#[cfg(test)]
mod tests;
