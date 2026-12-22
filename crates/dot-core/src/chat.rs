//! 훅을 사람이 읽는 채팅으로 바꿈. 저장된 기록을 다시 적용해도 같은 채팅이 나옴.

use crate::{
    claude::{Ask, Hook},
    hooks::AskId,
    meeting::is_meeting,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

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
        }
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
                if is_meeting(text) {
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
                    });
                }
            }
            Hook::ToolFinished { id } => {
                if let Some(spot) = self.working.remove(id) {
                    self.finish_step(spot);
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
            }
            Hook::Ask(_) | Hook::Other => {}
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
