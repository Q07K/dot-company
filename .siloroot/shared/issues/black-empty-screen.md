---
type: issue
status: 해결
created: 2026-12-22
related: [shared/architecture.md]
tags: [egui]
---

# 회사가 없을 때 첫 화면이 까맣게 나옴

## 겪은 일

- 앱을 처음 켜면 오른쪽이 까맣고, 어두운 글자가 거의 보이지 않음
- 직원이 없는 층, 여는 중인 층, 열지 못한 층, 앱을 켜는 순간도 같음

## 원인

- eframe은 `App::ui`에 바탕을 칠하지 않은 화면을 넘김. 채팅 화면만 바탕을 직접 칠하고 있었음
- 시험 도구(egui_kittest)는 바탕을 칠한 칸 안에 화면을 넣음. 그래서 시험과 그림에서는 멀쩡해 보임

## 해결

- 화면을 그리기 전에 `theme::background`로 전체를 칠함

## 다시 안 나게

- 시험: `empty_screens_have_a_background`
- `shell` 시험은 시험 도구가 칠하는 바탕을 투명하게 해 진짜 창과 같게 함(`like_window`)
- 이 시험은 화면 구석까지 덮는 불투명한 칠이 있는지 봄. 가운데가 그림이어도 통과하지 않음
