## 1. Pricing

- [x] 1.1 `Pricer::price_rare`: resultado por item (cotação 10 min, sem anúncios ou erro 2 min, idade na tela), fila em ordem, espera pelo limitador sem enviar nada, `on_trade_wait`; testes `the_same_item_is_searched_once_within_its_ttl`, `item_results_expire`, `a_rate_limited_check_waits_its_turn_and_says_so`
- [x] 1.2 Busca editável sem mods casados; teste `all_lines_unknown_still_gives_an_editable_search`

## 2. Overlay

- [x] 2.1 `trade-wait` no item e no selo do F2, chaves `trade.waiting` e `hud.wait` nos 7 idiomas; guarda em `scripts/shell-guards.test.mjs`
