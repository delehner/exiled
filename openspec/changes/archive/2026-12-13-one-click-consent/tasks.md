## 1. Tela

- [x] 1.1 `ConsentScreen.svelte`: "Aceitar tudo" (todos os tipos oferecidos, versão vigente), "Escolher" (toggles por tipo, desligados, e "Salvar escolhas"), "Agora não" visível, linha antes do clique (o que vai, servidor nos EUA, revogável), links para Termos e Privacidade, versão dos termos
- [x] 1.5 Teste: "Agora não" e depois um tipo ligado em Ajustes grava o aceite e libera só esse tipo
- [x] 1.2 `consent.ts`: quando mostrar (primeira execução com telemetria desligada, ou `needs_consent`; nunca ligada), com teste
- [x] 1.3 Sai a pergunta antiga (`TelemetryToggle` `prompt`) e as chaves `char.telemetry.*`
- [x] 1.4 Chaves `consent.*` nos 7 idiomas

## 2. Rust

- [x] 2.1 `open_legal_page` com URL fixa por página e idioma (`legal_url`), permissão `allow-open-legal-page`, teste

## 3. Preview, docs

- [x] 3.1 Preview `telemetry=ask|changed`, mocks de aceite e desligar, vistas no `monkey.mjs`
- [x] 3.2 `docs/telemetry.md` e CHANGELOG `[1.0.2]`
