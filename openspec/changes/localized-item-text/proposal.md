## Why

O Denilson decidiu (2026-11-30) que o exiled 1.0 suporta 7 idiomas: inglês, português (Brasil), espanhol, russo, chinês simplificado, japonês e coreano. Além da interface (change `ui-i18n`), o price check precisa ler o texto que o cliente do jogo põe na área de transferência nesses idiomas: hoje o `item_parser` só lê o cliente em inglês e um item em português cai em "No Path of Exile item found". Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- `item_parser::lang`: `ClientLanguage` (`en`, `pt-BR`, `es`, `ru`, `ja`, `ko`, `zh-CN`), `Realm` (`international`, `kakao`, `tencent`), `Dictionary` e `parse_localized(text, dictionaries)`. Texto em inglês segue direto para `parse`; texto em outro idioma é detectado (palavra de raridade do cabeçalho, ou a escrita quando não há) e traduzido para o layout em inglês antes do `parse`. `Item.language` diz de que cliente veio o texto.
- Linhas de mod mapeadas pelo id de stat do trade (o mesmo em todos os sites), nomes de moedas pelo id do `static`, únicos e bases pela lista `items`, palavras de raridade, item level e outros rótulos pelos filtros do site de trade do idioma. O que não tem tradução fica como o jogo escreveu (a busca do trade pula a linha e a mostra como "not searched"); nunca chuta prefixo ou sufixo.
- Leitura estrutural onde os dados do trade não têm a palavra (marcadores "(implicit)", cabeçalhos `{ ... }` do Ctrl+Alt+C, "Quality", "Stack Size"): cabeçalho por posição, qualidade pela forma `+N%`, pilha pela forma `N/M`, seção de mods anterior à última marcada como implícita.
- `cargo xtask item-text --out <dir>`: baixa `/api/trade2/data/{stats,items,static,filters}` do site em inglês e do site de cada idioma (`xtask/rules/item-text/<code>.json`), gera um dicionário por idioma (arquivo endereçado pelo SHA-256) e `index.json`. Dado do jogo (GGG): nunca vai para o git; os workflows de release e **App: Data** publicam em `updates/data/item-text/`.
- App (`src-tauri/src/item_text.rs`): lê o índice ao iniciar, mantém os dicionários baixados no cache, baixa o idioma escolhido em **Game client language** (Settings, `game_language`, padrão automático) e, no automático, o idioma do primeiro item que não está em inglês (só GET ao nosso site; o mesmo texto é lido de novo, sem novo Ctrl+C).
- Cliente Tencent (China continental, `zh-CN`): reconhecido e recusado com mensagem clara (`CheckEvent::UnsupportedLanguage`); idioma sem dicionário carregado (offline): `CheckEvent::UnknownLanguage`.
- Pesquisa de idiomas, realms e sites de trade em `docs/research/game-client-languages.md`.

## Capabilities

### Modified Capabilities

- `item-parsing`: clientes localizados por dicionário; detecção de idioma; Tencent recusado.
- `price-check`: mensagens para item de cliente não suportado ou sem dicionário.
- `overlay-shell`: configuração **Game client language**.

## Impact

- `crates/item_parser/src/lang.rs` (novo), `lib.rs`, `model.rs` (`Item.language`), `tests/localized.rs` e `tests/fixtures/localized/` (sintéticas, com strings só do site oficial de trade); `crates/pricing/src/lib.rs` (`trade_categories`); `xtask/src/item_text.rs`, `xtask/rules/item-text/*.json`; `src-tauri/src/item_text.rs`, `lib.rs`, `settings.rs`; `.github/workflows/release.yml` e `data.yml`; UI (`types.ts`, `App.svelte`, `SettingsPanel.svelte`); docs.
- Sem dependência nova (o xtask passa a usar os crates internos `item_parser` e `pricing`).
- Política: nenhuma entrada nova ao jogo e nenhuma leitura nova; o texto do item continua lido uma vez por tecla e nunca sai da máquina (a detecção é local; o download só pede ao nosso site o arquivo do idioma). Os sites de trade só são lidos pelo xtask, no CI, nos endpoints públicos de dados.
- Incerto até haver captura real de cada cliente: as palavras do cabeçalho da área de transferência (que podem diferir dos rótulos do site de trade), os marcadores e os cabeçalhos do Ctrl+Alt+C localizados. As fixtures dizem isso; no dia do lançamento, capturas reais substituem as sintéticas (`docs/launch-day.md`).
