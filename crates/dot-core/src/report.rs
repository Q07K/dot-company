//! 업무 보고서. 직원의 마지막 말에서 읽음. 직원의 말일 뿐이고 앱이 확인한 것이 아님.

use std::fmt::Write;

/// 직원에게 알려 줄 보고 양식. 역할 글에 한 번만 넣음.
pub const FORM: &str = "\
맡은 업무를 마치면 마지막 말을 아래 양식으로만 쓰세요. 사장은 이 보고서만 보고 판단합니다.

- 보고서는 무엇을 만들거나 고치거나 조사하거나 검토하는 업무에만 써요. 인사, 되묻는 말, 한두 문장으로 답할 수 있는 물음에는 양식을 쓰지 말고 평소처럼 짧게 답하세요. 답하려고 파일을 읽었더라도 그래요. [전체 공지]로 시작하는 말에도 쓰지 마세요.
- [dot-company 회의로 시작하는 말을 받으면 이 양식이 아니라 그 말에 적힌 대로 답하세요.
- 파일로 만들지 말고 답으로 쓰세요. 첫 줄에는 맨 앞에 # 을 붙이고 결과를 한 줄로 쓰세요. ## 제목은 그대로 두고 순서대로 채우세요. 양식 앞뒤에 다른 말을 붙이지 마세요.
- 직접 해 보고 확인한 것만 확인함으로, 나머지는 아직으로 쓰세요. 끝내지 못했으면 제목에 그렇게 쓰세요.
- 정해 주세요는 사장이 골라야 이어서 할 수 있을 때만, 한 번에 하나만 쓰세요. 없으면 그 칸을 빼세요.
- 다음 할 일이 없으면 없음이라고 쓰세요.

# (결과 한 줄)

## 한 일
- (바뀐 것. 3줄까지)

## 확인한 것
- 확인함: (무엇을 어떻게 확인했는지)
- 아직: (확인하지 못한 것)

## 정해 주세요
(물어볼 것 한 문장)
- (고를 것) (추천)
- (고를 것)
추천 까닭: (한 문장)

## 다음 할 일
(한 줄)
";

const PARTS: [&str; 4] = ["한 일", "확인한 것", "정해 주세요", "다음 할 일"];
const REWRITE: &str = "[보고서 다시 쓰기]";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkReport {
    /// 결과 한 줄. 비었을 수 있음.
    pub title: String,
    pub did: Vec<String>,
    pub checks: Vec<Check>,
    pub question: Option<Question>,
    pub next: String,
    /// 어느 칸에도 들지 않은 글.
    pub rest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// 직원이 확인했다고 했는지. 표시하지 않았으면 None.
    pub sure: Option<bool>,
    pub text: String,
}

/// 내가 정할 것.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub text: String,
    /// 어느 물음의 답인지 분명할 때만 있음.
    pub choices: Vec<Choice>,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub text: String,
    /// 직원이 추천한 것.
    pub pick: bool,
}

/// 보고를 받으며 직원에게 하는 말.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// 다음 업무.
    Next(String),
    /// 다시 해 올 것.
    Redo(String),
    Answer {
        question: String,
        answer: String,
    },
    /// 일은 그대로 두고 보고서만 다시 씀.
    Rewrite {
        missing: Vec<String>,
    },
}

impl WorkReport {
    /// 양식대로 쓴 글이 아니면 None.
    pub fn read(text: &str) -> Option<WorkReport> {
        let s = split(text, PARTS, &["(결과 한 줄)", "결과 한 줄"]);
        let found = s.parts.iter().filter(|p| p.is_some()).count();
        // 회의 보고서와 겹치는 제목만으로는 업무 보고서가 아님
        let work = s.parts[0].is_some() || s.parts[1].is_some();
        if !work || (found < 2 && s.title.is_empty()) {
            return None;
        }
        // `# `를 빠뜨리고 첫 줄에 결과를 쓰는 일이 잦음. 한 줄뿐일 때만 제목으로 봄
        let (title, rest) = match s.title.is_empty() && !s.rest.contains('\n') {
            true => (s.rest, String::new()),
            false => (s.title, s.rest),
        };
        let [did, checks, question, next] = s.parts.map(Option::unwrap_or_default);
        Some(WorkReport {
            title,
            did: filled(&did).map(|l| item(l).unwrap_or(l).into()).collect(),
            checks: read_checks(&checks),
            question: Question::read(&question),
            next: filled(&next).collect::<Vec<_>>().join("\n"),
            rest,
        })
    }

