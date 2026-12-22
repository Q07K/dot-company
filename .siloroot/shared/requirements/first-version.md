---
type: requirement
status: 진행 중
created: 2026-12-22
related: [shared/ideas/pixel-company.md, shared/design/tool-connections.md, shared/design/company-mapping.md, shared/decisions/rust-egui.md, shared/decisions/runtime-herdr-core.md]
---

# 첫 버전: 직원을 뽑고 일을 맡기는 회사

범위는 사용자가 확정함(2026-12-22). 그 뒤에 사용자가 프로젝트마다 층을 나누도록 정함: `shared/decisions/floors-as-companies.md`.

## 문제

- 에이전트를 여럿 돌리면 누가 나를 기다리는지 놓침
- 터미널 목록만으로는 누가 무슨 역할인지 알기 어려움
- 도구의 로그인이 풀리거나 한도가 차면 에이전트가 말없이 멈춤

## 목표와 비목표

- 목표:
    - 프로젝트마다 한 층을 쓰고, 층마다 완전히 다른 회사로 관리함(사용자 결정, 2026-12-22)
    - 직무를 골라 직원을 채용함
    - 직원에게 업무를 지시함
    - 사무실에서 직원마다 지금 상태를 봄
    - 업무가 끝나면 정돈된 보고를 받음
    - 나를 기다리는 직원을 결재함에 모아 봄
    - 직원을 누르면 바로 채팅이 열림. 터미널은 최대한 보지 않음(사용자 결정, 2026-12-22)
    - 보고서를 들고 온 직원만 채팅 대신 보고서가 열림(사용자 결정, 2026-12-22)
    - 채팅에서 내장 명령을 포함해 도구의 모든 명령을 씀(사용자 결정, 2026-12-22)
    - 도구실에서 도구(Claude Code, Codex, 직접 적은 명령)를 연결하고 상태를 봄. 시안의 기능을 모두 넣음(사용자 결정, 2026-12-22)
- 비목표:
    - 회의 결론을 업무로 나눠 맡기기. 회의와 검토 보고서까지만 첫 버전에 넣음(사용자 요청으로 당김, 2026-12-22)
    - 사무실 꾸미기
    - 다른 컴퓨터(지사)
    - 휴대폰 화면
    - 사람이 누르지 않았는데 앱이 결재를 허용하기
    - 앱이 비밀번호, 토큰, API 키를 받거나 저장하기
    - 앱이 도구를 대신 설치하거나 업데이트하기. 방법만 보여 줌
- 성공 기준:
    - Windows에서 Claude Code 직원 3명을 동시에 돌리고, 결재 요청이 결재함에 뜸
    - Claude Code 직원에게 업무를 맡기고, 결재하고, 보고받을 때까지 터미널을 한 번도 열지 않음
    - 채팅에서 `/`로 모든 명령을 찾고 실행함
    - 두 층에서 직원을 동시에 돌려도 직원, 대화, 결재가 섞이지 않고, 다른 층에서 기다리는 일이 몇 건인지 보임
    - 앱을 껐다 켜도 직원과 지난 대화가 그대로 있음
    - 채팅과 도구 화면에 한글을 입력할 수 있음
    - Codex 직원도 업무를 받고 보고서를 가져옴. 채팅과 결재도 됨
    - 로그인이 풀리면 도구실에 이유가 보이고, 거기서 로그인해 다시 일하게 할 수 있음
    - 목록에 없는 도구를 명령으로 연결해 직원으로 출근시킬 수 있음

## 화면

| 화면 | 첫 버전 | 시안 |
| --- | --- | --- |
| 사무실 | 모두 | 확정 |
| 건물 | 회사 들이기, 층 옮겨 다니기, 회사 정보, 문 닫기 | 있음 |
| 인사팀 | 모두. 직원마다 모델과 사고 수준을 고름 | 확정 |
| 보고받기 | "회의에 올리기"를 뺀 나머지. 직원의 마지막 말에서 보고서를 읽음 | 있음 |
| 테마 관리 | 회사마다 테마를 고르고, 복사해 고치고, 참고 그림으로 만듦(사용자 요청, 2026-12-22) | 확정 |
| 도구실 | 모두. 도구의 사용 한도도 보임 | 확정 |
| 직원 채팅 | 모두. 터미널은 도구 화면이 필요한 명령과 채팅을 못 만드는 도구에만 | 있음 |
| 결재함 | 서류를 한 장씩 보고 허용, 거절, 나중에로 답함 | 있음 |
| 첫 실행 | 도구 연결과 첫 직원 채용 안내 | 있음 |
| 회의실 | 소집, 직원끼리 회의, 내 의견 더하기, 검토 보고서 | 있음 |
| 전체 공지 | 출근한 직원 모두에게 한 번에 알림. 고르면 나중에 출근하는 직원에게도 | 없음 |

## 순서

1. 기술 시험: herdr-core 연결, 터미널 표시, 한글 입력, 캐릭터 하나, 자원 사용량. 통과함(2026-12-22)
2. 남은 화면 시안: 결재함, 첫 실행, 건물과 층
3. 구현 계획과 구현

## 거쳐 온 길

| 종류 | 문서 |
| --- | --- |
| 아이디어 | `shared/ideas/pixel-company.md` |
| 결정 | `shared/decisions/rust-egui.md`, `shared/decisions/runtime-herdr-core.md`, `shared/decisions/office-layout.md`, `shared/decisions/chat-first.md`, `shared/decisions/floors-as-companies.md` |
| 설계 | `shared/design/company-mapping.md`, `shared/design/herdr-core-api.md`, `shared/design/office-screen.md`, `shared/design/employee-chat.md`, `shared/design/employee-management.md`, `shared/design/report.md`, `shared/design/tool-connections.md`, `shared/design/local-models.md`, `shared/design/approval-inbox.md`, `shared/design/first-run.md`, `shared/design/floors.md`, `shared/design/meeting.md` |
| 구현 계획 | `shared/plans/01-floors-and-chat.md` |
| 이슈 | `shared/issues/sh-not-on-path.md`, `shared/issues/trial-trusted-hooks.md`, `shared/issues/terminal-lines-shifted.md` |

## 결과

아직 없음.
