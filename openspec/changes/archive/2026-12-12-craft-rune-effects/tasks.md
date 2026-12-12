## 1. Efeitos de runa

- [x] 1.1 `ItemEffect` lido das linhas de runa, encantamento e implícito (`SlotTarget::from_item`), copiado para `CraftTarget`
- [x] 1.2 xtask exporta os mods das famílias de runa; `Engine::influence_tag`, `influence_families`, `with_base_effects`
- [x] 1.3 `EnginePlanner::with_effects`: mapear, validar e planejar com os limites e o conjunto estendidos; nota para família sem par nos dados

## 2. Tela

- [x] 2.1 Chips dos efeitos na base (Craft e item personalizado)
- [x] 2.2 Construtor: "Runas e encaixes"; `craft_mod_pool` e a validação com os efeitos
- [x] 2.3 Textos nos 7 catálogos

## 3. Verificação

- [x] 3.1 Testes: leitura das linhas, limites, conjunto estendido, alvo antigo sem `effects`, luvas reais
- [x] 3.2 `cargo fmt`, clippy (Linux e Windows), `cargo test --workspace --exclude exiled`, `npm run check && npm run build && npm test`, `openspec validate --all --strict`
