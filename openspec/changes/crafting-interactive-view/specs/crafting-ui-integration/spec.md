## ADDED Requirements

### Requirement: Diagrama do plano de craft

Ao abrir um plano com sequência de passos, a tela de craft SHALL mostrar um diagrama vertical: a base, cada passo (currency, essência, presságio, ossos, decisão, repetição, prévia) e o item alvo. O caminho principal MUST ser destacado e os ramos seguidos só depois de um erro MUST ser tracejados. A política ótima (sem sequência) SHALL dizer que não há diagrama e manter os passos escritos.

Código: `src/lib/CraftPlanView.svelte`, `src/lib/CraftFlow.svelte`, `crates/crafting/src/flow.rs`

#### Scenario: Plano com essência

- **WHEN** o jogador abre o plano que usa uma essência perfeita numa base fraturada
- **THEN** o diagrama mostra a base fraturada, o passo da essência com a chance e o custo, e o alvo no fim

#### Scenario: Ramo depois de um erro

- **WHEN** o plano tem um ramo "senão" que reinicia com uma base nova
- **THEN** o ramo aparece tracejado, com a parcela das tentativas que terminam ali

### Requirement: Números de cada passo

Cada passo com método SHALL mostrar nome, chance de acertar um mod do alvo, usos e custo por tentativa, na unidade escolhida. Os números MUST vir da simulação do plano já calculado e MUST NOT exigir requisição ao trade.

Código: `crates/domain/src/craft.rs` (`FlowStep`), `crates/crafting/src/evaluate.rs` (`Trace`)

#### Scenario: Unidade escolhida

- **WHEN** a unidade da tela é Divine Orb
- **THEN** o custo de cada passo aparece em divines

### Requirement: Detalhe de cada passo

Cada nó do diagrama MUST ser focável pelo teclado e abrir, com Enter, Espaço ou clique, um cartão com o porquê do passo em palavras simples (no idioma do overlay), as chances e o custo do passo, os mods que ele pode adicionar com a chance de cada um (marcando os do alvo) quando o passo é o primeiro sorteio aleatório, e o que um erro significa naquele passo. As setas para cima e para baixo SHALL mover o foco entre os nós.

Código: `src/lib/CraftFlow.svelte`

#### Scenario: Passo de omen com repetição

- **WHEN** o jogador abre um passo "usar até" com limite de usos
- **THEN** o cartão diz até quando o passo se repete, o limite e o que acontece quando o limite é atingido

#### Scenario: Teclado

- **WHEN** o jogador navega só pelo teclado
- **THEN** cada nó mostra o foco visível e abre o cartão sem o mouse

### Requirement: Distribuição do custo total

A tela SHALL mostrar o histograma do custo total simulado do plano (percentis de 5% a 95%) com a cauda barata (p10), a mediana, o valor esperado e a cauda cara (p90) marcados, na unidade do `UnitSelect` da tela. Sem percentis, MUST mostrar só os marcadores conhecidos.

Código: `src/lib/CraftCostChart.svelte`, `src/lib/craftFlow.ts` (`spread`)

#### Scenario: Trocar a unidade

- **WHEN** o jogador troca a unidade da tela de craft
- **THEN** os valores do gráfico passam para a nova unidade, sem novo cálculo do plano

### Requirement: Item atual contra o alvo

A tela SHALL listar cada mod do alvo marcando se já está na base (fraturado) ou se o plano o adiciona, e dizer por qual passo (essência, profanação) ou se é sorteio aleatório; clicar no passo MUST abrir o cartão dele.

Código: `src/lib/CraftCompare.svelte`

#### Scenario: Mod fraturado

- **WHEN** o alvo tem um mod de origem fraturada
- **THEN** ele aparece como "na base", sem passo
