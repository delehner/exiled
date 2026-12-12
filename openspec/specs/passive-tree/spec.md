# passive-tree Specification

## Purpose

Árvore de passivas ao vivo por personagem: importada uma vez do Path of Building e mantida em dia pelas linhas de passiva alocada ou desalocada do log do jogo (atlas ignorado), salva localmente com escrita atômica e limpa por uma nova importação. A aba Build mostra a árvore ao vivo e um aviso de divergência; Upgrades, Guia e a Build view a leem, e o assistente só com o opt-in de compartilhar o log.

## Requirements

### Requirement: Eventos de passivas do log

As linhas `Successfully allocated|unallocated passive skill id: <id>, name: <nome>` SHALL virar `PassiveAllocated` e `PassiveUnallocated`, com o horário da linha; chat ou outro formato MUST NOT gerar o evento. O log mostra essas linhas para a árvore do personagem e a do atlas, só da sessão corrente, e não tem linha de respec, de "resetar passivos" nem marcador de weapon set.

Código: `crates/log_watcher/src/parse.rs` (`passive`, `Event::PassiveAllocated`, `Event::PassiveUnallocated`)

#### Scenario: Alocação e devolução

- **WHEN** chegam `Successfully allocated passive skill id: ranged31, name: Careful Aim` e depois `Successfully unallocated passive skill id: ranged31, name: Careful Aim`
- **THEN** saem um `PassiveAllocated` e um `PassiveUnallocated`, com id `ranged31`, o nome e o horário de cada linha

#### Scenario: Chat imitando a linha

- **WHEN** um jogador digita no chat `Successfully allocated passive skill id: ranged31, name: Careful Aim`
- **THEN** a linha não gera evento

### Requirement: Árvore do personagem x atlas

O id da passiva SHALL ser procurado nos dados da árvore que a importação já usa (`game_id` do nó): achado, é uma passiva do personagem; id que os dados não têm e começa com `Atlas`, ou que não tem nome único na árvore, é do atlas e MUST ser ignorado. Sem dados da árvore, só o prefixo `Atlas` SHALL separar o atlas; o resto MUST ficar como desconhecido, com o nome, sem mudar a alocação.

Código: `crates/guide/src/live.rs` (`Classifier::kind`), `crates/build/src/live_tree.rs` (`Kind`)

#### Scenario: Passiva do atlas

- **WHEN** chega a alocação de `AtlasBiomeForestNotable4_`
- **THEN** a árvore do personagem não muda e a mudança não aparece na lista

#### Scenario: Sem dados da árvore

- **WHEN** os dados da árvore não estão disponíveis e chega a alocação de `ranged31`
- **THEN** a mudança fica guardada como desconhecida e a alocação não muda até haver dados

### Requirement: Árvore ao vivo por personagem

A árvore de cada personagem SHALL partir da alocação importada do PoB e aplicar as mudanças do log em ordem, pelo nome que o log já dá (subida de nível). Mudanças lidas com o personagem desconhecido MUST esperar o nome na mesma sessão e, se ela acaba antes, MUST ser descartadas e contadas. Linha já lida MUST NOT ser aplicada de novo.

Código: `crates/build/src/live_tree.rs` (`LiveTrees::ingest`, `view`, `start_session`), `src-tauri/src/passives.rs`

#### Scenario: Mudanças em ordem

- **WHEN** a importação tem os nós 1, 2 e 3 e o log aloca o 5, devolve o 1 e aloca o 7
- **THEN** a árvore ao vivo tem os nós 2, 3, 5 e 7

#### Scenario: Personagem conhecido depois

- **WHEN** uma alocação chega antes de qualquer subida de nível e a subida de nível do personagem chega depois
- **THEN** a alocação é atribuída a esse personagem

#### Scenario: Sessão termina sem personagem

- **WHEN** duas alocações esperam o nome e o jogador volta à seleção de personagem
- **THEN** elas são descartadas e a tela mostra "2 alterações não atribuídas"

#### Scenario: App reaberto

- **WHEN** o app abre e o backfill do log traz linhas já aplicadas
- **THEN** só as linhas depois da posição guardada são aplicadas

### Requirement: Divergência

