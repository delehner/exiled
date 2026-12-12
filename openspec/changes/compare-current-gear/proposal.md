## Why

Pedido do Denilson: carregar o equipamento atual, compará-lo com o equipamento desejado da build e precificar os itens atuais. Hoje o equipamento capturado substitui os itens do PoB; as duas coisas passam a ficar lado a lado. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Com build importada, o equipamento capturado NÃO substitui mais os itens do PoB: a build continua sendo o alvo e o equipamento capturado é o "atual". Sem código do PoB, o equipamento capturado segue sendo a build.
- View Build com três modos: Build, Atual e Comparar (por slot, o item atual, o da build e os atributos que faltam, com os pesos do comparador de Upgrades).
- "Precificar atual": precifica os itens capturados com o mesmo preço por slot da build (mesmas regras do ADR 0006: uma busca mais uma busca de itens por item, limitador de taxa, cancelável, só no clique), com total próprio e "falta X para a build".
- Upgrades: os alvos vêm da build e os itens atuais, do equipamento capturado.
- O percurso de captura inclui os dois slots do conjunto de armas alternativo (Weapon 1 Swap, Weapon 2 Swap).

## Capabilities

### Modified Capabilities

- `gear-capture`: equipamento atual ao lado da build, comparação e preço do atual.

## Impact

- `src-tauri` (`builds.rs`, `gear.rs`, `upgrades.rs`), `crates/domain` (`capture.rs`), `src/` (`BuildPanel`, `BuildCostPanel`, `GearCompare`), 7 catálogos de i18n. Sem dependência nova; nenhum input novo ao jogo.
