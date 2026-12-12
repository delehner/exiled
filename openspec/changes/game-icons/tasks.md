## 1. Cache e allowlist

- [x] 1.1 `crates/icons`: `validate_url` (https, host exato `web.poecdn.com`, sem credenciais nem porta), `check_size` (256 KB), `image_mime` (só raster), `cache_key` (SHA-256 da URL), `plan_eviction` (32 MB, mais antigos primeiro), `IconCache::get` sem seguir redirecionamentos
- [x] 1.2 Testes: allowlist (esquema, host parecido, credenciais, porta, URL longa), limite de tamanho, cap e despejo, formatos aceitos e recusados (SVG, HTML), chave e data URL
- [x] 1.3 `src-tauri/src/game_icons.rs`: comando `get_icon`, registrado no `invoke_handler` e com o cache no estado do app

## 2. Dados das APIs

- [x] 2.1 poe2scout: `DefaultCurrency.IconUrl` da liga e `IconUrl` dos itens por categoria viram `Snapshot.icons` e `CurrencyRates.icons` (sem requisição nova)
- [x] 2.2 trade: `item.icon` do resultado de `fetch` vira `Quote.icon` (sem requisição nova)
- [x] 2.3 Teste: ícone da unidade base vem da resposta da liga

## 3. Interface

- [x] 3.1 `gameIcon.ts` (busca única por URL, no máximo três em voo, falha lembrada na sessão) e `GameIcon.svelte` (só monta nas views que o mostram)
- [x] 3.2 `Money.svelte`: número e ícone no tamanho do texto, texto alternativo com o nome da moeda, abreviação sem ícone
- [x] 3.3 Preço da checagem (item e moeda), Riqueza, Build cost, Upgrades, Craft (lista de compra, custo dos planos, legenda do gráfico, nós de moeda, essência e omen) e seletor de unidade
- [x] 3.4 Textos `icon.item` nas 7 línguas

## 4. Docs e verificação

- [x] 4.1 `README.md` e `docs/architecture.md`: o app baixa ícones do CDN da GGG
- [x] 4.2 CSP sem mudança (`img-src 'self' data:` já permite as imagens servidas pelo cache)
- [x] 4.3 Prévias pt-BR com ícones de placeholder em `~/.cache/exiled-shots/icons-game/`

## 5. Revisão (game-icons-fixes)

- [x] 5.1 Falha de ícone volta a ser pedida após 60 s; `invoke` que lança não trava a fila; `CraftIcon` mostra o glifo enquanto carrega ou falha
- [x] 5.2 Cache: `.part` antigos removidos, LRU por mtime, despejo por arquivo, escrita que falha não esconde o ícone
- [x] 5.3 Testes: IDN, IP literal, barra invertida, host com percent-encoding, servidor HTTP local (teto em streaming, sniffing, redirecionamento)
- [x] 5.4 Lista estática da trade (`/api/trade2/data/static`) com trade ligada, uma vez por sessão, com teste sintético
- [ ] 5.5 Ícones de classe e ascensão: o export oficial traz caminhos de arte (`Art/2DArt/...`), mas um caminho direto em `web.poecdn.com/image/` deu 404; sem mapeamento confirmado, não entram
