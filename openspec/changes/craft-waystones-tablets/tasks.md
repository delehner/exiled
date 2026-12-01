## 1. Dados

- [x] 1.1 Gerador lê bases e mods dos domínios `area` (só classe `Map`) e `tablet`, com `default` lido como a tag da classe
- [x] 1.2 `rules.json`: `class_limits` e `class_limits_sources` de `Map` (3+3) e `TowerAugmentation` (2+2)

## 2. Testes

- [x] 2.1 Mods de waystone e de tablet só rolam na própria classe (`league_data`)
- [x] 2.2 Planner mapeia waystones e cada tipo de tablet; texto de tablet sintético

## 3. Métodos por classe

- [x] 3.1 `class_excluded_methods` (com nota de fonte) nas regras, aplicado por `usable_on`, `Engine::check` e o modelo agrupado: sem Fracturing Orb em waystones e tablets, Divine permitido
- [x] 3.2 Gerador falha se um mod ficar sem stat depois de tirar os marcadores
