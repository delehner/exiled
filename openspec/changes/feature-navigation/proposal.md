## Why

O Denilson decidiu (2026-11-30) que, no escopo do 1.0, todas as features precisam conversar entre si (issue #63, ADR 0009, `docs/architecture.md`, seção 6). Hoje o overlay alterna painéis por flags (`buildOpen`/`settingsOpen`) e o lado Rust não guarda o último item checado. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- `src/lib/nav.svelte.ts` (já na `main`, sem uso) passa a comandar as views do `App.svelte`: `price`, `build`, `guide`, `upgrades`, `craft`, `agent`, `settings`, com botão voltar.
- Views ainda não implementadas mostram um placeholder ("coming soon").
- Rust guarda o último item checado (já parseado, nunca o texto do clipboard) só em memória e expõe `get_last_check` (é o `ItemRef::LastChecked` das ferramentas do agente).
- Links: "Compare to my slot" e "Craft this" no resultado do price check; "Upgrades" e "Craft" por slot no Build view.
- Navegar nunca dispara busca de trade nem leitura de clipboard.

## Capabilities

### New Capabilities

- `feature-navigation`: rotas do overlay, voltar, placeholders, último item checado e links entre features.

### Modified Capabilities

(nenhuma)

## Impact

- Issue #63; branch `agent/63-feature-navigation` (worktree local com commit `b98e6e4`, ainda sem PR no momento desta change).
- `src/App.svelte`, `src/lib/nav.svelte.ts`, `src/lib/QuoteView.svelte`, `src/lib/BuildPanel.svelte`, `src/lib/BuildCostPanel.svelte`, `src/lib/Placeholder.svelte` (novo), `src-tauri/src/lib.rs` (`last_check`, `get_last_check`).
- Desbloqueia os painéis de guia (#64), upgrades (#65), agente (#66) e crafting (#67).
