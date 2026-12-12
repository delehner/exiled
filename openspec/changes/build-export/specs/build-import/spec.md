## MODIFIED Requirements

### Requirement: Sem rede e sem código do PoB

O crate `build` MUST NOT fazer requisições: links de sites de build não são buscados, e a UI SHALL pedir o código de exportação. Código e dados do PoB MUST NOT ser copiados; a única exceção é o crate `build_export`, que porta a lógica do exportador do PoB (`BuildExportPoE2.lua`, MIT) com atribuição no código e no `NOTICE`, e escreve só ids dos dados da GGG.

Código: `crates/build/src/lib.rs`, `crates/build_export/src/lib.rs`, `NOTICE`, `src/lib/BuildPanel.svelte`

#### Scenario: Link colado

- **WHEN** o jogador cola um link do pobb.in
- **THEN** nenhuma requisição é feita e a importação falha com erro de código inválido

## ADDED Requirements

### Requirement: Copiar o código PoB

A aba Build SHALL ter "Copiar código PoB" com uma build importada: no clique, o código da build ativa vai para o clipboard e a aba mostra "Copiado" por uns 2 s. É só escrita no clipboard: MUST NOT enviar tecla ao jogo nem ler o clipboard, e MUST NOT escrever enquanto um aperto de hotkey usa o clipboard. O código MUST NOT ir para o log.

Código: `src-tauri/src/build_export.rs` (`copy_build_code`), `src/lib/BuildExportActions.svelte`

#### Scenario: Copiar para o planner

- **WHEN** o jogador clica em "Copiar código PoB" com uma build importada
- **THEN** o código está no clipboard, a aba mostra "Copiado" e nada é enviado ao jogo

#### Scenario: Hotkey em andamento

- **WHEN** o clique chega enquanto o price check usa o clipboard
- **THEN** nada é escrito e a aba mostra que o clipboard está em uso

### Requirement: Arquivo .build no formato da GGG

"Exportar .build" SHALL converter a build ativa (árvore, skills e itens ativos; um arquivo por build) no `Build` da GGG, versão 1, só com os campos documentados: `name`, `description`, `ascendancy`, `passives` (`id`, `weapon_set`), `skills` (`id`, `additional_text`, `support_skills`) e `inventory_slots` (`inventory_id`, `slot_x`, `slot_y`, `unique_name`, `additional_text`).

Código: `crates/build_export/src/convert.rs`, `crates/build_export/tests/export.rs`

#### Scenario: Código PoB real

- **WHEN** o jogador exporta uma build importada de um código real do PoB 2
- **THEN** o JSON tem só os campos documentados pela GGG, cada passiva com o conjunto de armas dela e cada grupo ativo como uma skill com as supports

### Requirement: Só ids que existem no jogo

Cada id do arquivo MUST existir nos dados do jogo: passiva pelo `PassiveSkills.Id` da árvore da GGG, gema pelo `BaseItemTypes.Id`, ascendência pela tabela `Ascendancy`, slot por `Inventories`, `unique_name` pelos nomes de únicos. Entrada sem id conhecido SHALL ficar de fora e ser contada na confirmação. Skill dada por item, pela árvore ou por configuração do PoB (sem gema) fica de fora.

Código: `crates/build_export/src/convert.rs`, `crates/build_export/src/data.rs` (`Index::gem_id`)

#### Scenario: Id desconhecido

- **WHEN** uma gema ou um nó não está nos dados do jogo
- **THEN** a entrada não é escrita e a confirmação diz quantas ficaram de fora

#### Scenario: Efeito de várias gemas

- **WHEN** o `skillId` do PoB pertence a várias gemas do jogo (as penetrações)
- **THEN** vale a gema cujo nome ou id bate com o do PoB; sem uma só correspondência, ela fica de fora

### Requirement: Textos de gema e item como o PoB

Skill SHALL levar "Level N" ou "Level N, Q% Quality" em `additional_text`, e support nível 1 sem qualidade nenhum texto. Slot SHALL levar o nome do item em negrito na cor da raridade e as linhas dele, sem `{ }`.

Código: `crates/build_export/src/convert.rs` (`gem_text`, `item_text`)

#### Scenario: Gema com qualidade

- **WHEN** a gema ativa tem nível 20 e 20% de qualidade
- **THEN** o texto dela é "Level 20, 20% Quality"

### Requirement: Arquivo .build só pelo diálogo de salvar

O arquivo SHALL ser escrito só no clique, onde o jogador confirma o diálogo nativo de salvar, que abre em `My Games\Path of Exile 2\BuildPlanner` dos Documentos (`FOLDERID_Documents`, segue o OneDrive) quando a pasta existe, sem criar pasta. Arquivo existente MUST NOT ser substituído sem a confirmação do diálogo. A exportação MUST NOT usar rede.

Código: `src-tauri/src/build_export.rs` (`export_build_file`), `src-tauri/src/fs_save.rs` (`save_file`)

#### Scenario: Nome já existe

- **WHEN** já há um arquivo com esse nome
- **THEN** o Windows pergunta antes de substituir, e sem confirmação nada é escrito

#### Scenario: Cancelar

- **WHEN** o jogador cancela o diálogo
- **THEN** nada é escrito e a aba não mostra confirmação

### Requirement: Nome do arquivo limpo

O nome sugerido SHALL ser `<nome da build>.build`, com `\ / : * ? " < > |` e caracteres de controle trocados por `-`, pontos e espaços das pontas tirados, nome reservado do Windows com `_` na frente, até 100 caracteres, e "Unnamed" quando vazio.

Código: `crates/build_export/src/file_name.rs`

#### Scenario: Nome com barras

- **WHEN** o nome da build é `Witch: Fire/Ice?`
- **THEN** o nome sugerido é `Witch- Fire-Ice-.build`

### Requirement: Confirmação da exportação

Depois de salvar, a aba SHALL mostrar o arquivo e a pasta, que o jogo carrega sozinho quando é a pasta do Build Planner, "Abrir pasta" e, num (i), que também dá para enviar em pathofexile2.com → My Account → Builds. "Abrir pasta" MUST abrir só a pasta da última exportação, nunca um caminho vindo da página.

Código: `src-tauri/src/build_export.rs` (`open_build_export_folder`), `src/lib/BuildExportActions.svelte`

#### Scenario: Salvar na pasta do Build Planner

- **WHEN** o jogador confirma o diálogo na pasta do Build Planner
- **THEN** a aba mostra o caminho, que o jogo carrega o arquivo, e "Abrir pasta"

### Requirement: Ids do jogo publicados e verificados

Os ids SHALL vir das tabelas de um patch fixado, MUST NOT entrar no git (só o manifest) e SHALL ser publicados só quando o arquivo gerado bate com o manifest. O app SHALL baixá-los uma vez na partida do nosso site e conferir o SHA-256; sem eles, o arquivo sai só com as passivas.

Código: `xtask/src/build_export_data.rs`, `crates/build_export/src/data.rs`, `src-tauri/src/build_export.rs` (`start`), `.github/workflows/release.yml`, `.github/workflows/data.yml`

#### Scenario: Arquivo adulterado

- **WHEN** o arquivo baixado não tem o SHA-256 do manifest
- **THEN** ele é recusado e a exportação sai só com a árvore passiva
