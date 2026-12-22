---
type: design
status: 제안
created: 2026-12-22
related: [shared/decisions/office-layout.md, shared/design/company-mapping.md, shared/design/report.md, shared/design/meeting.md, shared/requirements/first-version.md]
tags: [화면]
---

# 사무실 화면

메인 화면이 어떻게 움직이는지 정함. 배치는 `shared/decisions/office-layout.md`에서 확정했고, 아래 규칙은 제안임.

## 직원이 있는 곳

캐릭터 모습은 `shared/design/company-mapping.md`를 따름.

| 상태 | 있는 곳 | 오른쪽 목록 |
| --- | --- | --- |
| 업무 중 | 자기 책상 | 일하는 중 |
| 결재 요청 | 자기 책상 | 나를 기다리는 일 |
| 보고 대기 | 내 자리 앞. 둘째부터는 손님 소파 쪽에 줄을 섬 | 나를 기다리는 일 |
| 회의 중 | 회의실. 책상 화면은 켜 둠 | 내 의견이 필요할 때만 |
| 대기 | 쉬는 곳 | 없음 |
| 문제 발생 | 자기 책상 | 나를 기다리는 일 |
| 상태 모름 | 자기 책상 | 일하는 중에 "상태 모름"으로 |
| 퇴근 | 화면에 없음. 책상 화면을 끔 | 없음 |

- 보고서 없이 업무가 끝나면 걸어오지 않음. 책상에서 "보고서 없음"을 보임
- 나를 기다리는 일은 오래 기다린 순서

## 자리

- 채용하면 부서 구역의 빈 책상을 하나 받음. 퇴근해도 자리는 그대로임
- 기본 책상은 12개: 개발팀 8개, 기획·조사팀 4개

## 직원이 12명을 넘으면

제안: **사무실을 오른쪽으로 넓힘**

- 부서 구역이 복도를 따라 하나씩 늘어남
- 화면을 끌거나 휠을 돌려 옆으로 이동함
- 나를 기다리는 일은 오른쪽 목록에 늘 다 나오므로, 화면 밖 직원도 놓치지 않음
- 화면 밖 직원은 목록을 누르면 그 자리로 이동함

| 다른 방법 | 고르지 않은 까닭 |
| --- | --- |
| 층을 나눔 | 층은 다른 회사를 뜻함(`shared/decisions/floors-as-companies.md`). 한 회사는 한 층에 둠 |
| 캐릭터를 더 작게 그림 | 상태를 알아보기 어려움 |
| 책상을 더 촘촘히 놓음 | 다시 좁아 보임 |

## 누르면

| 누른 것 | 열리는 것 |
| --- | --- |
| 일하거나 쉬는 직원 | 그 직원과의 채팅. `shared/design/employee-chat.md` |
| 결재를 기다리는 직원 | 채팅의 결재 요청 |
| 보고하러 온 직원 | 보고서 |
| 회의실 | 회의 |
| 빈 책상 | 채용 |

- 목록의 버튼도 같은 화면을 엶. 마우스로 캐릭터를 맞히지 않아도 모든 일을 할 수 있음

## 움직임

- 상태가 바뀌면 복도를 따라 걸어감. 목록은 걷기를 기다리지 않고 바로 바뀜
- 움직임 줄이기를 켜면 걷지 않고 바로 옮겨짐
- 창이 가려지거나 최소화되면 그리기를 멈춤

## 크기

- 픽셀 그림은 정수배로만 키움. 기본 2배
- 창이 커지면 그림을 키우지 않고 바닥이 더 보임
- 창이 작아지면 사무실을 옆으로 이동해서 봄. 오른쪽 목록은 줄이지 않음

## 이어지는 화면

| 화면 | 시안 | 설계 |
| --- | --- | --- |
| 보고받기 | [그림](images/report.png) | `shared/design/report.md` |
| 회의실 | [그림](images/meeting.png) | `shared/design/meeting.md` |
| 인사팀 | [그림](images/hiring.png) | `shared/design/employee-management.md` |
| 직원 채팅 | [그림](images/chat-office.png) | `shared/design/employee-chat.md` |
| 건물, 회사 정보 | [그림](images/building.png) | `shared/design/floors.md` |
| 결재함 | [그림](images/inbox-papers.png) | `shared/design/approval-inbox.md` |
| 직원이 없는 첫 실행 | [그림](images/first-run.png) | `shared/design/first-run.md` |

## 실행해서 확인할 것

- [x] egui에서 픽셀 그림이 흐려지지 않는지: 화면 배율 125%, 156%에서 또렷함. 물리 픽셀에 맞춰 그려야 함
- [x] 직원 12명이 움직일 때 사용량: 초당 8번 그리면 CPU 코어 하나의 0.5%, 메모리 약 300MB. GPU는 재지 않음. 빈 창에 가까운 화면도 300MB라 egui와 그래픽 드라이버 몫으로 보임
