---
type: requirement
status: 시작 전
created: 2026-12-22
related: [shared/ideas/pixel-company.md, shared/design/company-mapping.md, shared/decisions/rust-egui.md, shared/decisions/runtime-herdr-core.md]
---

# 첫 버전: 직원을 뽑고 일을 맡기는 회사

범위는 제안 상태임. 사용자가 승인하면 설계를 쓰고 시작함.

## 문제

- 에이전트를 여럿 돌리면 누가 나를 기다리는지 놓침
- 터미널 목록만으로는 누가 무슨 역할인지 알기 어려움

## 목표와 비목표

- 목표:
    - 직무를 골라 직원을 채용함
    - 직원에게 업무를 지시함
    - 직원마다 지금 상태를 봄
    - 나를 기다리는 직원을 결재함에 모아 봄
    - 직원을 누르면 실제 터미널이 열림
- 비목표:
    - 사무실 꾸미기
    - 다른 컴퓨터(지사)
    - 휴대폰 화면
    - 결재를 버튼으로 대신 답하기
- 성공 기준:
    - Windows에서 Claude Code 직원 3명을 동시에 돌리고, 결재 요청이 결재함에 뜸
    - 앱을 껐다 켜도 직원이 그대로 있음
    - 터미널에 한글을 입력할 수 있음

## 순서

1. 기술 시험: herdr-core 연결, 터미널 표시, 한글 입력, 캐릭터 하나, 자원 사용량
2. 통과하면 화면 설계
3. 구현 계획과 구현

## 거쳐 온 길

| 종류 | 문서 |
| --- | --- |
| 아이디어 | `shared/ideas/pixel-company.md` |
| 결정 | `shared/decisions/rust-egui.md`, `shared/decisions/runtime-herdr-core.md` |
| 설계 | `shared/design/company-mapping.md`, `shared/design/herdr-core-api.md` |
| 구현 계획 | |
| 이슈 | |

## 결과

아직 없음.
