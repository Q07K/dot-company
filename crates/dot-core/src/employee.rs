//! 직원. 앱이 보관하고, 실행 중인 에이전트는 herdr-core가 맡음.

use crate::tools::ToolId;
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

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Employee {
    pub id: EmployeeId,
    pub name: String,
    pub role: String,
    /// 무엇으로 일하는지. 없던 때에 채용한 직원은 Claude Code임.
    #[serde(default)]
    pub tool: ToolId,
    /// 사용자가 띄운 모델의 아이디. 없으면 도구의 모델.
    #[serde(default)]
    pub model: Option<String>,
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
            role,
            tool: ToolId::default(),
            model: None,
            session: Uuid::new_v4(),
            has_talked: false,
            hook_token: Uuid::new_v4().simple().to_string(),
            hook_port: None,
        }
    }
}

/// 도구에 알려 줄 이름과 직무. `notes`는 회사 직원 모두에게 알릴 것.
pub fn role_text(e: &Employee, notes: &str) -> String {
    let mut role = format!(
        "당신의 이름은 {}이고 직무는 {}입니다. 사용자는 당신에게 일을 맡기는 사장입니다.\n",
        e.name, e.role
    );
    if !notes.trim().is_empty() {
        role += &format!("\n# 모두에게 알릴 것\n\n{}\n", notes.trim());
    }
    role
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
