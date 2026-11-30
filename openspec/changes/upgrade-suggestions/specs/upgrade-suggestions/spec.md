## ADDED Requirements

### Requirement: Comparação com o slot por stats e pesos

`upgrades::compare` SHALL comparar um item candidato com o `SlotTarget` do build por chave de stat (totais pseudo de resistências, vida, mana, escudo de energia e atributos, somando linhas implícitas, explícitas e de runa; nas outras linhas, o `template`), devolvendo um `StatDelta` por stat desejado (atual, candidato, alvo), `meets_target` e o `score` sobre o item do PoB. MUST NOT simular DPS.

Código: `crates/upgrades/src/compare.rs`, `crates/upgrades/src/stats.rs`

#### Scenario: Candidato melhor

- **WHEN** o candidato tem mais vida e resistências que o item atual do slot
- **THEN** os deltas são positivos, `meets_target` é verdadeiro e o `score` é maior que zero

#### Scenario: Candidato pior ou igual

- **WHEN** o candidato tem menos vida e resistências que o item do slot, ou é o mesmo item
- **THEN** o `score` é negativo, ou zero com `meets_target` verdadeiro

#### Scenario: Slot sem alvo ou classe de item sem slot

- **WHEN** o build não tem item no slot, ou o candidato é de uma classe sem slot no build (moeda, um anel contra "Helmet")
- **THEN** a comparação não é oferecida (`compare_slot` devolve `None`, `slots_for` devolve lista vazia)

#### Scenario: Anel

- **WHEN** o candidato é um anel e o build tem "Ring 1" e "Ring 2"
- **THEN** ele pode ser comparado com "Ring 1" ou "Ring 2"

### Requirement: Pesos v1

O valor de um slot SHALL ser a soma, por stat desejado, de `peso × min(tem / quer, teto)`: peso 1.0, vida 1.5; teto 1.25; resistências e atributos contam só até o valor do build.

Código: `crates/upgrades/src/stats.rs`

#### Scenario: Resistência acima do alvo

- **WHEN** um item tem o dobro da resistência e da vida que o build quer
- **THEN** a resistência conta 1.0 vez o peso e a vida 1.25 vez o peso

### Requirement: Ranking por ganho por divine com origem

`upgrades::report` SHALL listar as opções de cada slot (item checado, tiers do build cost, planos de craft) por `gain_per_divine` decrescente (sem preço por último; empates por ganho, slot e opção), sem as que passam do orçamento. O preço SHALL vir com a origem e a UI SHALL mostrar o motivo.

Código: `crates/upgrades/src/lib.rs`, `crates/upgrades/src/options.rs`, `src/lib/UpgradesPanel.svelte`

#### Scenario: Mesma entrada

- **WHEN** o ranking é calculado duas vezes com as mesmas entradas
- **THEN** a ordem e os números são os mesmos

#### Scenario: Filtro de orçamento

- **WHEN** o jogador informa 1 divine de orçamento
- **THEN** nenhuma sugestão listada custa mais que 1 divine

#### Scenario: Tiers de compra

- **WHEN** o build cost tem os três tiers de um slot raro
- **THEN** a compra no orçamento vale até 3 stats principais a 70%, a recomendada todos a 90% e a ideal todos a 110%

### Requirement: Nenhuma requisição nova

Comparação e sugestões SHALL usar só dados em memória (build, último build cost, o `last_check` compartilhado do app com a cotação da checagem, `Pricer::rates_snapshot`) e os planos do motor de crafting (locais além do poe2scout), e MUST NOT iniciar busca de trade nem ler o clipboard. Sem build cost, a UI SHALL pedir o clique em "Price this build".

Código: `src-tauri/src/upgrades.rs`, `src-tauri/src/builds.rs` (`profile_and_cost`), `src-tauri/src/lib.rs` (`last_check`)

#### Scenario: Sem build cost

- **WHEN** o jogador abre as sugestões sem ter precificado o build
- **THEN** nenhuma requisição de trade é feita, o relatório traz a nota "Price this build" e a UI oferece abrir o Build view

### Requirement: Otimização da build inteira dentro do orçamento

Com orçamento em divines, o otimizador SHALL escolher uma opção por slot (manter, comprar no tier do build cost, craftar pelo plano do motor ou o item checado) maximizando o ganho do build no orçamento, por DP de mochila de múltipla escolha. Resistências e atributos SHALL contar no build inteiro só até o total do equipamento do PoB, e o item checado SHALL ocupar no máximo um slot.

