## ADDED Requirements

### Requirement: Adaptador do motor para o domain

O crate `crafting` SHALL implementar `domain::CraftPlanner` em `src/domain.rs`, convertendo `CraftTarget` no alvo do motor e a avaliação em `CraftPlanSummary` na unidade base de `domain::Rates`. `expected_cost` MUST excluir o que está em `unpriced` (inclusive a base sem preço), e `weights` SHALL informar a `WeightsOrigin`. Alvos com `max_tier` SHALL usar o tier como requisito.

Código: `crates/crafting/src/domain.rs` (`EnginePlanner`), `crates/domain/src/craft.rs`

#### Scenario: Currency sem preço

- **WHEN** uma currency do plano não tem preço no snapshot
- **THEN** ela aparece em `unpriced` e fica fora de `expected_cost`

#### Scenario: Plano impossível

- **WHEN** o alvo pede um mod que a base não pode rolar
- **THEN** o planner devolve um `CraftError` e a UI mostra o motivo

#### Scenario: Stat que os dados não conhecem

- **WHEN** uma linha do alvo não corresponde a nenhum mod dos dados
- **THEN** ela fica fora do plano e aparece em `unmatched`, e a UI diz que não foi considerada

### Requirement: Estratégias ranqueadas

`CraftPlanner::plans` SHALL devolver as melhores estratégias do otimizador (inclusive a política ótima do MDP), da menor para a maior média de custo, cada uma com média, p50/p90, chance por tentativa, chance dentro do orçamento, risco, guia com pontos de decisão e notas. A mesma entrada SHALL dar os mesmos números.

Código: `crates/crafting/src/domain.rs`, `crates/domain/src/craft.rs` (`CraftRequest`, `CraftPlans`, `CraftPlanOption`)

#### Scenario: Orçamento

- **WHEN** o jogador informa um orçamento
- **THEN** cada estratégia mostra a chance de terminar dentro dele

### Requirement: Currencies do jogador, tempo e cancelamento

Com `CraftRequest::currencies` preenchido, o plano MUST usar só essas currencies; currencies sem preço no snapshot MUST NOT ser usadas. A busca SHALL respeitar um orçamento de tempo e um cancelamento, devolvendo o que deu tempo com `timed_out`.

Código: `crates/crafting/src/domain.rs`, `src-tauri/src/crafting.rs` (`cancel_craft_plan`)

#### Scenario: Só as currencies do jogador

- **WHEN** o jogador marca que tem só Orb of Alchemy e Chaos Orb
- **THEN** nenhum plano usa outra currency

#### Scenario: Cancelar

- **WHEN** o jogador clica em Cancel durante o cálculo
- **THEN** o cálculo para logo e o resultado parcial vem marcado como incompleto

### Requirement: Planner compartilhado com upgrades

O planner SHALL poder ser compartilhado (`Arc<EnginePlanner>` implementa `domain::CraftPlanner`), para o otimizador de upgrades (`upgrades::PlannerOptions`) usar o mesmo planner da tela de craft: o melhor plano para cada slot não único, nada para únicos, bases sem dados e alvos inalcançáveis.

Código: `crates/domain/src/craft.rs` (`impl CraftPlanner for Arc<T>`), `crates/crafting/src/domain.rs`

#### Scenario: Slot único

- **WHEN** o otimizador de upgrades planeja os slots de um build com um anel único
- **THEN** o anel único não recebe plano

### Requirement: Upgrades recebem o planner ao carregar

Ao carregar os dados de crafting, e a cada troca de pesos, o app SHALL entregar o planner compartilhado aos upgrades (`Upgrades::set_craft_source` com `PlannerOptions`).

Código: `src-tauri/src/crafting.rs` (`reweigh`, `SlotPlanner`), `src-tauri/src/upgrades.rs`

#### Scenario: Primeiro plano da build

- **WHEN** o jogador abre os upgrades antes de abrir o Craft view
- **THEN** os dados de crafting carregam e o plano da build já considera craftar

### Requirement: Plano de craft sem trade

`craft_plan` SHALL aceitar um slot do build ou o último item checado, carregar os dados da liga publicados (download verificado do nosso site, com fallback para o cache e para os dados sintéticos embutidos), usar só `Pricer::rates_snapshot` e rodar fora da thread da UI, emitindo `craft-plan`. O comando MUST NOT fazer requisição ao trade.

Código: `src-tauri/src/crafting.rs` (`craft_plan`, `craft_start`, `cancel_craft_plan`)

#### Scenario: Um clique a partir do Build view

- **WHEN** o jogador clica em "Craft" num slot raro do Build view
- **THEN** o plano aparece sem nenhuma requisição ao trade

#### Scenario: Sem os dados da liga

- **WHEN** o download dos dados da liga falha e não há cache
- **THEN** o plano usa os dados sintéticos embutidos e a UI avisa que não são números reais

### Requirement: Únicos nunca oferecem craft

O app MUST NOT oferecer plano de craft para itens únicos, nem no Build view nem no price check.

Código: `src/lib/CraftPanel.svelte`, `src/App.svelte`, `src/lib/BuildPanel.svelte`, `src-tauri/src/crafting.rs`, `crates/domain/src/craft.rs` (`CraftTarget::from_item`, `from_slot`)

#### Scenario: Único checado

- **WHEN** o último item checado é único
- **THEN** a opção de craft não aparece

### Requirement: Comprar vs. craftar rotulado como estimativa

O preço de compra SHALL vir do tier do último build cost para o slot ou do preço do último item checado (a cotação guardada no `last_check` compartilhado); uma busca de trade nova SHALL acontecer só por clique em "Search buy price" (uma busca + um fetch, ADR 0005). Média, p50/p90 e chance por tentativa SHALL ser rotulados como estimativa, com a origem dos pesos e de cada preço.

Código: `src/lib/CraftPanel.svelte`, `src-tauri/src/crafting.rs` (`craft_buy_price`), `crates/pricing/src/trade/`

#### Scenario: Sem preço de compra

- **WHEN** não há build cost nem preço do item checado
- **THEN** o painel oferece "Search buy price" e não busca sozinho

### Requirement: Ferramenta do agente

A ferramenta `craft_plan` SHALL ser atendida pelo mesmo planner, com os mesmos números do painel, e MUST NOT fazer requisição ao trade.

Código: `crates/domain/src/tools.rs`, `crates/crafting/src/domain.rs` (`craft_plan_tool`), `src-tauri/src/crafting.rs` (`craft_plan_for_agent`)

#### Scenario: Agente pede plano

- **WHEN** o agente chama `craft_plan` para o slot "Ring 1"
- **THEN** recebe o `CraftPlanSummary` do planner, com estimativas rotuladas
