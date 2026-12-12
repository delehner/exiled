## 1. Consentimento e UI

- [x] 1.1 Toggle visível no overlay, desligado por padrão, que abre o termo (`src/lib/TelemetryToggle.svelte`, `src/lib/TelemetryTerms.svelte`)
- [x] 1.2 Aceite grava `TelemetryConsent` (versão do termo, tipos de dado, id de instalação aleatório) nos settings (`accept_telemetry_terms`)
- [x] 1.3 Desligar para o envio na hora; botão para pedir exclusão dos dados da instalação (`turn_off_telemetry`, `request_telemetry_deletion`)

## 2. Coleta e envio

- [x] 2.1 Observação de mods a partir de cada price check (base, ilvl, raridade, ids/tiers dos mods) (`crates/telemetry/src/record.rs`)
- [x] 2.2 Observação de craft por diff entre checks do mesmo item; ambíguos descartados ou ponderados (`crates/telemetry/src/craft.rs`)
- [x] 2.3 Envio em lote com retry, fora da thread da UI, só com `TelemetryConsent::allows` (`crates/telemetry/src/queue.rs`, `client.rs`, `src-tauri/src/telemetry.rs`)

## 3. Backend (repositório exiled-site)

- [x] 3.1 Backend serverless com validação (resultado possível, limite por instalação), sem guardar IP (PR draft no `exiled-site`)
- [x] 3.2 Agregação com correção de viés e publicação de `weights.json` por liga (PR draft no `exiled-site`)
- [x] 3.3 Custo recorrente estimado no PR de infraestrutura (merge pelo Denilson)

## 4. Pesos no motor

- [x] 4.1 Fontes de peso: uniforme → local → agregado do servidor só com consentimento (`get_crafting_weights`, no formato `weights.json` do `crates/crafting` do #70)
- [x] 4.2 Toda estimativa mostra a `WeightsOrigin` (status da telemetria e rótulo de cada plano no `CraftPanel`; o planner usa os pesos de `get_crafting_weights` via `crafting::TemplateWeights`)
- [x] 4.3 `Inference` com `crafting::Engine::infer` (+ `from_parsed`) quando houver dados reais da liga; `RuleInference` como fallback (integração 1.0)

## 5. Textos e verificação

- [x] 5.1 Textos de privacidade do app (`TelemetryTerms.svelte`, `docs/telemetry.md`) e do site (`/privacy/` no `exiled-site`)
- [ ] 5.2 fmt/clippy/test, `npm run check && npm run build`, CI verde (local ok; CI roda depois do ready for review)
