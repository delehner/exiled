## Why

O motor de crafting (change `crafting-engine`, PR #70) só foi testado com dados sintéticos. Para dar chances reais, ele precisa dos mods, bases e regras da liga atual, como recomendou a pesquisa (PR #62, `docs/research/crafting-data.md`), e precisa ler o item que o jogador checou. Issue #71, pedida explicitamente pelo Denilson como continuação do #57; conta como aprovada (ADR 0008 do handbook).

Os dados derivam dos arquivos do jogo e pertencem à GGG. Decisão do Denilson (30/11/2026), com o repositório prestes a ficar público: os ~2,2 MB de `data/<liga>/` não entram no git. O xtask continua gerando; a distribuição vira arquivos estáticos versionados no CloudFront/S3 que já serve o `latest.json` (sem DynamoDB, sem infraestrutura nova), baixados e guardados em cache pelo app com hash de integridade e uma liga sintética embutida como reserva.

## What Changes

- `cargo xtask crafting-data --id <liga>`, só para desenvolvimento (crate `xtask`, nunca dependência do app): baixa o export do RePoE PoE 2 fixado no commit de `xtask/rules/<liga>/league.json` (Forbidden Rites: `4eb0262760c83dde068921479bfa689bb9d576cd`, jogo 0.5.5.10) e gera `data/<liga>/{manifest,bases,mods,pools}.json` com ordem estável, copiando as regras escritas à mão.
- `rules.json`, `currencies.json` e `essences.json` escritos à mão, com fonte, em `xtask/rules/<liga>/` (versionados; não são dados do jogo).
- `data/*/` no `.gitignore`, exceto `data/synthetic/`: liga inventada para os testes e reserva do app.
- `cargo xtask crafting-publish`: um pacote JSON por liga, com nome igual ao SHA-256, e um `index.json`; um job do workflow de release os sobe em `updates/crafting-data/` do site (pacotes imutáveis, índice sem cache e invalidado).
- `crafting::remote::LeagueStore`: lê o índice, reaproveita ou baixa o pacote, confere tamanho, SHA-256, formato, liga, loader e motor, guarda em cache e, em qualquer falha, cai no último cache válido e depois na liga sintética embutida, dizendo a origem. O crate não faz rede: o app passa um `Fetch`.
- Loader de `data/<liga>/` para o `Dataset` do motor, com todos os mods marcados por tipo (regular, crafted, desecrated) e tags, os limites crafted/desecrated 1+1 em `Dataset::limits` e os caps por classe (joia 2+2) em `classes[].rarities`, que o motor do PR #75 aplica.
- `item_parser::Item` → `crafting::Item` (texto do mod → id do mod), reportando o que não casa, sem chutar.
- Testes de integridade sobre toda pasta de liga presente, e de tempo com os 1.711 mods regulares e 241 desecrated reais quando a pasta foi gerada localmente.
- `NOTICE` e `data/README.md` com a atribuição à GGG e a explicação de que os dados não estão no repositório.

## Capabilities

### New Capabilities

- `crafting-data`: dados de crafting por liga, o importador dev-only, a publicação, o download verificado no app, o loader e o mapeamento do item parseado.

### Modified Capabilities

- Nenhuma na `main`. Usa a capability `crafting-engine` da change de mesmo nome e os campos `limits`, `classes[].rarities`, `kind` e `tags` do PR #75.

## Impact

- Issue #71; branch `agent/71-crafting-data-import`, com o diff dos PRs #70 e #75 até eles entrarem na `main`.
- `xtask/` (com `rules/<liga>/`) e `.cargo/config.toml` (novos), `crates/crafting/src/{loader,from_parsed,remote}.rs` (novos), `crates/crafting/Cargo.toml` (`item_parser` e `sha2`), `data/synthetic/`, `.gitignore`, `.github/workflows/release.yml` (job `crafting-data`), `NOTICE`, `data/README.md`, `docs/release.md`, `docs/dependencies.md`, `Cargo.toml` do workspace.
- Dependências: `reqwest` com `blocking` só no `xtask`; `sha2` 0.11 no `crafting`, a mesma versão que o Tauri já compila (o app não ganha pacote novo).
- Infraestrutura: nenhuma mudança; o job usa o bucket, a distribuição e o papel de release que já escrevem em `updates/`. Nada é aplicado por agente.
- Ainda falta ligar o `LeagueStore` ao app (comando Tauri, `Fetch` HTTPS, pasta de cache) junto com a UI de crafting.
