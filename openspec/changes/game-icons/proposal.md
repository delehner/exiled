## Why

As telas mostram moedas, itens, classes e slots só em texto. Ícones do jogo ajudam a ler preços e o diagrama do Craft mais depressa. O app não pode trazer arte da GGG no repositório (política de terceiros), então os ícones vêm em tempo de execução das URLs que as próprias APIs oficiais devolvem. O pedido é do Denilson (2026-11-30) e conta como aprovado (ADR 0008 do handbook).

## What Changes

- `crates/icons` (novo): `IconCache` em disco sob o diretório de cache do app. Aceita só `https://` em `web.poecdn.com`, sem credenciais nem porta; baixa no máximo 256 KB por imagem; aceita só PNG, JPEG, WebP ou GIF; guarda por SHA-256 da URL; limita o cache a 32 MB (os mais antigos saem primeiro); não segue redirecionamentos.
- `src-tauri/src/game_icons.rs`: comando `get_icon(url)` que devolve uma URL `data:`. A CSP não muda (`img-src 'self' data:` já cobre).
- Dados: poe2scout (`IconUrl` da liga e dos itens por categoria) e trade (`item.icon` do resultado da busca) passam a alimentar `pricing::CurrencyRates.icons` e `pricing::Quote.icon`. Nenhuma requisição nova: são campos das respostas que o app já recebe.
- Interface: `GameIcon.svelte` (ícone ou o que vier no `fallback`, 20–32 px) e `Money.svelte` (valor e ícone da moeda no tamanho do texto; sem ícone, a abreviação). Usados no preço da checagem (item e moeda), na Riqueza (moedas e valores), no Build cost (células e totais), no Upgrades (custos), no Craft (lista de compra, custo dos planos, nós de moeda, essência e omen do diagrama) e no seletor de unidade.
- Textos novos nas 7 línguas: `icon.item` (texto alternativo do ícone do item).
- Docs: `README.md` (seção "What the app reads") e `docs/architecture.md` (seção 8.1 e tabela de política) dizem que o app baixa ícones do CDN da GGG.

## Capabilities

### New Capabilities

- `game-icons`: ícones do jogo carregados de URLs oficiais, em cache, com fallback.

## Impact

- `crates/icons/` (novo), `crates/pricing/src/scout.rs`, `crates/pricing/src/lib.rs`, `crates/pricing/src/units.rs`, `crates/pricing/src/trade/`, `Cargo.toml`, `Cargo.lock`.
- `src-tauri/src/game_icons.rs` (novo), `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml`.
- `src/lib/gameIcon.ts`, `src/lib/GameIcon.svelte`, `src/lib/Money.svelte` (novos); `src/lib/money.svelte.ts`, `src/lib/types.ts`, `src/lib/QuoteView.svelte`, `src/lib/WealthPanel.svelte`, `src/lib/UnitSelect.svelte`, `src/lib/BuildCostPanel.svelte`, `src/lib/UpgradesPanel.svelte`, `src/lib/CraftPanel.svelte`, `src/lib/CraftPlanView.svelte`, `src/lib/CraftCostChart.svelte`, `src/lib/CraftFlow.svelte`, `src/lib/CraftIcon.svelte`; `src/lib/i18n/locales/*.ts`.
- `design/preview/mock/fixtures.ts`: ícones de placeholder gerados para a prévia (nenhuma arte da GGG).
- Docs: `README.md`, `docs/architecture.md`.
- Dependências: nenhuma crate nova no `Cargo.lock`; `base64`, `reqwest` e `sha2` já estavam na árvore (crates `build`, `guide`, `pricing`).
- Sem busca no trade e sem requisição a poedb ou wiki.

## Non-goals

- Ícones de classe e ascendência: nenhuma API que o app recebe traz a arte (ver a spec).
- Ícones de itens do build (slots do PoB): o XML não traz URL de ícone.
- Ícone dentro das `<option>` do seletor de unidade: o elemento nativo não aceita imagem.
