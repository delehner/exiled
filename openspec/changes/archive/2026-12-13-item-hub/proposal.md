## Why

Hoje o atalho de preço (F2 por padrão) copia o item e já dispara a busca de preço no trade. O Denilson pediu que o atalho só copie o item e abra uma tela com ele, oferecendo o que fazer em seguida (mudar os filtros, ver o valor, ver o guia de craft, comprar), cada ação podendo virar automática se o jogador escolher, com tudo desligado por padrão. Pediu também a lista de anúncios que a busca devolveu, a opção de comprar, a mesma busca na aba Craft e, para a Riqueza dar menos trabalho sem API, atualizar a quantidade de uma currency a partir da pilha copiada. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook). A direção visual (preço grande, faixa dos anúncios, barra de confiança, chip "Para a sua build", (i) de explicação) foi aprovada por ele em `agent/visual-mockups`.

## What Changes

- **Tela do item** no lugar do painel de preço: o item lido (nome, base, nível, modificadores com tier) e os botões Filtros, Ver preço, Anúncios, Guia de craft e Comprar. O atalho só seleciona o item.
- **Configurações "Quando eu aperto o atalho de preço"**: ver preço, mostrar anúncios, abrir o guia de craft e atualizar a Riqueza, todos desligados por padrão, também em instalações existentes (campos novos ausentes no `settings.json` valem `false`). **BREAKING** para quem contava com o preço automático: passa a ser opt-in.
- **Lista de anúncios** (`ListingsList`): dez por vez, "Carregar mais", preço com moeda, idade do anúncio, estado do vendedor quando a API manda, modificadores buscados em destaque, "Copiar sussurro" por linha e "Abrir no site de trade".
- **Comprar** é só isso: copiar o sussurro que a API do trade devolveu (sem restaurar a área de transferência, é a cópia deliberada do jogador) e abrir no navegador a URL oficial da busca. O exiled não abre o mercado do jogo e não digita no jogo.
- **Aba Craft**: em "Comprar ou craftar", o lado Comprar ganha "Ver anúncios", com a mesma lista.
- **Riqueza**: ação "Atualizar na Riqueza" para uma pilha de currency copiada (substituir ou somar, com desfazer), automação opt-in, idade da última atualização por moeda e linha automática do valor do equipamento (do preço da build).

## Capabilities

### New Capabilities

- `item-hub`: a tela do item aberta pelo atalho, as ações opt-in, os anúncios, o "comprar" sem entrada no jogo e a atualização da Riqueza pela pilha.

### Modified Capabilities

- `price-check`: o evento `check` de um aperto passa a ser só `parsed` quando o preço automático está desligado (padrão).

## Impact

- `crates/pricing` (`page.rs`, `trade/`, `wealth.rs`), `src-tauri/src` (`lib.rs`, `settings.rs`, `wealth.rs`, `crafting.rs`), `src/lib` (`ItemHub`, `ListingsList`, `PriceHero`, `BuildChip`, `WealthStack`, `itemHub.svelte.ts`, `SettingsPanel`, `WealthPanel`, `CraftPanel`), 7 catálogos de i18n, `README.md`, `CLAUDE.md`, `docs/`, `site/`.
- Sem dependência nova. Uma Ctrl+C por aperto manual e nenhuma outra entrada no jogo continuam valendo; a única escrita na área de transferência nova é o clique em "Copiar sussurro".
