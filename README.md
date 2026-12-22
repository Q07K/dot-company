# Dot Company (도트 컴퍼니)

> Run your AI coding agents as a pixel-art company, powered by herdr.

Dot Company는 AI 코딩 에이전트를 픽셀 그래픽 회사의 직원으로 보여 주는 데스크톱 앱입니다. 직원을 채용해 업무를 맡기고, 누가 일하는 중이고 누가 내 답을 기다리는지 한 화면에서 보는 것을 목표로 합니다.

**지금은 기획 단계라 실행할 수 있는 앱이 아직 없습니다.**

## 어떻게 동작하나요

에이전트를 실제로 실행하는 일은 [herdr-core](https://github.com/herdrdev/herdr-core)가 맡습니다. herdr-core는 창을 닫아도 에이전트가 계속 일하도록 터미널을 유지해 주는 프로그램입니다. Dot Company는 여기에 연결해 회사 화면을 그리고, 사용자의 지시를 에이전트에게 전달합니다.

앱은 Rust와 [egui](https://github.com/emilk/egui)로 만듭니다.

## 문서

기획과 분석 문서는 [`.siloroot/shared`](.siloroot/shared)에 있습니다. 처음이라면 [herdr 기능 분석](.siloroot/shared/design/herdr-analysis.md)과 [회사와 herdr 대응표](.siloroot/shared/design/company-mapping.md)부터 읽어 보세요.

## 라이선스

[Apache License 2.0](LICENSE)

Dot Company는 독립 프로젝트이며 herdr의 공식 제품이 아닙니다.
