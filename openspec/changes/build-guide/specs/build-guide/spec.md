## ADDED Requirements

### Requirement: Fonte oficial da árvore

A árvore de passivas SHALL vir do export oficial da GGG (`grindinggear/poe2-skilltree-export`) num commit fixado, com fontes, datas e licença em `docs/research/passive-tree-data.md` e atribuição em `data/NOTICE`. Dados e código do Path of Building MUST NOT ser copiados.

Código: `crates/guide/src/tree.rs`, `docs/research/passive-tree-data.md`, `data/NOTICE`

#### Scenario: Ids do PoB

- **WHEN** o build real `real_0_5_0.code` é cruzado com o export 0.5.5
- **THEN** todos os nós do build existem nos dados da árvore

### Requirement: Dados da árvore fora do repositório

O repositório MUST NOT guardar o arquivo gerado da árvore: só o gerador (`gen-passive-tree`) e `data/passive-tree/manifest.json` com o commit e os SHA-256 do export e do arquivo gerado. O workflow de release SHALL regenerar o arquivo, falhar se um hash diferir do manifest e publicá-lo em `https://exiled.denilsonlehner.com/updates/data/passive-tree/`.

Código: `crates/guide/src/bin/gen-passive-tree.rs`, `data/passive-tree/manifest.json`, `.github/workflows/release.yml` (job `tree-data`)

#### Scenario: Export diferente do fixado

- **WHEN** o job `tree-data` baixa um `data.json` cujo SHA-256 não é o do manifest
- **THEN** o gerador falha e nada é publicado

### Requirement: Dados da árvore verificados no app

O app SHALL baixar os dados da árvore do nosso CDN só no primeiro uso do guia, sem enviar dado do jogador, e SHALL usá-los só quando o SHA-256 bate com o manifest compilado nele; o arquivo verificado fica no cache do app.

Código: `src-tauri/src/guide.rs` (`load_tree`, `download`)

#### Scenario: Arquivo com hash diferente

- **WHEN** o arquivo baixado ou em cache não tem o SHA-256 do manifest
- **THEN** o app não o usa e o guia funciona no modo sem dados da árvore

### Requirement: Passos de passivas

O crate `guide` SHALL tratar os specs da árvore do PoB como estágios de leveling e, com os dados da árvore, ordenar as passivas novas de cada estágio pelo caminho mais curto a partir do que já está alocado, um passo por notable, keystone ou jewel socket, com a ascendência em passos próprios. Sem rede nem Tauri.

Código: `crates/guide/src/passives.rs`, `crates/guide/src/lib.rs`

#### Scenario: Build real

- **WHEN** o guia é gerado a partir de `crates/build/tests/fixtures/real_0_5_0.code`
- **THEN** há passos de passivas, de gemas e de equipamento

#### Scenario: Sem dados da árvore

- **WHEN** os dados da árvore não estão carregados
- **THEN** cada estágio traz um passo com a diferença de nós, sem ordem, rotulado como tal

#### Scenario: Nó fora dos dados

- **WHEN** um nó do build não existe nos dados da árvore
- **THEN** ele aparece num passo sem ordem, rotulado, e os demais seguem ordenados

### Requirement: Passos de gemas e de equipamento

O crate `guide` SHALL gerar passos de gemas por skill set (add/remove/swap por grupo) e de equipamento por item set como `GuideStepKind::Gear` com o `SlotTarget`, só para os slots que mudaram de um set para o outro.

Código: `crates/guide/src/gems.rs`, `crates/guide/src/gear.rs`

#### Scenario: Build sem item set

- **WHEN** o build não tem item set
- **THEN** o guia é gerado sem passos de equipamento e sem erro

#### Scenario: Troca de suporte

- **WHEN** o segundo skill set troca um suporte de um grupo por outro
- **THEN** o guia traz um passo `swap` com as duas gemas

### Requirement: Nível dos passos

O nível de cada passo SHALL vir do título do estágio ("Level 1-12", "Act 2"), do requisito de nível do item ou de uma estimativa que distribui os pontos de passiva entre o nível 1 e o nível do build; o ato SHALL vir do título.

Código: `crates/guide/src/title.rs`, `crates/guide/src/passives.rs`

#### Scenario: Título com faixa

- **WHEN** um spec se chama "Level 1-12"
- **THEN** as passivas dele vão do nível 1 ao 12

### Requirement: Posição do jogador local

A posição no guia SHALL vir do nível digitado pelo jogador, senão do `CharacterProgress` do log (só local, com o log ligado), senão do nível do build; com o log ligado, SHALL acompanhar level up e zona sem ação no jogo e emitir `guide-position`. Nada do log MUST sair da máquina por esta feature.

Código: `src-tauri/src/guide.rs` (`get_guide`, `set_guide_level`, `follow_log`, evento `guide-position`), `crates/guide/src/lib.rs` (`position`)

#### Scenario: Log desligado

- **WHEN** o log está desligado e o jogador digita o nível 30
- **THEN** o painel mostra os próximos passos a partir do nível 30

#### Scenario: Level up com log ligado

- **WHEN** o log registra um level up
- **THEN** o app emite `guide-position` com a nova posição, sem input ao jogo

### Requirement: Guia para o agente só com permissão de progresso

A ferramenta `guide_next_steps` SHALL ser atendida por `guide::agent::next_steps`; nível e zona do log SHALL chegar ao agente só como `SharedProgress` (via `ProgressPermit`). Sem a permissão, o nível MUST vir do dito pelo jogador, do digitado no guia ou do build, nunca do log.

Código: `crates/guide/src/agent.rs`, `src-tauri/src/guide.rs` (`agent_next_steps`), `crates/domain/src/tools.rs`

#### Scenario: Sem opt-in de compartilhamento

- **WHEN** o agente chama `guide_next_steps` sem `ProgressPermit`
- **THEN** a posição usa o nível dito pelo jogador, o digitado no guia ou o do build, e a saída não traz progresso

#### Scenario: Com opt-in de compartilhamento

- **WHEN** o agente chama `guide_next_steps` com `ProgressPermit` e sem nível
- **THEN** a posição usa o nível do log e a saída traz o `SharedProgress`

### Requirement: Painel do guia

O painel SHALL mostrar só os próximos passos (com opção de ver os restantes), permitir marcar um passo como feito (guardado só na máquina) e, nos passos de equipamento, oferecer links para `upgrades` e `craft` do slot (craft só para não únicos). Navegar MUST NOT disparar busca de trade nem leitura de clipboard.

Código: `src/lib/GuidePanel.svelte`, `src/App.svelte`

#### Scenario: Passo de equipamento

- **WHEN** o jogador clica em "Craft it" num passo de equipamento do anel
- **THEN** o overlay navega para a view `craft` com o slot do anel como alvo, sem nenhuma requisição ao trade
