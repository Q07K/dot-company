//! 직원. 앱이 보관하고, 실행 중인 에이전트는 herdr-core가 맡음.

use crate::{report::FORM, tools::ToolId};
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

/// `a-z 0-9 -`, 1~24자. herdr 터미널 이름과 파일 이름에 그대로 쓰임.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct EmployeeId(String);

impl EmployeeId {
    pub fn new(s: &str) -> Option<Self> {
        let ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
        ((1..=24).contains(&s.len()) && s.bytes().all(ok)).then(|| Self(s.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn terminal_name(&self) -> String {
        format!("dot-{}", self.0)
    }
}

impl TryFrom<String> for EmployeeId {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        Self::new(&s).ok_or_else(|| format!("직원 아이디가 아님: {s}"))
    }
}

impl fmt::Display for EmployeeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 직무. 회사마다 따로 두고 이름이 겹치지 않음. 지시 글의 원본은 여기 하나임.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    pub name: String,
    pub text: String,
}

impl Job {
    /// 새 회사가 처음 갖는 직무.
    pub fn basics() -> Vec<Self> {
        let all = [
            (
                "개발자",
                "요청받은 범위만 고친다.\n고친 뒤에는 테스트를 돌린다.\n막히면 추측하지 말고 물어본다.",
            ),
            (
                "기획자",
                "무엇을 왜 하는지부터 정리한다.\n정할 것은 고를 수 있게 둘이나 셋으로 나눠 묻는다.\n시키지 않으면 파일을 고치지 않는다.",
            ),
            (
                "조사원",
                "확인한 것과 추측한 것을 나눠 적는다.\n어디에서 봤는지 함께 적는다.\n시키지 않으면 파일을 고치지 않는다.",
            ),
        ];
        let job = |(name, text): (&str, &str)| Self {
            name: name.into(),
            text: text.into(),
        };
        all.map(job).into()
    }
}

/// 무엇으로 일하는지. `model`은 사용자가 띄운 모델의 아이디이고, 없으면 도구의 모델.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Work {
    pub tool: ToolId,
    pub model: Option<String>,
    /// 도구의 모델 가운데 고른 것의 이름. 없으면 도구의 설정을 따름.
    #[serde(default)]
    pub engine: Option<String>,
    /// 사고 수준. 도구가 받는 말 그대로임. 없으면 도구의 설정을 따름.
    #[serde(default)]
    pub effort: Option<String>,
}

impl Work {
    /// 하던 대화를 이어 갈 수 있는지. 다른 도구의 대화는 이어 갈 수 없고,
    /// 지난 대화가 내 모델과 도구의 모델 사이를 저절로 넘어가지 않게 함.
    pub fn same_talk(&self, other: &Work) -> bool {
        (&self.tool, &self.model) == (&other.tool, &other.model)
    }
}

/// 사람이 정하는 것.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub look: usize,
    pub role: String,
    pub dept: String,
    pub tool: ToolId,
    pub model: Option<String>,
    pub engine: Option<String>,
    pub effort: Option<String>,
    pub ask_always: bool,
}

impl Profile {
    pub fn work(&self) -> Work {
        Work {
            tool: self.tool.clone(),
            model: self.model.clone(),
            engine: self.engine.clone(),
            effort: self.effort.clone(),
        }
    }
}

/// 해고한 직원. 아이디를 다시 쓰면 새 직원이 옛 대화를 이어받으므로 남겨 둠.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Former {
    pub id: EmployeeId,
    pub name: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Employee {
    pub id: EmployeeId,
    pub name: String,
    /// 몇 번째 모습인지. 고르지 않던 때에 채용한 직원은 읽을 때 명부의 차례로 채움.
    #[serde(default)]
    pub look: Option<usize>,
    /// 직무의 이름. 지시 글은 회사의 `Job`에 있음.
    pub role: String,
    #[serde(default)]
    pub dept: String,
    /// 고치거나 실행할 때마다 물음. 아니면 도구의 설정을 따름.
    #[serde(default)]
    pub ask_always: bool,
    /// 무엇으로 일하는지. 없던 때에 채용한 직원은 Claude Code임.
    #[serde(default)]
    pub tool: ToolId,
    /// 사용자가 띄운 모델의 아이디. 없으면 도구의 모델.
    #[serde(default)]
    pub model: Option<String>,
    /// 도구의 모델 가운데 고른 것의 이름. 없으면 도구의 설정을 따름.
    #[serde(default)]
    pub engine: Option<String>,
    /// 사고 수준. 없으면 도구의 설정을 따름.
    #[serde(default)]
    pub effort: Option<String>,
    /// 일하는 중에 바꾼 것. 퇴근하면 지금 것이 됨.
    #[serde(default)]
    pub next: Option<Work>,
    /// 도구의 대화 번호.
    pub session: Uuid,
    /// 한 번도 말하지 않은 대화는 이어 갈 수 없음.
    pub has_talked: bool,
    pub hook_token: String,
    /// 마지막으로 출근할 때 알려 준 훅 포트.
    #[serde(default)]
    pub hook_port: Option<u16>,
}

