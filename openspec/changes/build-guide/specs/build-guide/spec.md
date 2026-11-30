## ADDED Requirements

### Requirement: Fonte da árvore pesquisada antes de entrar dado

Antes de qualquer dado da árvore de passivas, de gemas ou de zonas entrar em `data/`, SHALL existir `docs/research/passive-tree-data.md` com fontes, datas, licença e política da GGG, e a escolha da fonte SHALL passar pela sessão principal. Dados e código do Path of Building MUST NOT ser copiados.

Código: `docs/research/passive-tree-data.md` (planejado), `data/passive-tree/` (planejado)

#### Scenario: Fonte sem licença clara

- **WHEN** a pesquisa não encontra licença que permita redistribuir o JSON derivado
- **THEN** o dado não entra em `data/` e o guia usa o modo sem dados da árvore

### Requirement: Passos do guia a partir do build

O crate `guide` SHALL converter um `build::Build` em `Vec<domain::GuideStep>` sem rede nem Tauri: passivas por estágio (specs da árvore do PoB, ordenadas pelo caminho mais curto quando há dados da árvore), gemas por nível de requisito (add/remove/swap) e equipamento por item set como `GuideStepKind::Gear` com o `SlotTarget`.

Código: `crates/guide/` (planejado), `crates/domain/src/guide.rs`

#### Scenario: Build real

- **WHEN** o guia é gerado a partir de `crates/build/tests/fixtures/real_0_5_0.code`
- **THEN** há passos de passivas, de gemas e de equipamento

#### Scenario: Sem dados da árvore

- **WHEN** não há dados da árvore em `data/`
- **THEN** os passos de passivas trazem só a diferença de nós entre specs, sem ordem, rotulados como tal

#### Scenario: Build sem item set

- **WHEN** o build não tem item set
- **THEN** o guia é gerado sem passos de equipamento e sem erro

### Requirement: Posição do jogador local

A posição no guia SHALL vir do `CharacterProgress` do log (só local, com o log ligado), do nível digitado pelo jogador ou do nível do build; com o log ligado, SHALL acompanhar level up e zona sem nenhuma ação no jogo e emitir `guide-position`. Nada do log MUST sair da máquina por esta feature.

Código: `src-tauri/src/guide.rs` (planejado: `get_guide`, `set_guide_level`, evento `guide-position`)

#### Scenario: Log desligado

- **WHEN** o log está desligado e o jogador digita o nível 30
- **THEN** o painel mostra os próximos passos a partir do nível 30

#### Scenario: Level up com log ligado

- **WHEN** o log registra um level up
- **THEN** o app emite `guide-position` com a nova posição, sem input ao jogo

### Requirement: Guia para o agente só com permissão de progresso

A ferramenta `guide_next_steps` SHALL ser atendida por `guide::position`; nível e zona do log SHALL chegar ao agente só como `SharedProgress` (via `ProgressPermit`, opt-in do jogador). Sem a permissão, os passos MUST vir só do nível dito pelo jogador ou do nível do build, nunca de uma posição calculada a partir do log.

Código: `crates/domain/src/tools.rs`, `src-tauri/src/agent.rs` (planejado)

#### Scenario: Sem opt-in de compartilhamento

- **WHEN** o agente chama `guide_next_steps` sem `ProgressPermit`
- **THEN** a posição usa o nível dito pelo jogador ou o do build

### Requirement: Painel do guia

O painel SHALL mostrar só os próximos passos, permitir marcar um passo como feito e, nos passos de equipamento, oferecer links para `upgrades` e `craft` do slot. Navegar MUST NOT disparar busca de trade nem leitura de clipboard.

Código: `src/lib/GuidePanel.svelte` (planejado)

#### Scenario: Passo de equipamento

- **WHEN** o jogador clica em "Craft" num passo de equipamento do anel
- **THEN** o overlay abre a view `craft` com o slot do anel como alvo, sem nenhuma requisição ao trade