Código: `crates/upgrades/src/optimize.rs`

#### Scenario: Orçamento curto

- **WHEN** o orçamento não cobre todas as melhorias
- **THEN** a saída escolhe a combinação de maior ganho total que cabe no orçamento (verificado contra força bruta nos testes)

#### Scenario: Resistência sobrando

- **WHEN** dois anéis com resistência a fogo acima do que o build quer são escolhidos
- **THEN** a resistência a fogo conta só até o total do build

#### Scenario: Item checado cabe em dois slots

- **WHEN** o item checado é um anel e o build tem "Ring 1" e "Ring 2"
- **THEN** o plano o usa em no máximo um dos dois

#### Scenario: Sem integração de crafting

- **WHEN** não há fonte de planos de craft (`NoCraftOptions`: os dados de crafting ainda não carregaram ou falharam)
- **THEN** as opções por slot são só manter, comprar e o item checado, e o relatório diz que não há planos de craft

#### Scenario: Sem orçamento

- **WHEN** o jogador não informa orçamento
- **THEN** o plano escolhe a melhor opção de cada slot (`unbounded`)

### Requirement: Opções de craft do planner do crafting

As opções de craft SHALL vir do planner do Craft view (`PlannerOptions`, busca de 1,5 s por slot), só para os slots que o relatório pede (o filtrado, senão todos), em cache por alvo enquanto as cotações e o planner forem os mesmos. Um relatório roda por vez e para entre slots quando cancelado.

Código: `crates/upgrades/src/craft.rs`, `src-tauri/src/crafting.rs` (`SlotPlanner`), `src-tauri/src/upgrades.rs` (`report`, `craft_plans`)

#### Scenario: Pedido mais novo substitui o anterior

- **WHEN** o jogador muda o orçamento enquanto o plano anterior ainda planeja crafts
- **THEN** o anterior para no próximo slot e o novo reaproveita os planos já calculados

#### Scenario: Craft entra no plano

- **WHEN** os dados de crafting estão carregados e um slot não único tem stats que o motor conhece
- **THEN** o plano considera craftar esse slot pelo melhor plano do motor, com o custo esperado ou o p90 conforme a visão

### Requirement: Otimizador determinístico

A DP SHALL declarar `exact_dp` só quando o resultado, com custos arredondados para baixo sobre a relaxação, cabe no orçamento com os custos exatos e tem valor real igual ao relaxado. Senão, SHALL rodar busca tabu determinística a partir da DP com custos arredondados para cima e declarar `dp_tabu`.

Código: `crates/upgrades/src/optimize.rs`

#### Scenario: Restrição que não soma

- **WHEN** as resistências dos tiers escolhidos passam do total do build
- **THEN** o solver é `dp_tabu` e o resultado empata com a força bruta nos testes

### Requirement: Risco e lista "invista primeiro aqui"

A saída SHALL ter um `InvestmentPlan` esperado (crafts pela média) e um conservador (crafts pelo p90), com passos ordenados por ganho marginal por divine, cada um com custo, custo acumulado, ganho e guia, e a chance de o plano caber no orçamento, por amostragem com semente fixa. Buscas de trade MUST acontecer só por clique, uma por vez, pelo rate limiter (ADR 0006).

Código: `crates/upgrades/src/optimize.rs`, `crates/domain/src/upgrade.rs`, `src/lib/UpgradesPanel.svelte`

#### Scenario: Visão conservadora

- **WHEN** o jogador escolhe a visão conservadora
- **THEN** os custos de craft usam o p90 e um craft barato na média mas caro no p90 pode dar lugar a uma compra

#### Scenario: Chance de caber

- **WHEN** o plano tem um craft cujo p90 passa do orçamento restante
- **THEN** a chance de caber fica entre zero e um e é a mesma em duas execuções

### Requirement: Ferramenta do agente

A ferramenta `suggest_upgrades` SHALL ser atendida pela mesma função do painel (`src-tauri/src/upgrades.rs::report`), devolvendo o mesmo `UpgradeReport` para o mesmo orçamento e slot (as sugestões cortadas em `limit`), e MUST NOT iniciar busca de trade.

Código: `crates/domain/src/tools.rs`, `src-tauri/src/upgrades.rs`, `src-tauri/src/agent.rs`

#### Scenario: Agente pede upgrades

- **WHEN** o agente chama `suggest_upgrades` com `budget_divines` 10
- **THEN** recebe o mesmo relatório que o painel mostraria para 10 divines
