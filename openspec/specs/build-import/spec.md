# build-import Specification

## Purpose

Importação de uma build do Path of Building (fork PoE 2): o jogador cola o código de exportação na view Build, o crate `build` o decodifica num `Build` tipado e o app guarda só o código em `build.json`. Sem rede, sem código ou dados do PoB embutidos.

## Requirements

### Requirement: Decodificação do código de exportação

`build::decode` SHALL aceitar o código do "Import/Export Build" do PoB: base64 URL-safe (o alfabeto padrão e padding opcional também), espaços ignorados, inflado com zlib ou gzip, até o XML com raiz `<PathOfBuilding2>` lido com `roxmltree`.

Código: `crates/build/src/lib.rs` (`decode`, `decode_to_xml`, `inflate`), `crates/build/src/xml.rs`

#### Scenario: Código real

- **WHEN** o código de uma fixture `tests/fixtures/real_*.code` é decodificado
- **THEN** o resultado tem classe, ascendência, nível, árvore, skills e itens da build

### Requirement: Limites contra entradas maliciosas

O decodificador MUST recusar código acima de 2 MiB (`CodeTooLong`), XML inflado acima de 8 MiB (`TooLarge`, lendo no máximo esse tanto) e XML com DTD (`allow_dtd: false`, contra bombas de entidades).

Código: `crates/build/src/lib.rs` (`MAX_CODE_LEN`, `MAX_XML_LEN`, `inflate`), `crates/build/src/xml.rs` (`ParsingOptions`)

#### Scenario: Zip bomb

- **WHEN** o código infla para 9 MiB de espaços
- **THEN** `decode` devolve `TooLarge` sem guardar mais de 8 MiB + 1 byte

### Requirement: Erros claros de importação

`decode` SHALL devolver um erro distinto para código vazio, base64 inválido, dado que não é zlib/gzip, texto que não é UTF-8, XML malformado, raiz diferente de `PathOfBuilding2` (sugerindo build de PoE 1), XML sem `<Build>` e atributo inválido.

Código: `crates/build/src/lib.rs` (`DecodeError`)

#### Scenario: Build de Path of Exile 1

- **WHEN** o código decodifica para um XML com raiz `PathOfBuilding`
- **THEN** o erro diz que a raiz é `PathOfBuilding`, esperava `PathOfBuilding2`, e pergunta se é uma build de Path of Exile 1

### Requirement: Itens convertidos e texto bruto preservado

O texto de cada item do PoB SHALL ser convertido para o layout do Ctrl+C do jogo e lido com o `item_parser`; o texto bruto (`raw`) MUST ser sempre guardado, e `item` SHALL ficar `None` quando a conversão ou o parser falhar.

Código: `crates/build/src/item_text.rs`, `crates/build/src/model.rs` (`BuildItem`)

#### Scenario: Item que o parser não lê

- **WHEN** um item do PoB não converte para um texto que o `item_parser` aceita
- **THEN** o `BuildItem` tem `item = None` e `raw` com o texto do PoB

### Requirement: Sem rede e sem código do PoB

O crate `build` MUST NOT fazer requisições: links de sites de build (pobb.in, poe.ninja) não são buscados, e a UI SHALL pedir o código de exportação. Só o formato de exportação SHALL ser lido; código e dados do PoB MUST NOT ser copiados, exceto a lógica do exportador do PoB (MIT), portada com atribuição em `build_export`.

Código: `crates/build/src/lib.rs`, `crates/build/Cargo.toml`, `crates/build_export/`, `NOTICE`, `docs/research/pob-poe2-format.md`

#### Scenario: Link colado

- **WHEN** o jogador cola um link do pobb.in
- **THEN** nenhuma requisição é feita e a importação falha com erro de código inválido

### Requirement: Resumo da build no overlay

`Build::summary` SHALL dar classe, ascendência, nível, skill principal, os grupos de skill do conjunto ativo (com skills e suportes) e o equipamento do conjunto de itens ativo. `Build::equipped_items` SHALL listar uma entrada por item (um item em dois slots aparece uma vez, com os dois) na ordem canônica de slots.

Código: `crates/build/src/summary.rs` (`SLOT_ORDER`, `summary`, `equipped_items`)

#### Scenario: Arma também no swap

- **WHEN** a mesma arma está em "Weapon 1" e "Weapon 1 Swap"
- **THEN** `equipped_items` a lista uma vez com os slots `["Weapon 1", "Weapon 1 Swap"]`

### Requirement: Importar e remover excluem o preço da build

Importar ou remover a build MUST ser recusado enquanto a build está sendo precificada ou alterada, com a mensagem "The build is being priced; cancel it first" (ou "is being changed"). Importar uma nova build SHALL descartar o último preço.

Código: `src-tauri/src/builds.rs` (`busy`, `busy_message`, `import_build`)

#### Scenario: Importar durante o preço

- **WHEN** o jogador tenta importar outra build durante "Price this build"
- **THEN** a importação é recusada com "The build is being priced; cancel it first"

### Requirement: Fixtures reais anonimizadas

Os testes do crate `build` SHALL usar fixtures em `crates/build/tests/fixtures/`: `real_*.code` são exportações reais com identificadores zerados, e as sintéticas MUST dizer isso num comentário de cabeçalho.

Código: `crates/build/tests/real.rs`, `crates/build/tests/decode.rs`, `crates/build/tests/fixtures/`

#### Scenario: Nova fixture

- **WHEN** um PR adiciona uma fixture sintética
- **THEN** a fixture começa com um comentário dizendo que é sintética

### Requirement: Build feita só do equipamento capturado

Sem código importado, o `Build` que as views leem SHALL ser formado pelo equipamento capturado do personagem ativo (`Build::from_character` com `Build::with_equipment`). Com código importado, a build importada MUST permanecer como está (a comparação com o equipamento atual é da change `compare-current-gear`).

Código: `crates/build/src/overlay.rs`, `src-tauri/src/builds.rs` (`Builds::active`)

#### Scenario: Só equipamento

- **WHEN** não há código do PoB e há equipamento capturado
- **THEN** o resumo da build traz a classe, o nível e os itens capturados

### Requirement: Esquecer e reimportar por personagem

Esquecer um personagem SHALL apagar o perfil dele, com a build. Importar, copiar ou remover a build de um personagem SHALL apagar só as mudanças da árvore ao vivo dele; os outros mantêm as suas.

Código: `src-tauri/src/gear.rs` (`forget_character`), `src-tauri/src/passives.rs` (`on_import`)

#### Scenario: Reimportar num personagem

- **WHEN** o jogador importa de novo a build de "Novo"
- **THEN** a árvore ao vivo de "Novo" volta à importada, e a do personagem antigo continua com as mudanças dela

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

Cada id do arquivo MUST existir nos dados do jogo: passiva pelo `PassiveSkills.Id` da árvore da GGG, gema pelo `BaseItemTypes.Id`, ascendência pela tabela `Ascendancy`, slot por `Inventories`, `unique_name` pelos nomes de únicos. Entrada sem id conhecido SHALL ficar de fora e ser contada na confirmação. Skill com `source` no PoB (sem gema) fica de fora.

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
