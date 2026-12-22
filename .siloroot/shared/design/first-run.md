---
type: design
status: 제안
created: 2026-12-22
related: [shared/design/tool-connections.md, shared/design/employee-management.md, shared/issues/sh-not-on-path.md, shared/requirements/first-version.md]
tags: [화면]
---

# 첫 실행

직원이 한 명도 없을 때 보이는 화면. 빈 사무실 옆에서 첫 직원을 뽑음.

![첫 실행](images/first-run.png)

## 순서

| 단계 | 앱이 하는 일 | 안 될 때 |
| --- | --- | --- |
| 1. 필요한 프로그램 | herdr-core와 Git을 찾음 | 설치 방법을 보여 주고 다시 확인 |
| 2. 직원이 쓸 도구 | 도구의 설치와 로그인을 확인 | 로그인하기. 하나만 되면 다음으로 넘어감 |
| 3. 첫 직원 뽑기 | 이름, 직무, 도구, 폴더를 받음. 고른 폴더로 1층에 첫 회사를 함께 만들고, 폴더 이름을 회사 이름으로 씀 | 폴더를 고르기 전에는 채용할 수 없음 |

- 1과 2는 앱이 스스로 확인함. 문제가 없으면 사람이 할 일은 3뿐임
- 이름과 직무는 미리 채워 둠
- 채용하면 직원이 문으로 들어와 자리에 앉고 채팅이 열림
- 처음 쓰는 폴더면 도구가 폴더를 믿는지 물음. 채팅 안에 그 화면을 열어 사람이 답하게 함
- 부서, 결재 기준, 모습은 여기서 묻지 않음. 인사팀에서 바꿈

## 정할 것

- herdr-core를 앱과 함께 넣어 줄지, 사용자가 따로 설치하게 할지. 구현 계획에서 정함
