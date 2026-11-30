## Why

Depois do guia mostrar o aviso do Build Planner do jogo, o Denilson decidiu (2026-11-30) que o exiled salve o arquivo `.build` dele, com um botão "Save .build" no guia, para o jogador ver a árvore inteira no jogo sem passar pelo Path of Building. Decisão dele (ADR 0008 do handbook): conta como aprovada, inclusive a mudança no inegociável "no client file changes".

## What Changes

- **Inegociável ajustado** (`CLAUDE.md`, `openspec/config.yaml`): única exceção, salvar com confirmação do jogador, por um diálogo de salvar, um arquivo `.build` novo na pasta do Build Planner do jogo; nenhuma outra escrita em pasta do cliente.
- `guide::build_file` (puro): `BuildFile::from_build(build, tree)` gera o JSON no formato que o Path of Building 2 escreve no "Export to in-game build planner" (`src/Modules/BuildExportPoE2.lua` do `PathOfBuilding-PoE2`, #2432, que cita `pathofexile.com/developer/docs/game#buildplanner`; a página da GGG não pôde ser aberta para conferir): `name`, `ascendancy` (id de ascendência da GGG, ex. "Mercenary3"), `passives` (`id` = id em texto do nó na GGG, `weapon_set` 0/1/2) e `skills`/`inventory_slots` vazios. As gemas ficam de fora porque o PoB grava nelas o `gameId` dos dados dele, que o export do build não traz (o `gemId` do XML é a chave do PoB e difere do `gameId` em 786 de 967 gemas); os itens, porque o PoB usa um mapa de slots dos dados dele. Nada é copiado do PoB.
- Dados da árvore: o gerador guarda o id em texto do nó (`game_id`, campo `id` do export da GGG; o PoB usa o mesmo `PassiveSkills.Id`). Ainda schema 2 (não publicado), manifest regenerado.
- Shell `save_build_file`: só no clique; abre o diálogo nativo de salvar do Windows (`rfd`, `IFileSaveDialog`, que pergunta antes de substituir) em `Documents\My Games\Path of Exile 2\BuildPlanner` se a pasta existir, senão em Documents (nenhuma pasta é criada), com o nome do build; sem confirmação nada é escrito; com extensão trocada para `.build`, um arquivo existente nunca é substituído.
- UI: botão "Save .build" no aviso do Build Planner, texto atualizado.
- Dependência nova: `rfd` 0.17 sem features padrão, só Windows (1 crate; `docs/dependencies.md`).

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `build-guide`: arquivo do Build Planner e o botão de salvar.

## Impact

- `crates/guide/src/build_file.rs`, `crates/guide/src/tree.rs`, `crates/guide/tests/`, `data/passive-tree/manifest.json`, `src-tauri/src/guide.rs`, `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml`, `Cargo.lock`, `src/lib/GuidePanel.svelte`, `CLAUDE.md`, `openspec/config.yaml`, `README.md`, `docs/install.md`, `docs/dependencies.md`, `docs/research/passive-tree-data.md`, `data/NOTICE`.
- Inegociáveis: nenhuma entrada ao jogo, nenhuma leitura nova; a única escrita é o arquivo que o jogador confirma no diálogo.
