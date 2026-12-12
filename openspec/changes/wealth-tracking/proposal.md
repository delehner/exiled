## Why

O Denilson (2026-11-30) pediu um gráfico simples do valor do jogador ao longo do tempo: o equipamento e a moeda que ele tem. Não há forma permitida de ler o stash automaticamente (nada de memória ou tela; o OAuth de stash da GGG exige app aprovado, que fica como trabalho futuro), então a moeda é digitada pelo jogador. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- `pricing::wealth`: `WealthSnapshot` (momento, liga, moeda base, preço do divine, contagens, valor da moeda, moedas sem preço, valor do equipamento = total recommended do último preço da build da mesma liga, slots sem preço) e `WealthLog` (versionado, ordenado, até 500 snapshots, tolerante a arquivo inválido); `Pricer::wealth_snapshot` valoriza as contagens com as taxas do poe2scout.
- `src-tauri/src/wealth.rs`: `wealth.json` no diretório de configuração; comandos `get_wealth`, `add_wealth_snapshot` (só no clique) e `delete_wealth_snapshot`.
- UI: aba "Wealth" (`WealthPanel.svelte`): formulário com as moedas principais (preenchido com o último snapshot), gráfico SVG próprio (sem dependência), um por liga (seletor), com as linhas total, moeda e equipamento, seletor de unidade (ex/div e outras), tabela dos últimos snapshots com exclusão.
- Fora do escopo: preencher a moeda pela checagem de preço de uma pilha (opcional no pedido) e o OAuth de stash da GGG (precisa de app aprovado).

## Capabilities

### New Capabilities

- `wealth`: snapshots locais de equipamento e moeda e o gráfico.

## Impact

- `crates/pricing/src/wealth.rs` (novo), `crates/pricing/src/lib.rs`, `src-tauri/src/wealth.rs` (novo), `src-tauri/src/builds.rs` (`last_cost`), `src-tauri/src/lib.rs`, `src/lib/WealthPanel.svelte` (novo), `src/lib/nav.svelte.ts`, `src/App.svelte`, `src/lib/types.ts`; docs `CLAUDE.md`, `README.md`.
- Política: nenhuma leitura de stash, memória, tela ou clipboard; nenhuma busca no trade; só o poe2scout (agregado) no clique; nada sai da máquina.
- Sem dependência nova (gráfico em SVG próprio).
