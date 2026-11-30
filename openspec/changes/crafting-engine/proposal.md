## Why

A Fase 4 do `docs/plan.md` (comprar ou craftar, com roteiro de craft) é a feature que nenhum overlay tem. O Denilson pediu para começar o motor já, antes das notas do 1.0 (issue #57, 2026-11-30). Pedida explicitamente por ele, a change conta como aprovada (ADR 0008 do handbook). O código está no PR #70, ainda não na `main`.

## What Changes

- Novo crate `crates/crafting`, Rust puro, sem Tauri e sem rede, só `serde`/`serde_json`.
- Modelo de dados de uma liga como JSON (`Dataset`, `schema_version` 1): caps de afixo por raridade, classes, bases com tags, mods (grupos, tier, ilvl, faixas, pesos por tag) e métodos feitos de efeitos genéricos (`set_rarity`, `add_random`, `remove_random`, `reroll_values`, `add_guaranteed`). Nenhuma regra do jogo no código.
- Pool elegível e chances exatas de um passo de cada método, com o motivo quando o método não se aplica.
- Estratégias como árvore serializável (use, use-until, if/otherwise, restart, stop) com três prontas: transmute/augment → regal → exalt, spam de essência e chaos.
- Avaliação contra um item-alvo: P(acerto) por tentativa, tentativas e custo esperados com desvio, exatos quando cabem no orçamento, e Monte Carlo com semente para p10/p50/p90.
- Guia legível gerado da mesma árvore que foi precificada.
- Pesos plugáveis com `Confidence` por chance e `Engine::infer` (que método explica uma mudança antes/depois).

## Capabilities

### New Capabilities

- `crafting-engine`: motor de crafting guiado por dados (chances exatas, simulação, estratégias e guia).

### Modified Capabilities

- Nenhuma. A integração com o app (`impl domain::CraftPlanner`, comandos e UI) é a change `crafting-ui-integration` (#67).

## Impact

- Issue #57, PR #70, branch `agent/57-crafting-engine`.
- `crates/crafting/**` (novo), `Cargo.toml` do workspace, `CLAUDE.md` (seção Layout), `data/README.md`, `docs/plan.md`, `docs/dependencies.md`.
- Sem dependência externa nova (`serde`/`serde_json` já estão na árvore, ADR 0004).
- Testes só com dados sintéticos (`crates/crafting/tests/fixtures/synthetic.json`).
