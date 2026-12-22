//! 훅을 사람이 읽는 채팅으로 바꿈. 저장된 기록을 다시 적용해도 같은 채팅이 나옴.

use crate::{
    claude::{Ask, Hook},
    hooks::AskId,
    meeting::is_meeting,
    report::{WorkReport, is_rewrite},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// 앱을 다시 켜면 남기는 알림.
pub const AWAY: &str = "앱이 꺼진 동안의 대화는 여기에 없어요";

/// 대화 파일에 한 줄씩 저장되는 것.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Entry {
    Hook(Hook),
    /// `/`로 시작하는 말. 훅이 오지 않는 명령도 있어 보낼 때 적음.
    Command {
        text: String,
    },
    Asked {
        id: AskId,
        ask: Ask,
    },
    Answered {
        id: AskId,
        answer: Answered,
    },
    Notice {
        text: String,
    },
    /// 사람이 마지막 일의 보고를 받음.
    Taken,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answered {
    Allowed,
    Denied {
        message: Option<String>,
    },
    /// 채팅이 아니라 도구 화면에서 답함.
    Elsewhere,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Me {
        text: String,
    },
    Command {
        text: String,
    },
    Said {
        text: String,
        done: bool,
    },
    Did {
        steps: Vec<Step>,
    },
    /// 양식대로 쓴 마지막 말.
    Report {
        report: WorkReport,
        seen: Seen,
        /// 사람이 받았는지.
        taken: bool,
    },
    Asked {
        id: AskId,
        ask: Ask,
        answer: Option<Answered>,
    },
    Notice {
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub tool: String,
    pub target: String,
    pub done: bool,
    /// 사람이 거절해 하지 않은 일.
    pub denied: bool,
    /// 해냈는지 도구가 알려 온 것. 듣지 못하고 지나갔으면 None.
    pub worked: Option<bool>,
}

/// 일하는 동안 앱이 도구에게서 들은 것. 직원의 말이 아님.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    /// 고친 파일의 이름. 명령이 바꾼 파일은 알 수 없음.
    pub files: Vec<String>,
    pub commands: Vec<Ran>,
    /// 그동안 앱이 꺼진 적이 있어 빠진 것이 있을 수 있음.
    pub away: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub command: String,
    pub end: End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Done,
    Failed,
    Denied,
    /// 어떻게 끝났는지 듣지 못함.
    Unheard,
}

impl Ran {
    pub fn new(command: &str, end: End) -> Self {
        let command = command.into();
        Self { command, end }
    }
}

impl Seen {
    fn new(items: &[Item]) -> Self {
        let mut seen = Self::default();
        for i in items {
            match i {
                Item::Notice { text } => seen.away |= text == AWAY,
                Item::Did { steps } => steps.iter().for_each(|s| seen.add(s)),
                _ => {}
            }
        }
        seen
    }

    fn add(&mut self, s: &Step) {
        match s.tool.as_str() {
            "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => {
                if s.worked == Some(true) && !self.files.contains(&s.target) {
                    self.files.push(s.target.clone());
                }
            }
            // 한 번에 여러 파일을 고침
            "apply_patch" if s.worked == Some(true) => {
                for f in s.target.split(", ").filter(|f| !f.is_empty()) {
                    if !self.files.iter().any(|h| h == f) {
                        self.files.push(f.into());
                    }
                }
            }
            "Bash" | "PowerShell" => {
                let end = match s.worked {
                    _ if s.denied => End::Denied,
                    Some(true) => End::Done,
                    Some(false) => End::Failed,
                    None => End::Unheard,
                };
                self.commands.push(Ran::new(&s.target, end));
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chat {
    pub items: Vec<Item>,
    /// 받는 중인 말: 항목 자리와 조각들.
    talking: HashMap<String, (usize, BTreeMap<u32, String>)>,
    /// 하는 중인 일: 항목 자리와 그 안의 순서.
    working: HashMap<String, (usize, usize)>,
    /// 방금 보낸 명령. 같은 글의 훅이 오면 버림.
    command: Option<String>,
    /// 이번 차례에 직원이 말을 했는지.
    spoke: bool,
    /// 지금 하는 일과 지금 차례가 시작한 항목 자리. 일하는 중에 말을 더 하면 한 일이 여러 차례임.
    work: usize,
    turn: usize,
    /// 차례를 마쳤고 새 말이 없음.
    over: bool,
    in_meeting: bool,
    turns: u64,
    taken: bool,
}

impl Chat {
    pub fn apply(&mut self, e: &Entry) {
        match e {
            Entry::Hook(h) => self.hook(h),
            Entry::Command { text } => {
                self.items.push(Item::Command { text: text.clone() });
                self.command = Some(text.clone());
            }
            Entry::Asked { id, ask } => self.items.push(Item::Asked {
                id: *id,
                ask: ask.clone(),
                answer: None,
            }),
            Entry::Answered { id, answer: given } => {
                for item in self.items.iter_mut().rev() {
                    if let Item::Asked { id: i, answer, .. } = item
                        && i == id
                    {
                        *answer = Some(given.clone());
                        break;
                    }
                }
                if matches!(given, Answered::Denied { .. }) {
                    self.deny_step(*id);
                }
            }
            Entry::Notice { text } => self.items.push(Item::Notice { text: text.clone() }),
            Entry::Taken => {
                self.taken = true;
                if let Some(at) = self.waiting_report()
                    && let Item::Report { taken, .. } = &mut self.items[at]
                {
                    *taken = true;
                }
            }
        }
    }

    /// 사람이 아직 받지 않은 보고서와, 그 일을 하는 동안 앱이 본 것.
    pub fn report(&self) -> Option<(&WorkReport, &Seen)> {
        match &self.items[self.waiting_report()?] {
            Item::Report { report, seen, .. } => Some((report, seen)),
            _ => None,
        }
    }

    /// 보고서에 말로 답했으면 더 기다리지 않음. 그 사이의 회의는 답이 아님.
    fn waiting_report(&self) -> Option<usize> {
        let stop = |i: &Item| matches!(i, Item::Me { .. } | Item::Report { .. });
        let at = self.items.iter().rposition(stop)?;
        matches!(self.items[at], Item::Report { taken: false, .. }).then_some(at)
    }

    /// 회의를 빼고 지금까지 마친 차례의 수.
    pub fn turns(&self) -> u64 {
        self.turns
    }

    /// 마지막으로 마친 일의 보고를 사람이 받았는지.
    pub fn is_taken(&self) -> bool {
        self.taken
    }

    /// 아직 답하지 않은 가장 오래된 결재 요청.
    pub fn open_ask(&self) -> Option<AskId> {
        self.items.iter().find_map(|i| match i {
            Item::Asked {
                id, answer: None, ..
            } => Some(*id),
            _ => None,
        })
    }

    fn hook(&mut self, h: &Hook) {
        match h {
            Hook::Prompt { text } => {
                self.end_turn();
                self.taken = false;
                if std::mem::take(&mut self.over) && !is_rewrite(text) {
                    self.work = self.items.len();
                }
                self.turn = self.items.len();
                self.in_meeting = is_meeting(text);
                if self.in_meeting {
                    let text = "회의에서 차례를 받았어요".into();
                    self.items.push(Item::Notice { text });
                } else if self.command.take().as_ref() != Some(text) {
                    self.items.push(Item::Me { text: text.clone() });
                }
            }
            Hook::Said {
                message_id,
                index,
                done: last,
                delta,
            } => {
                self.spoke = true;
                let next = self.items.len();
                let (at, parts) = self
                    .talking
                    .entry(message_id.clone())
                    .or_insert_with(|| (next, BTreeMap::new()));
                parts.insert(*index, delta.clone());
                let (at, all) = (*at, parts.values().map(String::as_str).collect::<String>());
                if at == next {
                    self.items.push(Item::Said {
                        text: String::new(),
                        done: false,
                    });
                }
                if let Item::Said { text, done } = &mut self.items[at] {
                    *text = all;
                    *done |= last;
                }
            }
            Hook::ToolStarted { id, tool, target } => {
                if !matches!(self.items.last(), Some(Item::Did { .. })) {
                    self.items.push(Item::Did { steps: vec![] });
                }
                let at = self.items.len() - 1;
                if let Item::Did { steps } = &mut self.items[at] {
                    self.working.insert(id.clone(), (at, steps.len()));
                    steps.push(Step {
                        tool: tool.clone(),
                        target: target.clone(),
                        done: false,
                        denied: false,
                        worked: None,
                    });
                }
            }
            Hook::ToolFinished { id, worked } => {
                if let Some((item, step)) = self.working.remove(id) {
                    self.finish_step((item, step));
                    if let Item::Did { steps } = &mut self.items[item] {
                        steps[step].worked = *worked;
                    }
                }
            }
            Hook::Stopped { last } => {
                let silent = !self.spoke;
                self.end_turn();
                if let Some(text) = last.as_ref().filter(|_| silent) {
                    self.items.push(Item::Said {
                        text: text.clone(),
                        done: true,
                    });
                }
                if !self.in_meeting {
                    self.turns += 1;
                    self.find_report(last.as_deref());
                }
                (self.over, self.taken) = (true, false);
                self.turn = self.items.len();
            }
            Hook::Ask(_) | Hook::Other => {}
        }
    }

    /// 이번 차례의 마지막 말이 양식대로면 보고서로 바꿈.
    fn find_report(&mut self, last: Option<&str>) {
        let said = |i: &Item| matches!(i, Item::Said { .. });
        let at = self
            .items
            .iter()
            .rposition(said)
            .filter(|n| *n >= self.turn);
        let said = at.and_then(|n| match &self.items[n] {
            Item::Said { text, .. } => Some(text.trim()),
            _ => None,
        });
        let Some(report) = last.or(said).and_then(WorkReport::read) else {
            return;
        };
        let same = said
            .is_some_and(|s| last.is_none_or(|l| l.contains(s)) || WorkReport::read(s).is_some());
        let item = Item::Report {
            report,
            seen: Seen::new(&self.items[self.work..]),
            taken: false,
        };
        match at.filter(|_| same) {
            Some(n) => self.items[n] = item,
            None => self.items.push(item),
        }
    }

    /// 결재 요청에는 일의 번호가 없어 도구와 대상으로 찾음.
    fn deny_step(&mut self, id: AskId) {
        let ask = self.items.iter().rev().find_map(|i| match i {
            Item::Asked { id: i, ask, .. } if *i == id => Some(ask),
            _ => None,
        });
        let Some(ask) = ask else { return };
        let step = |(item, step): (usize, usize)| match &self.items[item] {
            Item::Did { steps } => steps.get(step),
            _ => None,
        };
        let same = self.working.iter().filter_map(|(key, spot)| {
            let s = step(*spot).filter(|s| s.tool == ask.tool)?;
            Some((ask.target() == Some(&s.target), *spot, key.clone()))
        });
        let Some((_, (item, step), key)) = same.max() else {
            return;
        };
        self.working.remove(&key);
        self.finish_step((item, step));
        if let Item::Did { steps } = &mut self.items[item] {
            steps[step].denied = true;
        }
    }

    fn finish_step(&mut self, (item, step): (usize, usize)) {
        if let Item::Did { steps } = &mut self.items[item] {
            steps[step].done = true;
        }
    }

    fn end_turn(&mut self) {
        for (at, _) in std::mem::take(&mut self.talking).into_values() {
            if let Item::Said { done, .. } = &mut self.items[at] {
                *done = true;
            }
        }
        for spot in std::mem::take(&mut self.working).into_values() {
            self.finish_step(spot);
        }
        self.spoke = false;
    }
}

#[cfg(test)]
mod tests;
