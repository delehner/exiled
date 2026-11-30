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

### Requirement: Estratégias ranqueadas com orçamento e currencies

`CraftPlanner::plans(target, rates, base_price, request)` SHALL devolver as melhores estratégias do otimizador do motor (inclusive a política ótima do MDP), da menor para a maior média de custo, cada uma com custo esperado, p50/p90, chance por tentativa, chance de terminar dentro do orçamento (`CraftRequest::budget`), risco, guia passo a passo com pontos de decisão e notas de modelagem. Com `CraftRequest::currencies` preenchido, o plano MUST usar só essas currencies; currencies sem preço no snapshot MUST NOT ser usadas. A busca SHALL respeitar um orçamento de tempo e um cancelamento, devolvendo o que deu tempo com `timed_out`. A mesma entrada SHALL dar os mesmos números.

Código: `crates/crafting/src/domain.rs`, `crates/domain/src/craft.rs` (`CraftRequest`, `CraftPlans`, `CraftPlanOption`)

#### Scenario: Só as currencies do jogador

- **WHEN** o jogador marca que tem só Orb of Alchemy e Chaos Orb
- **THEN** nenhum plano usa outra currency

#### Scenario: Cancelar

- **WHEN** o jogador clica em Cancel durante o cálculo
- **THEN** o cálculo para logo e o resultado parcial vem marcado como incompleto

### Requirement: Opção de craft para upgrades

O adaptador SHALL implementar `domain::CraftOptionSource` (`SlotCrafts`) para o otimizador de upgrades (#65): o melhor plano para um slot do build, ou nada para únicos, bases sem dados e alvos inalcançáveis.

Código: `crates/crafting/src/domain.rs` (`SlotCrafts`), `crates/domain/src/craft.rs`

#### Scenario: Slot único

- **WHEN** o otimizador de upgrades pede a opção de craft de um slot com único
- **THEN** recebe `None`

### Requirement: Plano de craft sem trade

`craft_plan(target: ItemRef)` SHALL aceitar um slot do build ou o último item checado, carregar os dados da liga de `data/` (regras de crafting só em dados, nunca no código), usar só `Pricer::rates_snapshot` e rodar fora da thread da UI, emitindo `craft-plan`. O comando MUST NOT fazer requisição ao trade.

Código: `src-tauri/src/crafting.rs` (planejado)

#### Scenario: Um clique a partir do Build view

- **WHEN** o jogador clica em "Craft" num slot raro do Build view
- **THEN** o plano aparece sem nenhuma requisição ao trade

### Requirement: Únicos nunca oferecem craft

O app MUST NOT oferecer plano de craft para itens únicos, nem no Build view nem no price check.

Código: `src/lib/CraftPanel.svelte` (planejado), `src-tauri/src/crafting.rs` (planejado)

#### Scenario: Único checado

- **WHEN** o último item checado é único
- **THEN** a opção de craft não aparece

### Requirement: Comprar vs. craftar rotulado como estimativa

O preço de compra SHALL vir do tier do último build cost para o slot ou do preço do último item checado; uma busca de trade nova SHALL acontecer só por clique em "Search buy price" (uma busca + um fetch, ADR 0005). Média, p50/p90 e chance por tentativa SHALL ser rotulados como estimativa, com a origem dos pesos e de cada preço.

Código: `src/lib/CraftPanel.svelte` (planejado), `crates/pricing/src/trade/`

#### Scenario: Sem preço de compra

- **WHEN** não há build cost nem preço do item checado
- **THEN** o painel oferece "Search buy price" e não busca sozinho

### Requirement: Ferramenta do agente

A ferramenta `craft_plan` SHALL ser atendida pelo mesmo planner, com os mesmos números do painel, e MUST NOT fazer requisição ao trade.

Código: `crates/domain/src/tools.rs`, `src-tauri/src/agent.rs` (planejado)

#### Scenario: Agente pede plano

- **WHEN** o agente chama `craft_plan` para o slot "Ring 1"
- **THEN** recebe o `CraftPlanSummary` do planner, com estimativas rotuladas