A importação do PoB pode ser o plano, não a árvore atual: alocar um nó já alocado MUST NOT ser divergência. SHALL marcar a árvore como possivelmente desatualizada ("a árvore pode estar desatualizada, reimporte") só a devolução de nó não alocado, o estouro de 2000 mudanças e uma lacuna detectada na leitura do log.

Código: `crates/build/src/live_tree.rs` (`LiveTrees::view`, `detect_gap`, `LiveView::diverged`), `src/lib/TreeLive.svelte`

#### Scenario: Devolução de nó não alocado

- **WHEN** o log devolve um nó que a árvore ao vivo não tem alocado
- **THEN** o aviso de árvore desatualizada aparece

#### Scenario: Alocação de nó já alocado

- **WHEN** o log aloca um nó que a importação já tem
- **THEN** nenhum aviso aparece

#### Scenario: Limites conhecidos

- **WHEN** o horário de verão vira ou o backfill de 512 KiB não alcança linhas antigas
- **THEN** linhas podem ser tomadas por já lidas ou perdidas, e só a lacuna detectável (leitura que começa depois da posição guardada sem linha que a ligue) é avisada

#### Scenario: Lacuna

- **WHEN** o app abre e o backfill só traz linhas depois da posição guardada
- **THEN** o aviso aparece

### Requirement: Persistência atômica e reimportação

As mudanças, com o horário do log, SHALL ser salvas em `passives.json` (nunca o código do PoB), de forma atômica (nome temporário único e rename), uma gravação de cada vez. Arquivo inválido MUST virar estado vazio, sem o conteúdo no log. Uma nova importação, ou a remoção da build, SHALL apagar as mudanças do personagem ativo (change `build-per-character`).

Código: `crates/build/src/live_tree.rs` (`LiveStore`), `src-tauri/src/passives.rs` (`on_import`), `src-tauri/src/builds.rs`

#### Scenario: Reinício do app

- **WHEN** há mudanças salvas e o app reinicia
- **THEN** a árvore ao vivo volta com as mesmas mudanças

#### Scenario: Reimportar do PoB

- **WHEN** o jogador importa o código do PoB de novo
- **THEN** a árvore do personagem ativo volta a ser a importada, com 0 mudanças

### Requirement: Aba Build e consumidores

A seção da árvore na aba Build SHALL mostrar "Árvore: importada do PoB + N mudanças pelo log", as últimas mudanças (+/- nome) e o botão "Reimportar do PoB" (que abre a importação), com cores só da paleta do tema e textos nos 7 idiomas. A build ativa lida por Melhorias, Guia e pela própria aba SHALL refletir a árvore ao vivo.

Código: `src/lib/TreeLive.svelte`, `src/lib/BuildPanel.svelte`, `src-tauri/src/builds.rs` (`Builds::active`, `set_live_nodes`)

#### Scenario: Doze mudanças

- **WHEN** o log fez 12 mudanças na árvore do personagem
- **THEN** a seção mostra "Árvore: importada do PoB + 12 mudanças pelo log" e as últimas mudanças

#### Scenario: Guia

- **WHEN** o log aloca um nó que o guia mandava alocar depois
- **THEN** o guia calcula os passos com esse nó já alocado

### Requirement: Assistente só vê a árvore ao vivo com o opt-in

As ferramentas do assistente SHALL ler a árvore ao vivo e os nomes das últimas mudanças só com um `PassivePermit` concedido; sem ele (configuração própria, separada da de nível e zona), MUST ver só a árvore importada do PoB, e nenhum nome de passiva do `Client.txt` MUST sair da máquina.

Código: `src-tauri/src/builds.rs` (`Builds::active_for_provider`), `src-tauri/src/agent.rs`, `src-tauri/src/guide.rs` (`agent_next_steps`), `crates/domain/src/tools.rs` (`PassivePermit`)

#### Scenario: Sem o compartilhamento

- **WHEN** a leitura do log está ligada, "Share passive changes with the AI provider" não (mesmo com o de nível e zona ligado), e o assistente pede os próximos passos do guia
- **THEN** os passos usam a árvore importada do PoB e a saída não traz mudanças de passivas

#### Scenario: Com o compartilhamento

- **WHEN** a leitura do log e "Share passive changes with the AI provider" estão ligados
- **THEN** os passos usam a árvore ao vivo e `progress.passive_changes` traz só os nomes das últimas mudanças (nunca o nome do personagem)
