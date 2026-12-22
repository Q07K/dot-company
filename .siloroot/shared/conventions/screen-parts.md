---
type: convention
status: 사용 중
created: 2026-12-22
related: [shared/decisions/office-layout.md, shared/design/office-screen.md]
---

# 화면 부품

새 화면도 같은 회사로 보이게 하는 약속. 정답은 `shared/design/images/`의 시안.

## 바탕

- 위: 앱 이름 띠와 방 고르기(사무실, 도구실), 그 아래 층 띠. 가운데: 사무실. 오른쪽: 종이 칸 하나(목록, 채팅, 회의실, 채용, 회사 들이기)
- 도구실은 회사와 상관없는 방이라 층 띠와 사무실 없이 종이 칸 둘로 그림
- 빈 화면에도 사무실을 그림. 글 한 줄만 있는 화면을 만들지 않음
- 아직 되지 않는 기능의 탭이나 버튼은 그리지 않음

## 부품

- 색과 부품은 `theme.rs`에만 둠. 화면 코드에서 새 색을 만들지 않음

| 부품 | 쓰는 것 |
| --- | --- |
| 종이 칸 | `theme::sheet` |
| 작은 칸 | `theme::boxed` |
| 버튼 | `theme::button`. 초록은 앞으로 가는 일, 빨강은 결재와 보내기, 나머지는 밝은 색 |
| 고르는 칸 | `theme::check`. egui의 `checkbox`는 고르지 않아도 까맣게 보여 쓰지 않음 |
| 상태 꼬리표 | `theme::badge`. 빨강은 나를 기다리는 것과 막힌 것만 |
| 제목, 굵은 글, 작은 글 | `theme::title`, `theme::bold`, `theme::small` |
| 얼굴 | `office_view::portrait` |

## 픽셀

- 선은 3픽셀, 모서리는 둥글리지 않음
- 그림은 `art.rs`에서 만들고 정수배로만 키움. 사무실은 2배
- 글자 크기는 12, 15, 24만 씀

## 흔들리지 않게

- 올리거나 누르거나 상태가 바뀌어도 다른 것의 자리와 크기는 그대로 둠
- 버튼은 `theme::button`만 씀. egui의 `Button`은 누르는 순간 크기가 달라짐
- 잠깐 떴다 사라지는 알림은 사무실 위에 띄움. 줄을 끼워 넣어 아래를 밀지 않음
- 되묻는 말은 원래 있던 줄을 대신함
- 스크롤되는 칸은 `theme::keep_bar_room`으로 막대 자리를 늘 비워 둠
- 시험: `shell/still_tests.rs`. 새 화면은 `screens()`에 더함
