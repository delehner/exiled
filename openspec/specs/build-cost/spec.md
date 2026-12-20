# build-cost Specification

## Purpose

Preço da build importada: cada slot equipado em três tiers (budget, recommended, ideal), únicos pelo poe2scout e itens normais, mágicos e raros por buscas no trade, só no clique em "Price this build", uma busca por vez sob o limitador, cancelável, sem retentativas e com cache de 30 minutos (ADR 0006).

## Requirements

### Requirement: Só no clique em Price this build

As buscas de trade de uma build SHALL começar só no clique em "Price this build" (ou "Price again"). Importar, abrir a view, mudar configurações ou um timer MUST NOT disparar buscas. Antes do clique, a view SHALL avisar que cada item raro ou mágico leva até 3 buscas e que a build pode levar minutos.

Código: `src-tauri/src/builds.rs` (`price_build`), `src/lib/BuildCostPanel.svelte`, `crates/pricing/src/build_cost.rs` (`Pricer::price_build`)

#### Scenario: Importar não busca

- **WHEN** o jogador importa uma build com trade ligado e não clica em nada
- **THEN** nenhuma requisição é enviada ao trade

### Requirement: Três tiers por slot

Para cada item normal, mágico ou raro, a busca SHALL partir dos stats casados, só com mínimos: budget com no máximo 3 stats (pseudo primeiro, sem implícitos, runas e encantamentos avulsos) a 70% do valor do item; recommended com todos a 90%; ideal com todos a 110%. Tiers com a mesma busca SHALL ser enviados uma vez só.

Código: `crates/pricing/src/build_cost.rs` (`Tier`, `BUDGET_MAX_STATS`, `BUDGET_MIN`, `RECOMMENDED_MIN`, `IDEAL_MIN`, `tier_filters`, `plan_slot`)

#### Scenario: Tiers iguais

- **WHEN** budget e recommended de um slot geram o mesmo corpo de busca
- **THEN** só uma busca é enviada e o resultado vale para os dois tiers

### Requirement: Arredondamento e armas

Valores inteiros SHALL ser arredondados para baixo em budget e recommended e para cima em ideal; stats sem valor ou negativos SHALL ir sem limites. Armas SHALL ser buscadas pela base exata em todos os tiers, com a categoria deduzida do nome da base; arma mágica sem classe MUST ser marcada como não precificável.

Código: `crates/pricing/src/build_cost.rs` (`Tier`, `plan_slot`, `item_class`)

#### Scenario: Arma rara

- **WHEN** a build tem um arco raro em "Weapon 1"
- **THEN** as três buscas do slot filtram pela base exata do arco

### Requirement: Preço por tier

O preço de cada tier SHALL ser a mediana dos 10 anúncios mais baratos de um fetch, convertida para a moeda base do poe2scout (mostrada em divines acima de um divine). Únicos SHALL usar um único preço do poe2scout nos três tiers, nunca o trade. Joias encaixadas na árvore não são precificadas.

Código: `crates/pricing/src/build_cost.rs` (`LISTINGS`, `unique_outcome`, `priced`), `src-tauri/src/builds.rs` (`run_price`)

#### Scenario: Único

- **WHEN** a build tem um capacete único
- **THEN** os três tiers do slot mostram o mesmo preço do poe2scout e nenhuma busca de trade é feita para ele

### Requirement: Uma busca por vez sob o limitador

As buscas SHALL ser enviadas em sequência pelo mesmo limitador da checagem de preço; antes de cada uma, o app SHALL esperar o limitador liberar, emitindo `build-price` com `waiting` e os segundos. Uma espera acima de 5 minutos MUST encerrar a execução em vez de esperar.

Código: `crates/pricing/src/build_cost.rs` (`MAX_WAIT`, `WAIT_STEP`, `BuildProgress`), `src-tauri/src/builds.rs` (`PROGRESS_EVENT`)

#### Scenario: Espera curta

- **WHEN** o limitador pede 8 s antes da próxima busca
- **THEN** a view mostra "Waiting for the trade rate limit: 8 s" com o progresso e a busca sai quando liberar

