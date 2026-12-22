---
type: decision
status: 확정
created: 2026-12-22
related: [shared/design/herdr-core-api.md, shared/decisions/runtime-herdr-core.md]
tags: [Rust, egui]
---

# Rust와 egui로 만듦

## 맥락

- 사용자가 Rust로 만들기를 원함
- 픽셀 화면, 실제 터미널, 한글 입력을 한 앱에서 다뤄야 함
- 온종일 켜 두는 업무 도구임

## 정한 것 (사용자, 2026-12-22)

- 언어: Rust
- 화면: egui
- 터미널 해석: `alacritty_terminal`을 쓰고 그리기는 직접 함(제안)
- herdr-core 통신은 화면 코드와 나눔. 화면 도구를 바꿔도 통신 코드는 남게 함(제안)

## 버린 것

| 후보 | 버린 까닭 |
| --- | --- |
| Bevy | 게임 연출은 강하지만 빌드가 무겁고, 켜 두는 앱이라 자원 조절이 필요함 |
| Tauri | 터미널은 가장 쉽지만 화면 코드가 TypeScript가 됨 |
| GPUI | 공식 앱도 고친 버전을 저장소에 넣어 씀. 유지 부담이 큼 |

## 근거

- crates.io 확인(2026-12-22): egui 0.38.1, alacritty_terminal 0.26.0
- `egui_term`은 0.1.0(2025-04)에 멈춰 있고 egui 0.31용이라 쓰지 않음

## 다시 볼 조건

작은 시험 프로그램에서 아래 가운데 하나라도 막히면 다시 정함.

- Windows에서 한글 조합 입력
- 터미널 화면을 깨지지 않게 그리기
- 켜 두었을 때 자원 사용량

## 반영

- 코드: 아직
- 문서: `shared/requirements/first-version.md`
