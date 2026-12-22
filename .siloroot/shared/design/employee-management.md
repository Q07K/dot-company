---
type: design
status: 제안
created: 2026-12-22
related: [shared/design/tool-connections.md, shared/design/company-mapping.md, shared/design/herdr-analysis.md, shared/design/report.md, shared/requirements/first-version.md]
tags: [직원, herdr]
---

# 직원(에이전트) 만들기와 관리

herdr에서 에이전트가 만들어지는 방법과, GUI가 그것을 직원으로 관리하는 방법을 정함.

## herdr에서 에이전트가 만들어지는 방법

- herdr에는 "에이전트"를 따로 등록하는 곳이 없음
- 터미널을 하나 열고 그 안에서 Claude Code 같은 프로그램을 실행하면 에이전트가 됨
- 여는 방법은 둘

| 방법 | 예 | 특징 |
| --- | --- | --- |
| 명령 바로 실행 | `hc run --bg --name fix claude "할 일"` | 역할 지시를 매번 써야 함 |
| 템플릿으로 실행 | `hc run --bg --name review reviewer "할 일"` | 실행 명령과 역할 지시를 파일로 저장해 둠 |

- 템플릿으로 시작하면 core가 준비 신호를 기다렸다가 첫 업무를 넣음
- 터미널이 끝나면 에이전트도 끝남. herdr에는 이름, 역할, 모습이 계속 남는 "사람"이 없음

## 직원과 터미널을 나눔

사용자가 첫 버전 범위와 함께 확정함(2026-12-22).

| | 직원 | 터미널 |
| --- | --- | --- |
| 무엇 | 이름, 모습, 직무, 도구, 회사(층), 부서 | 실제로 실행 중인 에이전트 |
| 어디에 | Dot Company가 보관 | herdr-core가 보관 |
| 언제까지 | 해고할 때까지 | 퇴근할 때까지 |

- 직원 한 명에 터미널은 최대 하나
- 한글 이름은 직원 쪽에 둠. herdr 터미널 이름은 영문만 되므로 `dot-ssuk` 같은 아이디를 씀

## 직원의 하루

| 하는 일 | GUI가 하는 일 | herdr |
| --- | --- | --- |
| 채용 | 직원을 명부에 넣음 | 없음 |
| 출근 | 역할 파일과 훅 설정을 쓰고, 도구 명령으로 터미널을 엶 | `terminal.run` |
| 업무 지시 | 글을 보냄 | `terminal.send` |
| 상태 | 변화를 받아 캐릭터에 반영 | `events.subscribe` |
| 퇴근 | 확인을 받고 터미널을 끝냄. 명부에는 남음 | `terminal.kill` |
| 해고 | 명부와 역할 파일을 지움 | 없음 |

- herdr 템플릿은 쓰지 않음. Claude Code의 역할 파일 옵션으로 충분하고, 사용자의 herdr 설정 폴더를 건드리지 않음
- 역할 파일은 앱이 직무와 회사의 "모두에게 알릴 것"을 합쳐 만듦. 직무 원본은 앱에 하나만 둠
- 직무를 고치면 다음 출근부터 적용됨
- 앱을 다시 켜면 터미널 이름(`dot-<아이디>`)으로 직원과 터미널을 다시 이음
- 처음 쓰는 폴더에서는 Claude Code가 폴더를 믿는지 먼저 물음
    - 그동안 상태를 보고하지 않고, 첫 업무도 전달되지 않음(`first_message.sent: false`). 기술 시험에서 확인함
    - 앱은 "첫 출근 확인 필요"로 보여 주고 터미널을 열어 사람이 답하게 함. 답한 뒤 첫 업무를 다시 보냄
- 앱 밖에서 시작한 에이전트는 "외부 인력"으로 보여 주고, 명부에 넣을지 물음

## 실행해서 확인할 것

- [x] 다시 출근할 때 대화 잇기: Claude Code는 `--session-id`로 시작하고 `--resume`으로 이어짐. 퇴근한 뒤 다시 출근해도 앞의 말을 기억함
- [x] 다시 출근할 때 대화 잇기: Codex는 `resume <대화 번호>`로 이어짐
- [x] 결재 기준을 실행 옵션으로 바꾸기: Claude Code는 `--permission-mode`로 됨. "매번 묻기"는 `manual`. 옵션을 주지 않으면 사용자의 원래 설정을 따름
- [ ] Codex의 결재 기준 옵션: "매번 묻기"는 `--ask-for-approval on-request --sandbox read-only`로 넣음. 진짜 Codex에서 어떤 일까지 묻는지는 확인하지 않음
- [x] Windows에서 템플릿 실행에 필요한 `sh`: 기본 설정에서는 실패함. 해결 방법은 `shared/issues/sh-not-on-path.md`
