## 1. Navegação no UI

- [ ] 1.1 Ligar `nav.svelte.ts` no `App.svelte`, substituindo `buildOpen`/`settingsOpen` por `nav.route`
- [ ] 1.2 Nova checagem de preço chama `showPriceCheck()`; botão voltar
- [ ] 1.3 `Placeholder.svelte` para as views ainda sem painel

## 2. Último item checado

- [ ] 2.1 Campo `last_check: Mutex<Option<item_parser::Item>>` no `State`, preenchido a cada price check
- [ ] 2.2 Comando `get_last_check`; nada persistido em disco

## 3. Links entre features

- [ ] 3.1 "Compare to my slot" e "Craft this" no `QuoteView`, com as condições de exibição
- [ ] 3.2 "Upgrades" e "Craft" por slot no Build view (não para únicos)

## 4. Verificação

- [ ] 4.1 `npm run check && npm run build`; CI **App: Build** verde