    /// 직원이 채우지 않은 칸. 정할 것은 없어도 되므로 세지 않음.
    pub fn missing(&self) -> Vec<&'static str> {
        let empty = [
            ("제목", self.title.is_empty()),
            (PARTS[0], self.did.is_empty()),
            (PARTS[1], self.checks.is_empty()),
            (PARTS[3], self.next.is_empty()),
        ];
        let empty = empty.into_iter().filter(|(_, e)| *e);
        empty.map(|(name, _)| name).collect()
    }
}

impl Question {
    fn read(text: &str) -> Option<Question> {
        let lines: Vec<_> = filled(text).collect();
        let none = ["없음", "없습니다", "없어요"];
        let bare = |l: &str| item(l).unwrap_or(l).trim_end_matches('.').to_string();
        if lines.is_empty() || matches!(&lines[..], [l] if none.contains(&bare(l).as_str())) {
            return None;
        }
        let (mut ask, mut choices, mut why) = (vec![], vec![], vec![]);
        for l in &lines {
            match item(l) {
                // 고를 것 사이에 글이 있으면 물음이 여럿일 수 있음
                Some(_) if !why.is_empty() => {
                    return Some(Question {
                        text: lines.join("\n"),
                        choices: vec![],
                        why: String::new(),
                    });
                }
                Some(c) => choices.push(Choice::read(c)),
                None if choices.is_empty() => ask.push(*l),
                None => why.push(*l),
            }
        }
        Some(Question {
            text: ask.join("\n"),
            choices,
            why: why.join("\n"),
        })
    }
}

impl Choice {
    fn read(text: &str) -> Choice {
        let marks = ["(추천)", "[추천]"];
        let pick = marks.iter().any(|m| text.contains(m));
        let text = marks.iter().fold(plain(text), |t, m| t.replace(m, ""));
        Choice {
            text: text.trim().into(),
            pick,
        }
    }
}

impl Reply {
    pub fn text(&self) -> String {
        match self {
            Reply::Next(text) => text.clone(),
            Reply::Redo(text) => format!("[다시 해 오기] {text}"),
            Reply::Answer { question, answer } => {
                format!("[물어본 것의 답] {question}\n\n{answer}")
            }
            Reply::Rewrite { missing } => {
                let mut s = format!(
                    "{REWRITE} 일은 더 하지 말고, 방금 마친 일을 업무 보고 양식대로 다시 써 주세요."
                );
                if !missing.is_empty() {
                    let _ = write!(s, " 비어 있던 칸: {}", missing.join(", "));
                }
                s
            }
        }
    }
}

/// 보고서만 다시 쓰라고 한 말인지. 새로 맡긴 일이 아님.
pub fn is_rewrite(text: &str) -> bool {
    text.starts_with(REWRITE)
}

/// 굵은 글 표시는 화면에 그대로 나오면 지저분함.
pub fn plain(text: &str) -> String {
    text.replace("**", "")
}

// ---------------------------------------------------------------- 글 읽기

/// 채운 줄. 양식의 안내 글을 그대로 둔 줄은 뺌.
fn filled(text: &str) -> impl Iterator<Item = &str> {
    let blank = |l: &str| {
        let l = item(l).unwrap_or(l);
        l.is_empty() || (l.starts_with('(') && l.ends_with(')') && FORM.contains(l))
    };
    text.lines().map(str::trim).filter(move |l| !blank(l))
}

