---
type: issue
status: 열림
created: 2026-12-22
related: [shared/design/employee-management.md, shared/design/herdr-core-api.md]
tags: [herdr, Windows]
---

# Windows에서 직원을 출근시키면 `sh: not found on PATH`로 실패함

## 겪은 일

- 기술 시험에서 템플릿으로 `terminal.run`을 부르자 `spawn_failed`로 바로 실패함
- Git for Windows는 깔려 있었음
- core를 켤 때 PATH에 `sh` 자리를 더해도 그대로 실패함

## 원인

- herdr-core는 템플릿 명령을 Windows에서도 `sh`로 실행함
- Git for Windows 기본 설치는 PATH에 `Git\cmd`만 더함. `sh.exe`는 `Git\bin`에 있음
- core는 터미널을 열 때마다 Windows에 저장된 PATH를 다시 읽음. core에 넘긴 PATH는 쓰이지 않음

## 해결

- `terminal.run`의 `env`에 `Git\bin`을 더한 PATH를 넘기면 실행됨. 시험에서 확인함
- 사용자의 PATH 설정은 고치지 않아도 됨

## 앱에 넣을 것

- [ ] 저장된 PATH를 읽고 `Git\bin`을 뒤에 더해 출근할 때마다 넘김
- [ ] Git이 없으면 채용 전에 알리고 설치 방법을 보여 줌
