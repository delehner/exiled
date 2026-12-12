## Why

O Denilson decidiu (2026-11-30) que, no escopo do 1.0, todas as features precisam conversar entre si (issue #63, ADR 0009, `docs/architecture.md`, seção 6). Hoje o overlay alterna painéis por flags (`buildOpen`/`settingsOpen`) e o lado Rust não guarda o último item checado. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- `src/lib/nav.svelte.ts` (já na `main`, sem uso) passa a comandar as views do `App.svelte`: `price`, `build`, `guide`, `upgrades`, `craft`, `agent`, `settings`. Uma linha de abas (price, build, guide, upgrades, agent; `craft` só abre por link, porque precisa de alvo), o botão de configurações abre e fecha a view `settings`, e um botão voltar aparece fora da view de preço sem histórico. Navegar para a rota já aberta não empilha nada.
- Cada rota mostra o painel da sua feature (`GuidePanel`, `UpgradesPanel`, `CraftPanel`, `AgentPanel`); antes da integração do 1.0 as views sem painel mostravam um placeholder.
- Rust guarda o último item checado (já parseado, nunca o texto do clipboard, com a cotação quando a checagem achou preço) só em memória (`State.last_check`, a única fonte para upgrades, crafting e agente), limpo por uma checagem que não achou item, e expõe `get_last_check` (é o `ItemRef::LastChecked` das ferramentas do agente). Comando `item_slots` embrulha `domain::slot::slots_for_item_class` para o UI (o `src-tauri` passa a depender do crate `domain`).
- Links: "Compare to my slot" e "Craft this" no resultado do price check (`App.svelte`); "Upgrades" e "Craft" por slot no Build view; "Craft vs buy" por slot na tabela de custo do build.
- Navegar nunca dispara busca de trade nem leitura de clipboard.

Inegociáveis da GGG e telemetria: a change não adiciona input ao jogo, leitura de clipboard, requisição de rede nem telemetria; o item fica só em memória e nada sai da máquina.

## Capabilities

### New Capabilities

- `feature-navigation`: rotas do overlay, voltar, último item checado e links entre features.

### Modified Capabilities

(nenhuma)

## Impact

- Issue #63; branch `agent/63-feature-navigation`, PR em draft.
- `src/App.svelte`, `src/lib/nav.svelte.ts`, `src/lib/BuildPanel.svelte`, `src/lib/BuildCostPanel.svelte`, `src-tauri/src/lib.rs` (`last_check`, `get_last_check`, `item_slots`), `src-tauri/Cargo.toml` (dependência no `domain`), `docs/architecture.md` (seção 6).
- Desbloqueia os painéis de guia (#64), upgrades (#65), agente (#66) e crafting (#67).
