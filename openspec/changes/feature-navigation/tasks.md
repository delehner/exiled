## 1. Navegação no UI

- [x] 1.1 Ligar `nav.svelte.ts` no `App.svelte`, substituindo `buildOpen`/`settingsOpen` por `nav.route`
- [x] 1.2 Nova checagem de preço chama `showPriceCheck()`; botão voltar; linha de abas
- [x] 1.3 `Placeholder.svelte` para as views ainda sem painel

## 2. Último item checado

- [x] 2.1 Campo `last_check: Mutex<Option<item_parser::Item>>` no `State`, preenchido a cada price check e limpo quando a checagem não acha item
- [x] 2.2 Comando `get_last_check`; nada persistido em disco
- [x] 2.3 Comando `item_slots` (embrulha `domain::slot::slots_for_item_class`)

## 3. Links entre features

- [x] 3.1 "Compare to my slot" e "Craft this" no resultado do price check, com as condições de exibição
- [x] 3.2 "Upgrades" e "Craft" por slot no Build view (não para únicos)
- [x] 3.3 "Craft vs buy" por slot na tabela de custo do build (não para únicos)

## 4. Verificação

- [x] 4.1 `npm run check && npm run build`; `cargo fmt`, `clippy -D warnings`, `cargo test`; clippy do `src-tauri` para `x86_64-pc-windows-msvc`
- [ ] 4.2 CI **App: Build** verde
