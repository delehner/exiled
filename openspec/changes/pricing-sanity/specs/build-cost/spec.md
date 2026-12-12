## MODIFIED Requirements

### Requirement: Preço por tier

O preço de cada tier SHALL vir da própria busca do tier (um fetch dos até 10 anúncios mais baratos), na moeda base do poe2scout: sem os anúncios de manipulação (abaixo de 35% da mediana, na ponta barata, no máximo metade), o 3º mais barato do resto. Únicos SHALL usar um preço do poe2scout nos três tiers, nunca o trade.

Código: `crates/pricing/src/build_cost.rs` (`robust_price`, `priced`, `unique_outcome`)

#### Scenario: Único

- **WHEN** a build tem um capacete único
- **THEN** os três tiers do slot mostram o mesmo preço do poe2scout e nenhuma busca de trade é feita para ele

#### Scenario: Anúncios de manipulação

- **WHEN** a busca das luvas traz três anúncios a 1 ex e sete entre 40 e 80 ex
- **THEN** os três de 1 ex saem e o preço do tier é o 3º mais barato dos outros sete, sem nenhuma busca a mais

### Requirement: Totais por tier

Cada tier SHALL somar os próprios preços confiáveis na moeda base do poe2scout, contando em `missing` os slots sem preço ou duvidosos; sem poe2scout, sem total. A view SHALL mostrar cada total com "≥" e "+N sem preço" do próprio tier e MUST NOT reduzir os tiers aos slots em comum nem baixar um tier ao preço de outro.

Código: `crates/pricing/src/build_cost.rs` (`TierTotal`, `BuildCost::settle`), `src/lib/BuildCostPanel.svelte`

#### Scenario: Slot sem preço

- **WHEN** um slot de 11 fica sem preço no tier ideal
- **THEN** o total ideal soma os 10 outros com "≥" e "+1 sem preço", e budget e recommended mostram os próprios totais

#### Scenario: Tiers da test20

- **WHEN** budget, recommended e ideal têm preços próprios diferentes e o ideal das botas não tem preço confiável
- **THEN** os três totais são diferentes, cada um com o próprio "+N sem preço", e nunca três "≥ 32.3 div" iguais

#### Scenario: Só únicos com preço

- **WHEN** só os únicos têm preço
- **THEN** os três totais são iguais e a view diz "Tiers iguais"

## ADDED Requirements

### Requirement: Preço duvidoso fora do total

Um preço de trade SHALL ser duvidoso, mostrado com "?" e o motivo e o valor na dica, e MUST NOT entrar no total quando tem menos de 3 anúncios válidos, passa de 10× o anúncio válido mais barato, ou é mais barato que um tier menos exigente do mesmo slot com preço robusto da mesma janela de 30 min. Vale no fim de cada execução e em cada resultado salvo lido.

Código: `crates/pricing/src/build_cost.rs` (`Doubt`, `MIN_LISTINGS`, `SCATTER`, `BuildCost::settle`), `src/lib/BuildCostPanel.svelte`

#### Scenario: Retomada sobre preço antigo

- **WHEN** o budget salvo antes desta change é uma mediana e "Price missing only" precifica o recommended abaixo dela
- **THEN** o recommended conta no total, sem "?"

#### Scenario: Um anúncio só

- **WHEN** o recommended das botas sai a 900 div com um anúncio
- **THEN** o slot mostra "? 900 div" com o motivo na dica e o total recommended não soma esse valor

### Requirement: Limite de sanidade por nível e raridade

Um preço de trade acima do limite do nível e da raridade do item (raro até nível 20: 2 div, até 40: 10, até 60: 50; mágico até 40: 1, até 60: 10; normal até 40: 0,5, até 60: 5; sem limite acima disso ou sem nível) SHALL ser duvidoso, salvo com 8 anúncios válidos ou mais.

Código: `crates/pricing/src/build_cost.rs` (`sanity_cap`, `sanity_level`, `STRONG_LISTINGS`)

#### Scenario: Amuleto de nível 15

- **WHEN** o recommended de um amuleto raro de nível 15 sai a 249 div com 3 anúncios
- **THEN** o preço fica duvidoso e fora do total

#### Scenario: Sinal forte

- **WHEN** o mesmo amuleto sai a 249 div com 8 anúncios válidos
- **THEN** o preço conta no total

### Requirement: Preços mantidos contados por preço

Um resultado de "Price missing only" SHALL dizer quantos preços (slot × tier) manteve da execução anterior, nunca "tiers".

Código: `crates/pricing/src/build_cost.rs` (`BuildCost::reused`), `src/lib/BuildCostPanel.svelte`

#### Scenario: Retomada

- **WHEN** "Price missing only" mantém 7 preços da execução anterior
- **THEN** a view mostra "7 preços mantidos da última execução"
