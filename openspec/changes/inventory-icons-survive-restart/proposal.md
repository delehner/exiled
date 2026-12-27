## Why

Em 2026-12-27 o Denilson relatou: "sempre que eu fecho o exiled e o jogo, reinicio o pc e abro de novo, parece que ele nao mantem salvo os itens que eu tenho no inventario e nao abre eles novamente (com a tag de precos e a possibilidade de abrir os detalhes delas)". Causa: os itens lembrados pelo F2 (ícones, preço, detalhes) ficam só na memória (`Inventory.entries`) e são esquecidos quando o jogo fecha (`inventory::exited`); o equipamento salvo por personagem em `profiles.json` nunca os reconstruía. O pedido dele de consertar conta como aprovação (ADR 0008).

## What Changes

- O resultado do F2 de um item equipado passa a ser salvo em disco com o equipamento (`profiles.json`, campo `result` de cada item): preço, fonte, faixa, volume, linhas de mod fora da busca e hora, sem os filtros de busca nem as listagens; no máximo 8 linhas de 160 caracteres, sem texto de chat nem nomes de jogadores.
- Na primeira vez em que os ícones são desenhados para um personagem numa execução do jogo, o equipamento salvo do personagem ativo volta como itens lembrados nos slots: ícone, etiqueta de preço e detalhes ao clicar, reconstruídos desse resultado, sem busca nova. Arquivo antigo sem `result` volta como antes: preço salvo no item, senão o último preço do equipamento capturado, e detalhes sem preço.
- Um F2 da execução sempre vale mais que o salvo; **Clear** continua limpando (não volta até a próxima execução do jogo); a mochila nunca volta.
- Nova regra `R-INV-013`.

## Capabilities

### Modified Capabilities

- `mini-hud`: equipamento salvo volta nos ícones.

## Impact

- `crates/domain/src/inventory.rs` (`restore_equipped`), `src-tauri/src/inventory.rs` (`restore_saved_gear`, `exited`), `src-tauri/src/gear.rs` (`equipped_items`).
- Inegociáveis: nada novo enviado, lido do jogo ou injetado; sem busca de preço nova. Sem dependência nova.
