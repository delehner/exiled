## 1. Parser

- [x] 1.1 `item_parser::lang`: `ClientLanguage`, `Realm`, `Dictionary`, `Labels`, `Index`, `Published`, `parse_localized`, `candidates`, `translate`
- [x] 1.2 `Item.language`; `ParseError::UnknownLanguage` e `UnsupportedLanguage`
- [x] 1.3 Fixtures sintéticas por idioma (strings do site oficial de trade) e teste com os dicionários gerados (`EXILED_ITEM_TEXT`, ignorado por padrão)

## 2. Dados

- [x] 2.1 `cargo xtask item-text`: listas do site em inglês e de cada idioma, pareamento por id, posição e âncoras, índice e arquivos por hash
- [x] 2.2 `xtask/rules/item-text/<code>.json` para pt-BR, es, ru, ja, ko e zh-CN (Tencent, só para recusar)
- [x] 2.3 Publicação em `updates/data/item-text/` pelos workflows de release e **App: Data**

## 3. App e UI

- [x] 3.1 `src-tauri/src/item_text.rs`: índice, cache verificado, download por idioma, nova leitura do mesmo texto
- [x] 3.2 `game_language` nas configurações; eventos `unsupported_language` e `unknown_language`
- [x] 3.3 Mensagens na UI e seletor **Game client language**
- [x] 3.4 Docs: pesquisa, `CLAUDE.md`, `data/README.md`, `docs/release.md`, `docs/launch-day.md`

## 4. Verificação

- [x] 4.1 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build`, `openspec validate --all --strict`
- [ ] 4.2 Capturas reais (Ctrl+C e Ctrl+Alt+C) de cada cliente no lançamento; rótulos à mão a partir delas
