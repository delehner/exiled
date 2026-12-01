## 1. Dados

- [x] 1.1 Gerador lê bases e mods do domínio `flask` (frascos e amuletos)
- [x] 1.2 `rules.json`: `class_limits` de `LifeFlask`, `ManaFlask` e `UtilityFlask` (só mágico, 1+1)

## 2. Planner

- [x] 2.1 `Engine::usable_on`, `check` do engine e do modelo agrupado recusam método que leva a raridade sem espaço
- [x] 2.2 Limite de afixos do alvo pela maior raridade que a classe segura (`RarityLimits::top`)
- [x] 2.3 Base de item mágico achada dentro da linha de nome
- [x] 2.4 `CraftError::NotCraftable` para Relics, texto nos 7 idiomas

## 3. Testes

- [x] 3.1 `crates/crafting/tests/more_classes.rs` (fixture sintética no formato real; dados reais pulam sem `data/`)