impl Employee {
    pub fn new(id: EmployeeId, name: String, role: String) -> Self {
        Self {
            id,
            name,
            look: Some(0),
            role,
            dept: String::new(),
            ask_always: false,
            tool: ToolId::default(),
            model: None,
            engine: None,
            effort: None,
            next: None,
            session: Uuid::new_v4(),
            has_talked: false,
            hook_token: Uuid::new_v4().simple().to_string(),
            hook_port: None,
        }
    }

    pub fn look(&self) -> usize {
        self.look.unwrap_or(0)
    }

    pub fn work(&self) -> Work {
        Work {
            tool: self.tool.clone(),
            model: self.model.clone(),
            engine: self.engine.clone(),
            effort: self.effort.clone(),
        }
    }

    /// 지금 쓰는 것과 다음에 쓸 것.
    pub fn works(&self) -> impl Iterator<Item = Work> {
        [Some(self.work()), self.next.clone()].into_iter().flatten()
    }

    /// 사람이 정해 둔 것. 도구, 모델, 사고 수준은 다음 출근에 쓸 것임.
    pub fn profile(&self) -> Profile {
        let work = self.next.clone().unwrap_or_else(|| self.work());
        Profile {
            name: self.name.clone(),
            look: self.look(),
            role: self.role.clone(),
            dept: self.dept.clone(),
            tool: work.tool,
            model: work.model,
            engine: work.engine,
            effort: work.effort,
            ask_always: self.ask_always,
        }
    }

    /// 도구, 모델, 사고 수준은 `next`에 둠.
    pub fn set(&mut self, p: Profile) {
        let work = p.work();
        self.name = p.name;
        self.look = Some(p.look);
        self.role = p.role;
        self.dept = p.dept;
        self.ask_always = p.ask_always;
        self.next = Some(work).filter(|w| *w != self.work());
    }

    /// 바꾼 것으로 넘어감. 대화를 이어 갈 수 없으면 새 대화로 시작함.
    pub fn move_on(&mut self) {
        let Some(w) = self.next.take() else { return };
        if !w.same_talk(&self.work()) {
            self.start_over();
        }
        (self.tool, self.model) = (w.tool, w.model);
        (self.engine, self.effort) = (w.engine, w.effort);
    }

    /// 지난 대화를 잇지 않게 함.
    pub fn start_over(&mut self) {
        self.session = Uuid::new_v4();
        self.has_talked = false;
    }
}

/// 도구에 알려 줄 이름과 직무. `job`은 직무의 지시 글, `notes`는 회사 직원 모두에게 알릴 것.
pub fn role_text(e: &Employee, job: &str, notes: &str) -> String {
    let mut role = format!(
        "당신의 이름은 {}이고 직무는 {}입니다. 사용자는 당신에게 일을 맡기는 사장입니다.\n",
        e.name, e.role
    );
    if !e.dept.trim().is_empty() {
        role += &format!("부서는 {}입니다.\n", e.dept.trim());
    }
    for (title, text) in [("직무에서 지킬 것", job), ("모두에게 알릴 것", notes)] {
        if !text.trim().is_empty() {
            role += &format!("\n# {title}\n\n{}\n", text.trim());
        }
    }
    // 양식의 제목이 뒤의 글과 섞이지 않게 맨 끝에 둠
    role + &format!("\n# 업무 보고\n\n{FORM}")
}

/// 열쇠가 로그에 찍히지 않게 함.
impl fmt::Debug for Employee {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Employee")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("session", &self.session)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
