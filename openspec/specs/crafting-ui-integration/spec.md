# crafting-ui-integration Specification

## Purpose

Como a aba Craft mostra um plano de craft: o diagrama da política ótima (a rota mais comum até o alvo, com os ramos de cada passo), os números e o detalhe de cada passo, a distribuição do custo total (p50, p90), o item atual contra o alvo, os planos muito mais caros escondidos atrás de um botão, o aviso de preço não incluído e a data dos dados antigos, sem detalhe técnico.

## Requirements

### Requirement: Diagrama do plano de craft

Ao abrir um plano com sequência de passos, a tela de craft SHALL mostrar um diagrama vertical: a base, cada passo e o item alvo, com o caminho principal em destaque. Os ramos seguidos só depois de um erro MUST ser tracejados. A política ótima segue o requisito "Fluxo da política ótima" (change `crafting-policy-flow`).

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

### Requirement: Fluxo da política ótima

A política ótima SHALL ter diagrama, feito de tentativas simuladas dela: a linha principal é o caminho que mais leva ao alvo, com chance, usos e custo por passo, e os outros resultados comuns viram ramos rotulados. Ramos em menos de 5% dos casos MUST entrar em "outros casos"; poucos acertos MUST marcar os números como aproximados.

Código: `crates/crafting/src/mdp.rs` (`simulate_policy`, `PolicyTrie`), `crates/crafting/src/flow.rs` (`policy`), `src/lib/CraftFlow.svelte`

#### Scenario: Melhor plano é a política

- **WHEN** o jogador abre o plano "Melhor política" da Gemini Crossbow com base fraturada
- **THEN** a aba Diagrama mostra a sequência de passos da política, com os ramos "se nada mudar" e "se ganhar um mod do alvo" e as chances de cada um, em vez de dizer que não há diagrama

#### Scenario: Ramo raro

- **WHEN** um resultado de um passo acontece em menos de 5% dos casos que chegam a ele
- **THEN** ele não ganha item próprio e entra em "outros casos" com a soma das chances

#### Scenario: Custos dos passos

- **WHEN** o custo por tentativa de todos os passos é somado à base e dividido pela chance de uma tentativa acertar
- **THEN** o resultado é igual, dentro de uma tolerância, ao custo médio da política

### Requirement: Figuras da política

O plano da política MUST trazer p10, p50, p90, os 19 percentis do custo total, a chance por tentativa e o número esperado de tentativas, da mesma simulação do fluxo, sem exigir que cada craft termine dentro de um limite de ações; "Comprar vs craftar" e o gráfico MUST mostrá-los. Sem acertos suficientes, os percentis MUST faltar em vez de serem inventados.

Código: `crates/crafting/src/mdp.rs`, `crates/crafting/src/strategies/optimize.rs`, `src/lib/CraftCostChart.svelte`

#### Scenario: Política com acerto raro

- **WHEN** a política acerta em uma tentativa a cada 25 mil
- **THEN** p50 e p90 aparecem, calculados sobre o número de tentativas de cada craft, e a chance por tentativa é mostrada

### Requirement: Planos muito mais caros ficam escondidos

Planos que custam mais de 20 vezes o do melhor plano SHALL sair da lista principal e ficar atrás de um botão "Mostrar N planos muito mais caros", com uma nota curta dizendo o porquê. O botão MUST ser operável pelo teclado e indicar se está aberto.

Código: `src/lib/CraftPanel.svelte`

#### Scenario: Gemini Crossbow

- **WHEN** o melhor plano custa 299 divines e há planos simulados de 408 mil divines
- **THEN** a lista principal só mostra os planos até 20 vezes o melhor, e os de 408 mil aparecem depois de "Mostrar 2 planos muito mais caros"

### Requirement: Preço não incluído

Os itens sem preço que ficam fora do custo MUST ser descritos como "Preço não incluído (sem preço encontrado): X", e não como "contados como grátis". Quando a lista é igual para todos os planos, a tela MUST mostrá-la uma vez, no alto; do contrário, em cada plano só o que é dele.

Código: `src/lib/CraftPanel.svelte`

#### Scenario: Base fraturada sem preço

- **WHEN** todos os planos têm a mesma base sem preço
- **THEN** a frase aparece uma vez no alto e não se repete embaixo de cada plano

### Requirement: Dados antigos, sem detalhe técnico

Quando a tela usa dados de craft em cache porque os atuais não foram obtidos, ela MUST dizer "Usando dados de criação de <data>; ainda não há dados mais novos online." (ou, sem a data, a mesma ideia sem ela), na língua do overlay. O motivo técnico (por exemplo, "index: HTTP 404") MUST ficar só no log.

Código: `crates/crafting/src/remote.rs` (`DataOrigin::Stale`), `src/lib/CraftPanel.svelte`

#### Scenario: Índice ainda não publicado

- **WHEN** o índice dos dados responde 404 e há um pacote em cache
- **THEN** a tela mostra a data do pacote em cache e que não há dados mais novos online, sem "HTTP 404"

### Requirement: Risco desconhecido não aparece

Quando o risco de um plano é desconhecido, a tela MUST omitir o rótulo de risco. Os níveis conhecidos (baixo, médio, alto) MUST aparecer na língua do overlay.

Código: `src/lib/CraftPanel.svelte`

#### Scenario: Política

- **WHEN** o plano é a política ótima, sem desvio-padrão
- **THEN** a linha de números não traz "risco desconhecido"

### Requirement: Limites do fluxo da política

O fluxo da política SHALL ter no máximo 40 passos e ser marcado como aproximado quando o limite cortar passos ou a árvore de tentativas encher. Tentativas sem ação possível MUST entrar em "outros casos", e a chance dentro do orçamento MUST faltar com menos de 10 acertos.

Código: `crates/crafting/src/flow.rs` (`MAX_POLICY_STEPS`), `crates/crafting/src/mdp.rs`

#### Scenario: Política com muitos ramos

- **WHEN** a árvore de tentativas tem mais de 40 passos que valeria desenhar
- **THEN** o fluxo mostra 40 passos no máximo, marcado como aproximado

#### Scenario: Poucos acertos

- **WHEN** a simulação teve menos de 10 acertos e o jogador pôs um orçamento
- **THEN** a chance dentro do orçamento não aparece, em vez de aparecer como 0%