### Requirement: Sem retentativas e parada em recusa

Qualquer recusa (limite, cooldown, login, HTTP recusado, trade indisponível, liga desconhecida, sem liga) MUST encerrar a execução sem retentar: os slots não alcançados SHALL ficar `pending` e `stopped` SHALL trazer o motivo. Um tier sem anúncios SHALL ser marcado como falho e a execução continua.

Código: `crates/pricing/src/build_cost.rs` (`stops_the_run`, `TierOutcome`, `BuildCost::stopped`)

#### Scenario: 429 no meio

- **WHEN** a quarta busca recebe HTTP 429
- **THEN** a execução para, os slots seguintes ficam `pending` ("Not priced: the run stopped first") e nenhuma busca é repetida

### Requirement: Cancelamento e execução única

O botão Cancel SHALL parar antes da próxima busca (a busca em andamento termina), com `stopped = "cancelled"`. Só uma execução SHALL rodar por vez; um segundo clique MUST ser recusado com "The build is already being priced". O estado (progresso, cancelando) SHALL sobreviver à troca de view.

Código: `src-tauri/src/builds.rs` (`cancel_build_price`, `get_build_price_state`, `DONE_EVENT`, `running`), `crates/pricing/src/build_cost.rs`

#### Scenario: Cancelar

- **WHEN** o jogador clica Cancel durante a terceira busca
- **THEN** a terceira busca termina, nenhuma outra é enviada e a view diz "Cancelled. Price again to finish"

### Requirement: Cache de 30 minutos

O resultado de cada busca SHALL ser guardado por 30 minutos por (liga, quantidade de anúncios + corpo da busca), de modo que precificar de novo ou retomar uma execução cancelada busque só o que falta. `searches` SHALL contar só as buscas enviadas. O último resultado SHALL ficar visível até a build mudar.

Código: `crates/pricing/src/build_cost.rs` (`CACHE_TTL`, `Cache`), `src-tauri/src/builds.rs` (`cost`, `get_build_cost`)

#### Scenario: Retomar

- **WHEN** o jogador cancela após 4 buscas e clica "Price again" 10 minutos depois
- **THEN** as 4 buscas vêm do cache e só as restantes são enviadas

### Requirement: Trade desligado precifica só únicos

Com `trade_enabled` desligado pelo jogador (o padrão é ligado desde o 1.0.2, ADR 0016), o clique SHALL precificar só os únicos pelo poe2scout, os demais slots SHALL ficar `trade_disabled` e nada MUST ser enviado ao trade.

Código: `crates/pricing/src/build_cost.rs` (`BuildCostOptions`, `TierOutcome::TradeDisabled`), `src/lib/BuildCostPanel.svelte`

#### Scenario: Build com trade desligado

- **WHEN** o jogador clica "Price this build" com trade desligado
- **THEN** os únicos recebem preço, os raros mostram "off" (dica "The trade site is off in the settings") e nenhuma requisição vai ao trade

### Requirement: Totais por tier

O resultado SHALL somar cada tier na moeda base do poe2scout, contando em `missing` os slots sem preço convertível; sem poe2scout, SHALL não haver total. A captura não lê a área de transferência nem envia nada ao jogo.

Código: `crates/pricing/src/build_cost.rs` (`TierTotal`, `BuildCost`), `src/lib/BuildCostPanel.svelte`

#### Scenario: Slot sem preço

- **WHEN** um slot de 11 fica sem preço no tier ideal
- **THEN** o total ideal soma os 10 outros e mostra "+1?" (slots sem preço)

### Requirement: Nota quando os tiers coincidem

Quando os totais dos três tiers forem iguais e houver slots sem preço, o painel SHALL explicar que só os itens com preço entram e que os tiers se separam quando os demais forem precificados.

Código: `src/lib/BuildCostPanel.svelte`

#### Scenario: Só únicos precificados

- **WHEN** só os únicos têm preço e os três totais são 73.8 com 7 slots sem preço
- **THEN** o painel mostra a nota de que os tiers ainda são iguais
