---
type: idea
status: 진행 중
created: 2026-12-22
related: [shared/design/company-mapping.md, shared/requirements/first-version.md, shared/design/report.md, shared/design/meeting.md, shared/design/employee-management.md, shared/decisions/office-layout.md]
tags: [컨셉]
---

# 픽셀 그래픽 회사

AI 에이전트를 픽셀 그래픽 회사의 직원으로 보여 주는 herdr GUI.

## 왜

- herdr는 에이전트를 터미널 목록으로 보여 줌
- 회사 모습이면 누가 일하고 누가 나를 기다리는지 한눈에 볼 수 있음

## 비슷한 것

| 이름 | 무엇 |
| --- | --- |
| [Pixel Agents](https://github.com/pixel-agents-hq/pixel-agents) | 에이전트가 픽셀 사무실 캐릭터로 나옴. 사무실 편집, 내장 터미널, 휴대폰 화면. 지금은 Claude Code만 지원 |
| [Herdr 모드 갤러리](https://herdr.dev/mods/) | Agent Pixel Office, Pixel HQ 등 사무실 모드가 여럿 있음. 공식 앱 안에서 돎 |

- "책상에 앉은 에이전트"만으로는 다르지 않음

## 제안하는 차이

- 구경하는 사무실이 아니라 **사장으로 운영하는 회사**
- 중심은 채용, 업무 지시, 결재
- herdr-core 위에 올려 Claude Code 하나에 묶이지 않음

## 정한 것

| 항목 | 내용 | 정한 사람 | 날짜 |
| --- | --- | --- | --- |
| 컨셉 | 픽셀 그래픽 회사 | 사용자 | 2026-12-22 |
| 이름 | `dot-company` | 사용자 | 2026-12-22 |
| 공개 | 오픈소스, GitHub | 사용자 | 2026-12-22 |
| 중심 | 직원들이 일하는 사무실. 일하는 동안 계속 보임 | 사용자 | 2026-12-22 |
| 사무실 화면 | 회사 전체가 한눈에 보이는 도면. 한 공간으로 트고 낮은 칸막이로 구역을 나눔. `shared/decisions/office-layout.md` | 사용자 | 2026-12-22 |
| 보고 | 직원이 나에게 와서 정돈된 내용으로 보고함: `shared/design/report.md` | 사용자 | 2026-12-22 |
| 회의실 | 작은 방. 직원끼리 이야기해 방향을 정하고 내가 의견을 더함: `shared/design/meeting.md` | 사용자 | 2026-12-22 |

## 아직 제안인 것

- 라이선스 Apache 2.0
