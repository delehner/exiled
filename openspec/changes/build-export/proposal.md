## Why

O Denilson pediu (2026-12-12) duas ações de exportação na aba Build: copiar o código do Path of Building que o exiled importou, para colar no planner do Mobalytics, no pobb.in e em sites parecidos, e exportar o build como arquivo `.build` do Build Planner do jogo (formato da GGG, "Build Planner (PoE2 only)", versão 1, em `pathofexile.com/developer/docs/game`), com passivas, gemas e itens. Pedido explícito dele: conta como aprovado (ADR 0008 do handbook), inclusive portar a lógica do exportador do PoB (MIT, com atribuição).

## What Changes

- **Copiar código PoB** (`copy_build_code`): no clique, o código da build ativa vai para o clipboard, com um "Copiado" curto. Só escrita no clipboard, como o **Copy whisper**: nenhuma tecla para o jogo, nada é lido, nunca enquanto um aperto de hotkey usa o clipboard.
- **Exportar .build** (`export_build_file`): crate novo `crates/build_export` (puro), porte de `src/Modules/BuildExportPoE2.lua` do PathOfBuilding-PoE2 (MIT, Copyright (c) 2016 David Gowor; atribuição no código e no `NOTICE`): passivas (id `PassiveSkills` da árvore da GGG, `weapon_set`), ascendência (id da tabela `Ascendancy`), skills (id `BaseItemTypes` da gema ativa principal de cada grupo, com as supports e o texto "Level N, Q% Quality") e `inventory_slots` (mapa de slots do PoB, `unique_name` só quando o nome está na lista de únicos do jogo, texto do item em `additional_text`). Id que não está nos dados do jogo fica de fora e é contado; skill dada por item, pela árvore ou por configuração do PoB (sem gema) fica de fora. Um arquivo por build (o exiled não conhece os loadouts do PoB).
- **Dados de ids do jogo** (`build_export::data`): gemas (id `BaseItemTypes`, nome e efeito concedido, que o PoB grava como `skillId`), ascendências, inventários e nomes de únicos, exportados das tabelas do patch 1.0 (`1.0.0.2.3`) pelo `pathofexile-dat` fixado (`cargo xtask build-export-data`). Só `data/build-export/manifest.json` (patch, arquivo, SHA-256, tamanho) entra no git; os workflows de release e de dados geram de novo, conferem com o manifest e publicam em `updates/data/build-export/`. O app baixa uma vez na partida (um GET ao nosso site), confere o hash e guarda no cache. A exportação em si não usa rede: lê a árvore passiva em cache do guia e esses ids; sem os ids, o arquivo sai só com a árvore e a aba diz isso.
- **Arquivo**: escrito só pelo diálogo nativo de salvar (`fs_save.rs`, o mesmo do "Save .build" do guia), que abre em `Documentos\My Games\Path of Exile 2\BuildPlanner` (Documentos pela API de known folders do Windows, que segue o redirecionamento do OneDrive) quando a pasta existe, com o nome `<build>.build` limpo; o Windows pergunta antes de substituir. A confirmação mostra o caminho, "Abrir pasta" (`open_build_export_folder`) e, num (i), que também dá para enviar em pathofexile2.com → My Account → Builds.
- **Inegociáveis** (`CLAUDE.md`, `openspec/config.yaml`): a escrita do `.build` agora tem dois botões (guia e aba Build), pelo mesmo escritor; o clipboard ganha a escrita do "Copiar código PoB".
- `build::SkillGroup.source` (atributo `source` do PoB) para reconhecer skills concedidas.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `build-import`: copiar o código, exportar `.build`, dados de ids do jogo; o requisito "Sem rede e sem código do PoB" passa a permitir o porte da lógica de exportação com atribuição.

## Impact

- `crates/build_export/` (novo), `crates/build/src/{model,xml}.rs`, `xtask/src/build_export_data.rs`, `xtask/src/main.rs`, `data/build-export/`, `src-tauri/src/{build_export,builds,fs_save,lib}.rs`, `src-tauri/permissions/overlay.toml`, `src/lib/BuildExportActions.svelte`, `src/lib/BuildPanel.svelte`, catálogos, mocks do preview, `.github/workflows/{release,data}.yml`, `CLAUDE.md`, `openspec/config.yaml`, `NOTICE`, `data/NOTICE`.
- Inegociáveis: nenhuma entrada ao jogo, nenhuma leitura nova; a única escrita é o arquivo que o jogador confirma no diálogo; nada é enviado (o upload no site da GGG é manual, do jogador).
- Sem dependência nova.
