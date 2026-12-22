---
type: design
status: 제안
created: 2026-12-22
related: [shared/ideas/pixel-company.md, shared/design/herdr-analysis.md, shared/requirements/first-version.md]
tags: [컨셉]
---

# 회사와 herdr 대응표

회사 화면의 말이 herdr-core의 무엇인지 정함. `shared/ideas/pixel-company.md`의 컨셉을 기능에 잇는 문서임.

## 대응표

| 회사 | herdr-core | 첫 버전 |
| --- | --- | --- |
| 직원 | herdr에 없음. 앱의 명부에 둠: `shared/design/employee-management.md` | 포함 |
| 채용 | herdr에 없음. 앱의 명부에 넣음 | 포함 |
| 출근 | 도구 명령으로 터미널 시작 | 포함 |
| 업무 지시 | 터미널에 글 보내기 | 포함 |
| 결재 요청 | `blocked` 상태 | 포함 |
| 보고 | herdr에 없음. 앱이 만듦: `shared/design/report.md` | 포함 |
| 회의 | 말 보내기만 있음. 진행은 앱이 맡음: `shared/design/meeting.md` | 포함 여부 미정 |
| 층(회사) | 세션(`HC_SESSION`) 하나. `shared/design/floors.md` | 포함 |
| 부서 | 라벨 | 포함 |
| 팀장과 팀원 | 부모와 자식 터미널 | 표시만 |
| 퇴근 | 터미널 종료 | 포함 |
| 지사 | SSH로 연결한 다른 컴퓨터 | 나중 |

## 상태와 캐릭터 모습

| herdr 상태 | 회사에서 | 캐릭터 |
| --- | --- | --- |
| `working` | 업무 중 | 책상에서 타자 |
| `idle` | 대기 | 쉬는 곳에 앉음 |
| `done` | 업무 완료 | 서류를 들고 내 자리로 옴 |
| `blocked` | 결재 요청 | 손을 들고 말풍선 |
| `error` | 문제 발생 | 머리 위 느낌표 |
| 보고 없음 | 상태 모름 | 물음표. 업무 중으로 꾸미지 않음 |

## 지킬 것

- 화면은 herdr가 알려 준 사실만 보여 줌. 모르는 상태를 그럴듯하게 꾸미지 않음
- 앱이 알아서 결재를 허용하지 않음. 답은 항상 사람이 함
    - 채팅의 허용, 거절 버튼으로 답함: `shared/decisions/chat-first.md`
    - 터미널에 키를 대신 넣어 답하지 않음
    - 까닭: 에이전트마다 질문 모양과 답하는 키가 다름. 잘못 누르면 위험한 명령이 허용됨
- 퇴근은 되돌릴 수 없으니 누르기 전에 확인함

## 정해야 할 것

- 끝난 직원을 화면에 얼마나 남길지
- 셸이나 개발 서버처럼 에이전트가 아닌 터미널을 보여 줄지. 제안: 직원이 아니라 "장비"로 따로 표시
