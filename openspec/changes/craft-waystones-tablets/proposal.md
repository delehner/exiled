## Why

Waystones e tablets não tinham dados de crafting porque o limite de afixos por raridade não vem dos arquivos do jogo. O Denilson trouxe a evidência de itens reais: uma waystone rara tier 16 com 3 prefixos e 3 sufixos, e um tablet raro (Ritual, ilvl 81) com 2 prefixos e 2 sufixos. Com isso os dois entram nos dados, pedido por ele.

## What Changes

- **Waystones (classe `Map`, domínio `area`) e tablets (classe `TowerAugmentation`, domínio `tablet`)** entram nos dados: bases, mods, tiers e pesos lidos do jogo. O peso `default` dos mods desses domínios vale "qualquer waystone" / "qualquer tablet" (lido como as tags `map` e `tower_augment`), então nenhum mod deles cai em equipamento. Outros itens de área (logbooks, itens de mapa avulsos) não viram base. Stats só de exibição (`dummy_stat_*`) não são stat.
- **Limites** em `class_limits`, cada um com nota em `class_limits_sources`: waystone mágica 1+1 e rara 3+3 (confirmada por um item no jogo, 2026-11-30); tablet mágico 1+1 e raro 2+2 (observado em um item, pode ser um piso: rever com os dados da 1.0).
- Os métodos de cada classe seguem os dados: orbes de raridade e o Divine Orb valem; ossos de profanação não (por tag de classe); o Fracturing Orb não vale em waystones nem tablets (`class_excluded_methods` em `rules.json`, com nota de fonte: o Denilson, no jogo). Item corrompido continua planejado como o item sem corrupção, com a nota.
- Os dados reais precisam ser regerados (**App: Data**); nenhum campo novo. Sem dependência nova.

## Capabilities

### Modified Capabilities

- `crafting-planner`: requisitos adicionados abaixo.

## Impact

- `xtask/src/main.rs`, `xtask/rules/forbidden-rites/rules.json`, testes (`crates/crafting/tests/{more_classes,league_data}.rs`), `CLAUDE.md`, `data/README.md`.
- Inegociáveis: nada é lido do jogo nem enviado a ele; nenhuma requisição nova.
