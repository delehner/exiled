## 1. Backend

- [x] 1.1 `crafting::custom`: catálogo (classes e bases), conjunto de mods de uma base num nível, validação do alvo personalizado
- [x] 1.2 `CraftSource::Custom` e os comandos `craft_catalog`, `craft_mod_pool`, `craft_validate_custom`
- [x] 1.3 Testes da validação (limites, grupos, tiers, fraturado, profanado)

## 2. Tela

- [x] 2.1 Aba Craft com ícone de bigorna; rota `craft` com alvo opcional
- [x] 2.2 Tela de início com as três origens; construtor de item personalizado; "Trocar item"
- [x] 2.3 Item personalizado guardado em memória
- [x] 2.4 Textos nos 7 catálogos; mock do preview

## 3. Verificação

- [x] 3.1 `cargo fmt`, clippy (Linux e Windows), `cargo test --workspace --exclude exiled`, `npm run check && npm run build && npm test`, `openspec validate --all --strict`
- [x] 3.2 Capturas em pt-BR: tela de início, construtor e barra de abas na largura mínima
