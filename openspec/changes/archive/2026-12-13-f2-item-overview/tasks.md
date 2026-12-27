## 1. Rota do F2

- [x] 1.1 `routeForCheck` em `routes.ts`: o aperto abre sempre `{ view: "price" }`; `showPriceCheck` usa a função; `onCheck` não navega mais para o craft
- [x] 1.2 Testes em `routes.test.mjs`: a rota do aperto é a visão do item e nada no `onCheck` abre o craft

## 2. Configuração

- [x] 2.1 Opção "Abrir o guia de craft" fora do grupo "Com F2"; `hotkey_open_craft` fora de `types.ts`, `sections.ts`, `telemetry.ts` e dos catálogos
- [x] 2.2 `settings.rs` sem o campo; teste: arquivo antigo com `hotkey_open_craft: true` carrega e o campo não volta ao salvar

## 3. Docs

- [x] 3.1 `README.md` e `docs/install.md`
