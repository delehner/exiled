## 1. Backend

- [x] 1.1 Campos `hotkey_check_price`, `hotkey_show_listings`, `hotkey_open_craft`, `hotkey_update_wealth`, `wealth_add_stacks` em `settings.rs` (padrão `false`, arquivo antigo carrega)
- [x] 1.2 O aperto só emite `parsed` (com `pricing`) e roda a busca só com o preço automático ligado; comando `check_price` para o clique
- [x] 1.3 Anúncios: `pricing::ListingsPage`, `Pricer::listings`/`more_listings`, dez por vez, mesmo limitador e cache; comandos `get_listings`, `more_listings`, `get_item_search`, `craft_listings`
- [x] 1.4 `copy_whisper` (sem restaurar) e `open_trade_page` (URL da busca guardada, nunca do webview)
- [x] 1.5 Riqueza: contagens guardadas com hora, `wealth_apply_stack` (substituir ou somar), desfazer, linha do equipamento

## 2. Interface

- [x] 2.1 `ItemHub`, `PriceHero`, `ListingStrip`, `ConfidenceBar`, `BuildChip`, `InfoTip` no estilo aprovado
- [x] 2.2 `ListingsList` na tela do item e em "Comprar ou craftar"
- [x] 2.3 Seção "Quando eu aperto o atalho de preço" nas configurações, `WealthStack`, idade por moeda e linha automática na Riqueza
- [x] 2.4 Textos nos 7 catálogos de i18n

## 3. Documentação

- [x] 3.1 `CLAUDE.md`, `README.md`, `docs/`, site
