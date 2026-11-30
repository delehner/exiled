## ADDED Requirements

### Requirement: Comparação com o slot por stats e pesos

`upgrades::compare` SHALL comparar um item candidato com o `SlotTarget` do build por `StatTarget.template` (pseudo totais de resistências, vida, mana e atributos somando implícitos e runas), devolvendo deltas, `meets_target` e `score` ponderado por `StatTarget.weight`. A comparação MUST NOT simular DPS.

Código: `crates/upgrades/` (planejado), `crates/domain/src/upgrade.rs`

#### Scenario: Candidato melhor

- **WHEN** o candidato tem mais vida e resistências que o item atual do slot
- **THEN** os deltas são positivos e o `score` é maior que o do item atual

#### Scenario: Classe de item sem slot

- **WHEN** o candidato é de uma classe sem slot no build
- **THEN** a comparação não é oferecida

#### Scenario: Anel

- **WHEN** o candidato é um anel
- **THEN** ele pode ser comparado com "Ring 1" ou "Ring 2"

### Requirement: Ranking por ganho por divine com origem

`upgrades::suggest` SHALL devolver `UpgradeSuggestion`s ordenadas por `gain_per_divine`, estáveis e explicáveis (o motivo aparece na UI), com o preço de cada uma sempre acompanhado da origem (poe2scout, trade ou estimativa de craft). Os pesos v1 SHALL ser 1.0, com resistências contando até o cap e vida com peso maior.

Código: `crates/upgrades/` (planejado), `src/lib/UpgradesPanel.svelte` (planejado)

#### Scenario: Mesmo empate de entrada

- **WHEN** o ranking é calculado duas vezes com as mesmas entradas
- **THEN** a ordem é a mesma

### Requirement: Nenhuma requisição nova

Comparação e sugestões SHALL usar só dados em memória (build, último build cost, último item checado, `Pricer::rates_snapshot`) e MUST NOT iniciar busca de trade nem leitura de clipboard. Sem build cost, a UI SHALL pedir o clique em "Price this build".

Código: `src-tauri/src/upgrades.rs` (planejado: `compare_with_slot`, `suggest_upgrades`)

#### Scenario: Sem build cost

- **WHEN** o jogador abre as sugestões sem ter precificado o build
- **THEN** nenhuma requisição é feita e a UI oferece "Price this build"

### Requirement: Otimização da build inteira dentro do orçamento

Com orçamento em divines, o otimizador SHALL escolher uma opção por slot (manter, comprar pelo p50 da busca de trade feita por clique, ou craftar pelo plano do motor) maximizando o ganho total dentro do orçamento, por DP de mochila de múltipla escolha, com ganhos que não somam (cap de resistências, requisitos de atributo, vida+ES) como restrições.

Código: `crates/upgrades/` (planejado)

#### Scenario: Orçamento curto

- **WHEN** o orçamento não cobre todas as melhorias
- **THEN** a saída escolhe a combinação de maior ganho total que cabe no orçamento

#### Scenario: Sem integração de crafting

- **WHEN** #67 ainda não está na `main`
- **THEN** as opções por slot são só manter e comprar

### Requirement: Otimizador determinístico com risco

Se a DP exata não der conta das restrições, o otimizador SHALL aplicar busca local (tabu search) determinística por cima. A saída SHALL ser uma lista "invista primeiro aqui" com custo, ganho por divine e o guia de cada passo, a chance de o plano caber no orçamento e as visões conservadora (p90) e esperada (média). Buscas de trade MUST acontecer só por clique, uma por vez, pelo rate limiter (ADR 0006).

Código: `crates/upgrades/` (planejado), `src/lib/UpgradesPanel.svelte` (planejado)

#### Scenario: Visão conservadora

- **WHEN** o jogador escolhe a visão conservadora
- **THEN** os custos de craft usam o p90 e a lista é recalculada

### Requirement: Ferramenta do agente

A ferramenta `suggest_upgrades` SHALL ser atendida por `upgrades::suggest` com o mesmo resultado da UI e MUST NOT iniciar busca de trade.

Código: `crates/domain/src/tools.rs`, `src-tauri/src/agent.rs` (planejado)

#### Scenario: Agente pede upgrades

- **WHEN** o agente chama `suggest_upgrades` com `budget_divines` 10
- **THEN** recebe a mesma lista que o painel mostraria para 10 divines
