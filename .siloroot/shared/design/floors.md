---
type: design
status: 제안
created: 2026-12-22
related: [shared/decisions/floors-as-companies.md, shared/requirements/first-version.md, shared/design/office-screen.md, shared/design/tool-connections.md, shared/design/employee-management.md]
tags: [층, 회사, 화면]
---

# 건물과 층

프로젝트마다 한 층을 쓰고, 층마다 다른 회사임. 까닭은 `shared/decisions/floors-as-companies.md`에 있음.

## 건물

![건물](images/building.png)

- 앱을 켜면 마지막에 있던 층이 열림. 회사가 둘 이상이면 "건물 보기"로 이 화면에 옴
- 층마다 이름, 직원 수, 업무 중인 수, 기다리는 일의 수만 보임. 누가 무엇을 기다리는지는 들어가야 보임
- 새 회사는 맨 위층에 생김. 층 번호는 바뀌지 않음

## 한 층

![한 층](images/floor-office.png)

- 배치는 확정된 사무실(`shared/decisions/office-layout.md`) 그대로임
- 위쪽 메뉴(사무실, 회의실, 인사팀, 결재함)와 오른쪽 목록은 모두 이 회사 것만 보임
- 엘리베이터 버튼에 다른 층의 기다리는 일 수가 붙음

## 회사 정보

![회사 정보](images/company-info.png)

## 섞이지 않게 하는 방법

| 나누는 것 | 방법 |
| --- | --- |
| 직원과 터미널 | 층마다 herdr 세션 하나. 직원이 다른 층 직원을 보거나 말을 걸 수 없음 |
| 대화, 보고, 직원 명부 | 층마다 저장 폴더 하나 |
| 채팅과 결재 | 층마다 훅 서버 하나. 열쇠도 직원마다 다름 |
| 일하는 폴더 | 층마다 하나. 다른 층이 쓰는 폴더는 고를 수 없음 |
| 알릴 것 | 그 층 직원에게만 전함 |

- 한 층에 문제가 생겨도 다른 층은 계속 일함
- 문을 닫으면 직원이 모두 퇴근하고 층이 빔. 대화, 보고, 폴더는 지우지 않음. 다시 열 수 있음

## 계정

제안: 회사마다 고르게 함. 처음에는 이 컴퓨터의 계정을 같이 씀.

| 고르는 것 | 결과 |
| --- | --- |
| 이 컴퓨터의 계정을 같이 씀 | 로그인을 다시 하지 않음. 사용 한도와 개인 설정, 전역 지침을 모든 층이 같이 씀 |
| 이 회사만 쓰는 계정 | 층마다 로그인함. 로그인, 설정, 대화 기록, 한도가 나뉨 |

- 방법: Claude Code는 `CLAUDE_CONFIG_DIR`, Codex는 `CODEX_HOME`을 층마다 다르게 줌. Claude Code는 계정을 나누는 방법으로 공식 문서에 있음
- Codex는 폴더를 나누면 로그인도 나뉘는 것을 확인함(2026-12-22)
- Windows 환경 변수에 `CLAUDE_CODE_OAUTH_TOKEN`이 있으면 폴더를 나눠도 그 토큰이 쓰일 수 있음. 따로 쓰는 층에서는 이 변수를 빼고 시작해야 함
- 도중에 계정을 바꾸면 도구의 지난 대화를 이어 갈 수 없음. 앱의 채팅 기록은 남음

## 실행해서 확인할 것

- [x] herdr 세션을 나누면 서로 안 보이는지: 안 보임. 이름이 같아도 됨
- [ ] 층마다 다른 Claude 계정으로 로그인해 함께 일하기
- [ ] 직원을 열 때 환경 변수를 빼는 방법

## 정할 것

- 한 층의 직원 여럿이 같은 파일을 동시에 고치면 서로 덮어쓸 수 있음. 직원마다 작업 폴더를 따로 만들지(Git worktree)는 사무실 구현 계획에서 정함
