## Why

No escopo do 1.0 decidido pelo Denilson (2026-11-30, issue #64), o overlay passa a guiar o leveling a partir do build importado do PoB: ordem das passivas, gemas e equipamento por nível e ato (Fase 2 do `docs/plan.md`, "roteiro por nível"; `docs/architecture.md`, "Build guide"; ADR 0009). Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Pesquisa primeiro: `docs/research/passive-tree-data.md` sobre a fonte da árvore de passivas, níveis de gema e zonas por ato (licença, política da GGG, atualização no 1.0). Dado nenhum do PoB é copiado.
- Novo `crates/guide` (puro, sem Tauri, sem rede): `build::Build` (+ dados de `data/`) → `Vec<domain::GuideStep>` e `position(steps, level, area) -> GuidePosition`.
- `src-tauri/src/guide.rs`: posição pelo `CharacterProgress` (local) ou pelo nível digitado; evento `guide-position`; comandos `get_guide` e `set_guide_level`.
- `src/lib/GuidePanel.svelte`: próximos passos, marcar feito, links de equipamento para upgrades e crafting.

## Capabilities

### New Capabilities

- `build-guide`: passos de passivas, gemas e equipamento a partir do build, posição do jogador e painel do guia.

### Modified Capabilities

(nenhuma)

## Impact

- Issue #64; sem branch nem PR no momento desta change.
- `crates/guide/**`, `docs/research/passive-tree-data.md`, `data/passive-tree/**` e `data/gems/**` (só se a fonte for aprovada), `src-tauri/src/guide.rs`, `src/lib/GuidePanel.svelte`, `docs/install.md`.
- Lê, sem mudar comportamento, `crates/build` e `crates/log_watcher`.
