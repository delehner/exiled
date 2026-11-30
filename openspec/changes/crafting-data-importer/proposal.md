## Why

O motor de crafting (change `crafting-engine`, PR #70) só foi testado com dados sintéticos. Para dar chances reais, ele precisa dos mods, bases e regras da liga atual em `data/<liga>/`, como recomendou a pesquisa (PR #62, `docs/research/crafting-data.md`), e precisa ler o item que o jogador checou. Issue #71, pedida explicitamente pelo Denilson como continuação do #57; conta como aprovada (ADR 0008 do handbook).

## What Changes

- `cargo xtask crafting-data`, só para desenvolvimento (crate `xtask`, nunca dependência do app): baixa o export do RePoE PoE 2 fixado no commit `4eb0262760c83dde068921479bfa689bb9d576cd` e gera `data/<liga>/{manifest,bases,mods,pools}.json` com ordem estável.
- `rules.json`, `currencies.json` e `essences.json` escritos à mão, cada entrada com a fonte; o xtask nunca os toca.
- Loader de `data/<liga>/` para o `Dataset` do motor e teste de integridade sobre todas as pastas de liga.
- Limite de 1 mod crafted e 1 desecrated, caps 2+2 de joia rara e tiers por base nos dados.
- `item_parser::Item` → `crafting::Item` (texto do mod → id do mod), reportando o que não casa, sem chutar.
- Teste de desempenho com os ~2.600 mods reais.
- `NOTICE` e `data/README.md` com a atribuição à GGG.

## Capabilities

### New Capabilities

- `crafting-data`: dados de crafting por liga em `data/`, o importador dev-only, o loader e o mapeamento do item parseado.

### Modified Capabilities

- Nenhuma na `main`. Usa a capability `crafting-engine` da change de mesmo nome.

## Impact

- Issue #71; branch `agent/71-crafting-data-import` (trabalho ainda não commitado, sem PR), saída do PR #70.
- `xtask/` e `.cargo/config.toml` (novos), `crates/crafting/src/{loader,from_parsed}.rs` (novos), `crates/crafting/Cargo.toml` (passa a depender de `item_parser`), `data/forbidden-rites/` (novo), `NOTICE`, `data/README.md`, `Cargo.toml` do workspace.
- `reqwest` com `blocking` no `xtask` (já está na árvore; registrar em `docs/dependencies.md`, ADR 0004).
- Dados derivados dos arquivos do jogo, distribuídos sob as condições da pesquisa (seção 1.3): sem uso comercial, campos mínimos, atribuição, remoção se a GGG pedir.
