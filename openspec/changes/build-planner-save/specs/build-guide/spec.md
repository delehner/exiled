## ADDED Requirements

### Requirement: Arquivo do Build Planner

O crate `guide` SHALL gerar, do spec selecionado do build e dos dados da árvore, o `.build` do Build Planner do jogo no formato do exportador do Path of Building 2: `name`, `ascendancy` quando houver nó de ascendência, `passives` com o id em texto do nó na GGG e o `weapon_set` (0, 1 ou 2), e `skills` e `inventory_slots` vazios. Nós sem id nos dados SHALL ficar de fora.

Código: `crates/guide/src/build_file.rs`, `crates/guide/src/tree.rs` (`game_id`)

#### Scenario: Build sintético

- **WHEN** o arquivo é gerado do build sintético com a árvore sintética
- **THEN** o JSON traz o nome, a ascendência `Tester1`, um passivo por nó alocado em ordem de id e listas vazias de skills e itens

#### Scenario: Passiva de weapon set

- **WHEN** um nó está no `WeaponSet2` do spec
- **THEN** ele sai com `weapon_set` 2

### Requirement: Salvar só pelo diálogo

O app SHALL escrever o `.build` só no clique em "Save .build" e só no caminho que o jogador confirma num diálogo nativo de salvar, que começa na pasta `Documents\My Games\Path of Exile 2\BuildPlanner` quando ela existe (senão em Documents) e nunca cria pasta. Um arquivo existente MUST NOT ser substituído sem a pergunta do diálogo. Nenhuma outra escrita em pasta do jogo é permitida.

Código: `src-tauri/src/guide.rs` (`save_build_file`), `src/lib/GuidePanel.svelte`

#### Scenario: Cancelar

- **WHEN** o jogador fecha o diálogo sem salvar
- **THEN** nada é escrito

#### Scenario: Pasta do Build Planner não existe

- **WHEN** a pasta do Build Planner não existe
- **THEN** o diálogo abre em Documents e nenhuma pasta é criada
