## 1. Domínio

- [x] 1.1 `domain::kind`: `ItemKind`, `classify`, `HubAction` por tipo, slots válidos (`use_slots`)
- [x] 1.2 `GearStore::use_item` e `BuildTargets` (definir e restaurar)
- [x] 1.3 `item_parser::effect_lines`; `BuildSummary::gem_uses`

## 2. App

- [x] 2.1 `targets.rs`: `classify_item`, `use_as_current`, `set_build_target`, `restore_build_target`, `gem_in_build`, `add_gem_to_build`, `build-targets.json`
- [x] 2.2 `Builds`: alvos do jogador sobre a build importada (`set_targets`)

## 3. Interface

- [x] 3.1 View do item roteada por tipo; etiqueta do tipo; `KindActions`
- [x] 3.2 Textos nos 7 catálogos; prévias pt-BR em `~/.cache/exiled-shots/f2/`

## 4. Testes

- [x] 4.1 Classificação por tipo (fixtures reais e sintéticas); ações por tipo
- [x] 4.2 "Usar como meu item atual" escreve no personagem e no slot certos, com uma única leitura
- [x] 4.3 Alvo da build: definir, restaurar, persistência

## 5. Revisão (capture-f2-fixes)

- [x] 5.1 Nível do log só chega ao assistente (guia) com o `ProgressPermit`
- [x] 5.2 Edições locais por build, lista compacta com Restaurar/Remover; limites de leitura
- [x] 5.3 Progresso de preço com `set`, `write_atomic` com fsync e limpeza de `*.tmp`