/// 목록의 한 줄이면 그 글.
fn item(line: &str) -> Option<&str> {
    let dots = ["- ", "* ", "• "];
    if let Some(rest) = dots.iter().find_map(|d| line.strip_prefix(d)) {
        return Some(rest.trim());
    }
    if line == "-" {
        return Some("");
    }
    let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let rest = rest.strip_prefix(['.', ')']).filter(|_| rest != line)?;
    rest.starts_with(' ').then(|| rest.trim())
}

fn read_checks(text: &str) -> Vec<Check> {
    let mut all = vec![];
    // 표시만 있는 줄 아래의 목록에는 그 표시가 붙음
    let mut under = None;
    for line in filled(text) {
        let bare = plain(item(line).unwrap_or(line));
        match mark(&bare) {
            Some((sure, "")) => under = Some(sure),
            Some((sure, text)) => all.push(Check {
                sure: Some(sure),
                text: text.into(),
            }),
            None => all.push(Check {
                sure: under,
                text: bare,
            }),
        }
    }
    all
}

/// 줄 앞의 "확인함"과 "아직"을 뗌.
fn mark(text: &str) -> Option<(bool, &str)> {
    let text = text.trim_start_matches(['[', '(']);
    [("확인함", true), ("아직", false)]
        .into_iter()
        .find_map(|(word, sure)| {
            let rest = text.strip_prefix(word)?;
            // "확인함수"처럼 이어지는 낱말이 아니어야 함
            let ends = |c: char| c.is_whitespace() || ":])-".contains(c);
            let whole = rest.is_empty() || rest.starts_with(ends);
            whole.then(|| (sure, rest.trim_start_matches(ends)))
        })
}

/// 제목으로 나눈 글. 제목이 없던 칸은 None.
pub(crate) struct Split<const N: usize> {
    pub title: String,
    pub parts: [Option<String>; N],
    /// 어느 칸에도 들지 않은 글.
    pub rest: String,
}

/// `names`는 칸의 제목. `blanks`는 맨 위 제목에 그대로 남을 수 있는 틀의 글.
pub(crate) fn split<const N: usize>(text: &str, names: [&str; N], blanks: &[&str]) -> Split<N> {
    let mut s = Split {
        title: String::new(),
        parts: [const { None }; N],
        rest: String::new(),
    };
    let mut at = None;
    let mut blank = false;
    for line in text.lines() {
        let head = line.trim_start_matches('#').trim();
        let is_head = line.starts_with('#');
        let bare = head.trim_matches(|c: char| c.is_whitespace() || "*:".contains(c));
        let named = is_head || head.starts_with("**");
        if named && let Some(n) = names.iter().position(|p| *p == bare) {
            at = Some(n);
            s.parts[n].get_or_insert_default();
            continue;
        }
        if is_head && at.is_none() && s.title.is_empty() {
            s.title = written(head, blanks).into();
            blank = s.title.is_empty();
            continue;
        }
        // 틀의 제목을 그대로 두고 다음 줄에 쓴 것
        if blank && at.is_none() && !line.trim().is_empty() {
            s.title = line.trim().into();
            blank = false;
            continue;
        }
        let part = match at {
            Some(n) => s.parts[n].get_or_insert_default(),
            None => &mut s.rest,
        };
        *part += line;
        part.push('\n');
    }
    for p in s.parts.iter_mut().flatten().chain([&mut s.rest]) {
        *p = p.trim().into();
    }
    s
}

/// 제목에서 틀의 글을 뺌.
fn written<'a>(head: &'a str, blanks: &[&str]) -> &'a str {
    let left = blanks.iter().find_map(|f| head.strip_prefix(f));
    left.map_or(head, |l| l.trim_start_matches([':', '-', ' ']))
}

#[cfg(test)]
mod tests;
