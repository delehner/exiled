## 1. Consentimento por tipo

- [x] 1.1 `TERMS_VERSION = 2`, `TelemetryDataType::{CraftingOutcomes, AppUsage, Gameplay}`, `accept` com os tipos escolhidos, `allows` por tipo (`crates/domain/src/telemetry.rs`)
- [x] 1.2 Termos v2 com três toggles desligados, ID pseudônimo da instalação, "Copiar ID", pedido de exclusão e aviso de privacidade visível (`src/lib/TelemetryTerms.svelte`, `TelemetryToggle.svelte`)
- [x] 1.3 Textos nos 7 idiomas (`src/lib/i18n/locales/`)

## 2. Eventos

- [x] 2.1 Enum tipado com allowlist estrita e validação de faixas (`crates/domain/src/telemetry/events.rs`)
- [x] 2.2 Fila em lote com limite, amostragem com peso e auditoria local (`crates/telemetry/src/events.rs`, `domain::telemetry::events::Sampler`)
- [x] 2.3 Uso: início e fim, tela e tempo, hotkey, hub, craft, build, captura, filtro, configurações, erros, assistente (`src-tauri/src/telemetry.rs`, `src/lib/telemetry.ts`)
- [x] 2.4 Jogatina a partir do log, personagem por UUID aleatório local (`crates/telemetry/src/gameplay.rs`, `Characters`)
- [x] 2.5 Tela "Ver dados enviados" (`get_telemetry_events`)

## 3. Backend (repositório exiled-site)

- [x] 3.1 `POST /v1/events` com a mesma allowlist, limite por instalação e S3 com expiração de 13 meses
- [x] 3.2 `POST /v1/deletions` apaga também os eventos

## 4. Documentação e verificação

- [x] 4.1 `docs/telemetry.md`, `CLAUDE.md` (inegociável) e texto de privacidade do site
- [x] 4.2 fmt, clippy do workspace e do `exiled` (Windows), `cargo test`, `npm run check && npm run build && npm test`, `openspec validate --all --strict`
