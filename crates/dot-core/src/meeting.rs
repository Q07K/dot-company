//! 회의 하나. 차례를 주고, 발언을 모으고, 검토 보고서를 받음. 누가 출근했는지는 모름.

use crate::employee::EmployeeId;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// 회의실 의자 수.
pub const SEATS: usize = 4;
/// 회의가 보낸 말의 첫머리. 사람이 한 말과 가려냄.
const MARK: &str = "[dot-company 회의 ";
const AGREE: &str = "[동의]";
const MORE: &str = "[더 논의]";
/// 더 논의할 때 한 사람이 더 말하는 횟수.
const AGAIN: usize = 2;

pub fn is_meeting(text: &str) -> bool {
    text.starts_with(MARK)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub id: EmployeeId,
    pub name: String,
    pub role: String,
    /// 여기까지의 말은 들었음. 없으면 안건도 모름.
    heard: Option<usize>,
}

impl Person {
    pub fn new(id: EmployeeId, name: String, role: String) -> Self {
        Self {
            id,
            name,
            role,
            heard: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// 없으면 내가 한 말.
    pub who: Option<EmployeeId>,
    pub text: String,
    /// 지금 방향에 동의했는지.
    pub agreed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Talking,
    /// 보고서를 쓰는 중.
    Writing,
    Reported,
    /// 보고서 없이 끝냄.
    Ended,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pause {
    ByMe,
    /// 이어서 할 수 없는 까닭.
    Trouble(String),
}

/// 준 차례. 답이 올 때까지 다음 차례를 주지 않음.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Given {
    to: EmployeeId,
    mark: String,
    /// 직원의 도구가 차례를 받았는지. 그 전에 온 답은 다른 일의 답임.
    taken: bool,
    /// 이 차례에 들려준 말.
    heard: usize,
    report: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meeting {
    pub number: u32,
    pub topic: String,
    /// 첫 사람이 보고서를 씀.
    pub people: Vec<Person>,
    /// 한 사람이 말하는 가장 많은 횟수.
    pub limit: usize,
    pub lines: Vec<Line>,
    pub stage: Stage,
    pub pause: Option<Pause>,
    pub report: Option<Report>,
    /// 내가 보고서를 봤는지.
    pub read: bool,
    turn: u32,
    /// 이어서 동의한 사람 수. 반대나 내 의견이 나오면 0.
    agreed: usize,
    #[serde(skip)]
    given: Option<Given>,
}

impl Meeting {
    pub fn new(number: u32, topic: String, people: Vec<Person>, limit: usize) -> Self {
        Self {
            number,
            topic,
            people,
            limit: limit.max(1),
            lines: vec![],
            stage: Stage::Talking,
            pause: None,
            report: None,
            read: false,
            turn: 0,
            agreed: 0,
            given: None,
        }
    }

    pub fn is_open(&self) -> bool {
        matches!(self.stage, Stage::Talking | Stage::Writing)
    }

    /// 내가 볼 것이 있는지.
    pub fn calls_me(&self) -> bool {
        match self.stage {
            Stage::Reported => !self.read,
            Stage::Ended => false,
            _ => matches!(self.pause, Some(Pause::Trouble(_))),
        }
    }

    pub fn has(&self, id: &EmployeeId) -> bool {
        self.people.iter().any(|p| p.id == *id)
    }

    /// 지금 말하거나 쓰는 사람.
    pub fn speaker(&self) -> Option<&EmployeeId> {
        self.given.as_ref().map(|g| &g.to)
    }

    /// 차례를 받아 답을 만드는 중인 사람.
    pub fn busy(&self) -> Option<&EmployeeId> {
        self.given.as_ref().filter(|g| g.taken).map(|g| &g.to)
    }

    pub fn agreed(&self) -> usize {
        self.agreed.min(self.people.len())
    }

    /// 몇 번째 바퀴인지. 1부터.
    pub fn round(&self) -> usize {
        (self.spoken() / self.people.len().max(1) + 1).min(self.limit)
    }

    fn spoken(&self) -> usize {
        self.lines.iter().filter(|l| l.who.is_some()).count()
    }

    // ------------------------------------------------ 차례

    /// 다음 차례를 줄 사람과 보낼 말. 답을 기다리거나 멈췄으면 없음.
    pub fn give(&mut self) -> Option<(EmployeeId, String)> {
        if self.given.is_some() || self.pause.is_some() || !self.is_open() {
            return None;
        }
        let report = self.stage == Stage::Writing;
        let at = if report {
            0
        } else {
            self.spoken() % self.people.len().max(1)
        };
        let to = self.people.get(at)?;
        self.turn += 1;
        let mark = format!("{MARK}{}-{}]", self.number, self.turn);
        let text = format!("{mark} {}", self.words(to, report));
        self.given = Some(Given {
            to: to.id.clone(),
            mark,
            taken: false,
            heard: self.lines.len(),
            report,
        });
        Some((to.id.clone(), text))
    }

    fn words(&self, to: &Person, report: bool) -> String {
        let mut s = String::new();
        s += if report {
            "회의가 끝났습니다. 당신이 정리해서 사장에게 줄 검토 보고서를 쓰세요.\n"
        } else {
            "회의에서 당신이 말할 차례입니다.\n"
        };
        if to.heard.is_none() {
            let _ = write!(
                s,
                "\n# 사장이 전달한 내용\n\n{}\n\n# 참석자\n\n",
                self.topic
            );
            for p in &self.people {
                let _ = writeln!(s, "- {} ({})", p.name, p.role);
            }
        }
        let new = self.lines.iter().skip(to.heard.unwrap_or(0));
        let new: Vec<_> = new.filter(|l| l.who.as_ref() != Some(&to.id)).collect();
        if !new.is_empty() {
            s += "\n# 당신이 아직 듣지 못한 말\n";
            for l in new {
                let _ = write!(s, "\n{}: {}\n", self.name(l.who.as_ref()), l.text);
            }
        }
        s += "\n# 지킬 것\n\n";
        s += if report { REPORT } else { SPEAK };
        s
    }

    pub fn name<'a>(&'a self, who: Option<&'a EmployeeId>) -> &'a str {
        let Some(id) = who else { return "사장" };
        let p = self.people.iter().find(|p| p.id == *id);
        p.map_or(id.as_str(), |p| &p.name)
    }

    /// 직원의 도구가 말을 받음.
    pub fn prompted(&mut self, who: &EmployeeId, text: &str) {
        if let Some(g) = &mut self.given
            && g.to == *who
            && text.contains(&g.mark)
        {
            g.taken = true;
        }
    }

    /// 직원이 답을 마침. 회의에서 한 말이면 true.
    pub fn stopped(&mut self, who: &EmployeeId, last: Option<&str>) -> bool {
        let Some(g) = self.given.take_if(|g| g.taken && g.to == *who) else {
            return false;
        };
        let last = last.unwrap_or_default().trim();
        if last.is_empty() {
            let name = self.name(Some(who)).to_string();
            self.trouble(format!("{name}의 답이 비어 있어요"));
            return true;
        }
        if let Some(p) = self.people.iter_mut().find(|p| p.id == *who) {
            p.heard = Some(g.heard);
        }
        if g.report {
            // 쓰는 동안 끝냈으면 보고서로 받지 않음
            if self.stage == Stage::Writing {
                self.report = Some(Report::parse(last));
                self.stage = Stage::Reported;
                self.read = false;
            }
            return true;
        }
        let (text, agreed) = vote(last);
        self.agreed = if agreed { self.agreed + 1 } else { 0 };
        self.lines.push(Line {
            who: Some(who.clone()),
            text,
            agreed,
        });
        let (all, spoken) = (self.people.len(), self.spoken());
        // 첫 바퀴의 동의는 다 듣지 않고 한 것임
        let settled = self.agreed >= all && spoken >= 2 * all;
        if self.stage == Stage::Talking && (settled || spoken >= self.limit * all) {
            self.stage = Stage::Writing;
        }
        true
    }

    // ------------------------------------------------ 내가 하는 것

    /// 다음 차례인 직원부터 들음.
    pub fn say(&mut self, text: String) {
        if self.stage != Stage::Talking {
            return;
        }
        self.agreed = 0;
        self.lines.push(Line {
            who: None,
            text,
            agreed: false,
        });
    }

    pub fn pause(&mut self) {
        if self.is_open() && self.pause.is_none() {
            self.pause = Some(Pause::ByMe);
        }
    }

    pub fn resume(&mut self) {
        self.pause = None;
    }

    /// 이어서 할 수 없게 됨. 다시 이으면 그 차례부터 새로 줌.
    pub fn trouble(&mut self, why: String) {
        if self.is_open() {
            self.given = None;
            self.pause = Some(Pause::Trouble(why));
        }
    }

    /// 지금 말하는 사람까지만 듣고 보고서를 받음.
    pub fn conclude(&mut self) {
        if self.stage == Stage::Talking && self.spoken() > 0 {
            self.stage = Stage::Writing;
            self.pause = None;
        }
    }

    pub fn end(&mut self) {
        if self.is_open() {
            self.stage = Stage::Ended;
            self.pause = None;
            self.given = None;
        }
    }

    /// 보고서를 받은 뒤 의견을 주고 더 논의하게 함.
    pub fn again(&mut self, text: String) {
        if self.stage != Stage::Reported {
            return;
        }
        self.stage = Stage::Talking;
        self.report = None;
        self.read = false;
        self.limit = self.spoken().div_ceil(self.people.len().max(1)) + AGAIN;
        self.say(text);
    }

    /// 새 대화로 시작한 직원은 들은 것을 잊음.
    pub fn forget(&mut self, who: &EmployeeId) {
        if let Some(p) = self.people.iter_mut().find(|p| p.id == *who) {
            p.heard = None;
        }
    }
}

const SPEAK: &str = "\
- 답으로만 말하세요. 3문장에서 6문장이면 됩니다.
- 앞사람과 생각이 다르면 무엇이 왜 다른지 말하세요. 확인하지 않은 것은 확인하지 않았다고 말하세요.
- 파일을 읽는 것은 됩니다. 고치거나 만들지 마세요.
- 마지막 줄에는 지금까지 모인 방향으로 정해도 되면 [동의], 아니면 [더 논의]만 쓰세요.
";

const REPORT: &str = "\
- 파일로 만들지 말고 답으로 쓰세요.
- 회의에서 나온 말만 쓰세요. 의견이 갈렸으면 합치지 말고 누가 무엇을 말했는지 쓰세요.
- 확인하지 않은 것은 확인하지 않았다고 쓰세요.
- 첫 줄에는 # 뒤에 결론을 한 문장으로 쓰세요. ## 제목은 그대로 두고 순서대로 채우세요. 쓸 것이 없으면 \"없음\"이라고 쓰세요.

# (결론 한 문장)

## 검토 결과

## 갈린 의견

## 걱정되는 점

## 정해 주세요

## 다음 할 일
";

/// 마지막 줄의 표시를 떼고 동의했는지 봄. 표시가 없으면 동의하지 않은 것임.
fn vote(text: &str) -> (String, bool) {
    let (rest, last) = text.rsplit_once('\n').unwrap_or(("", text));
    let agreed = last.contains(AGREE);
    if !agreed && !last.contains(MORE) {
        return (text.into(), false);
    }
    let last = last.replace(AGREE, "").replace(MORE, "");
    let last = last.trim_matches(|c: char| c.is_whitespace() || "*_`".contains(c));
    let text = format!("{}\n{last}", rest.trim_end());
    (text.trim().into(), agreed)
}

// ---------------------------------------------------------------- 보고서

/// 보고서의 칸.
pub const PARTS: [&str; 5] = [
    "검토 결과",
    "갈린 의견",
    "걱정되는 점",
    "정해 주세요",
    "다음 할 일",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// 결론 한 줄. 비었을 수 있음.
    pub title: String,
    /// `PARTS`의 순서. 직원이 채우지 않은 칸은 비어 있음.
    pub parts: [String; 5],
    /// 어느 칸에도 들지 않은 글.
    pub rest: String,
}

/// 제목에서 틀의 글을 뺌.
fn written(head: &str) -> &str {
    let forms = ["(결론 한 문장)", "결론 한 문장", "결론 한 줄"];
    let left = forms.iter().find_map(|f| head.strip_prefix(f));
    left.map_or(head, |l| l.trim_start_matches([':', '-', ' ']))
}

impl Report {
    pub fn parse(text: &str) -> Report {
        let mut r = Report {
            title: String::new(),
            parts: Default::default(),
            rest: String::new(),
        };
        let mut at = None;
        let mut blank = false;
        for line in text.lines() {
            let head = line.trim_start_matches('#').trim();
            let is_head = line.starts_with('#');
            let bare = head.trim_matches(|c: char| c.is_whitespace() || "*:".contains(c));
            if is_head && let Some(n) = PARTS.iter().position(|p| *p == bare) {
                at = Some(n);
                continue;
            }
            if is_head && at.is_none() && r.title.is_empty() {
                r.title = written(head).into();
                blank = r.title.is_empty();
                continue;
            }
            // 틀의 제목을 그대로 두고 결론을 다음 줄에 쓴 것
            if blank && at.is_none() && !line.trim().is_empty() {
                r.title = line.trim().into();
                blank = false;
                continue;
            }
            let part = match at {
                Some(n) => &mut r.parts[n],
                None => &mut r.rest,
            };
            *part += line;
            part.push('\n');
        }
        for p in r.parts.iter_mut().chain([&mut r.rest]) {
            *p = p.trim().into();
        }
        r
    }
}

#[cfg(test)]
mod tests;
