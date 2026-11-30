## ADDED Requirements

### Requirement: Resultado salvo por build e liga

O último resultado de cada build e liga SHALL ser salvo em `build-price.json` (config do app), por hash do código (nunca o código), com cotações e momento de cada preço por slot e tier, estado de cada tier e motivo da parada. Ao abrir a view e ao reimportar a build, ele SHALL ser restaurado com a idade, sem buscas.

Código: `crates/pricing/src/build_cost/saved.rs` (`SavedBuildPrices`, `code_hash`), `src-tauri/src/builds.rs` (`Builds::load`, `import_build`, `run_price`)

#### Scenario: Reabrir o overlay

- **WHEN** o jogador precifica a build, fecha o app e o abre de novo
- **THEN** a view mostra o mesmo resultado com a idade, sem pedir para precificar e sem nenhuma requisição ao trade

### Requirement: Só o resultado da liga atual

O resultado mostrado e retomado SHALL ser o da liga atual (sem diferenciar maiúsculas): o desta sessão se for dela, senão o salvo dela. Com a liga ainda desconhecida, nenhum resultado salvo MUST ser mostrado como atual.

Código: `crates/pricing/src/build_cost/saved.rs` (`SavedBuildPrices::current`), `src-tauri/src/builds.rs` (`current_cost`, `get_build_cost`)

#### Scenario: Liga automática no início

- **WHEN** o app abre com a liga automática e o poe2scout ainda não respondeu
- **THEN** nenhum resultado salvo aparece como atual

### Requirement: Arquivo de preços limitado e tolerante

`build-price.json` SHALL guardar no máximo 16 resultados (os mais antigos saem). Arquivo inválido ou de versão mais nova MUST ser ignorado sem erro; arquivo sem versão ou sem campos novos SHALL ser lido com padrões; uma entrada inválida SHALL ser descartada sem perder as outras. O log MUST NOT trazer o conteúdo do arquivo.

Código: `crates/pricing/src/build_cost/saved.rs` (`SAVED_CAP`, `SAVED_VERSION`, `SavedBuildPrices::from_json`), `src-tauri/src/builds.rs` (`load_prices`)

#### Scenario: Arquivo de versão mais nova

- **WHEN** `build-price.json` tem `version` maior que a do app
- **THEN** o app começa sem resultado salvo e registra só o motivo no log

### Requirement: Resultado desatualizado

Quando o preço mais antigo do resultado passar de 30 minutos (a regra do cache), a view SHALL marcar o resultado como desatualizado, sem escondê-lo e sem buscar nada.

Código: `crates/pricing/src/build_cost.rs` (`BuildCost::oldest_price_at`, `BuildCost::is_stale`), `src/lib/BuildCostPanel.svelte`

#### Scenario: Resultado antigo

- **WHEN** o último resultado tem um preço de 40 minutos atrás
- **THEN** a view mostra "Priced 40 min ago" e o aviso de desatualizado

### Requirement: Precificar só o que falta

Com um resultado parcial da liga atual (tiers `pending`, `trade_disabled` com o trade ligado agora, ou com falha transitória), a view SHALL oferecer "Price missing only" como ação principal e "Re-price all" como alternativa; sem tiers faltando, só "Re-price all". As buscas continuam só no clique, uma por vez pelo limitador.

Código: `src-tauri/src/builds.rs` (`price_build`), `src/lib/BuildCostPanel.svelte`, `crates/pricing/src/build_cost.rs` (`PriceMode`, `BuildCost::has_missing`)

#### Scenario: Resultado completo

- **WHEN** nenhum tier está pendente
- **THEN** a view mostra só "Re-price all"

### Requirement: Retomada reaproveita o que está pronto

"Price missing only" SHALL partir do mesmo resultado que a view contou, reaproveitar os tiers com preço ou com falha definitiva e buscar só os que faltam; únicos SHALL ser reprecificados pelo poe2scout. Resultado de outra liga MUST NOT ser reaproveitado. "Re-price all" SHALL precificar tudo de novo (o cache de 30 minutos continua valendo).

Código: `crates/pricing/src/build_cost.rs` (`Pricer::price_build_resuming`, `same_slot`, `rebased`)

#### Scenario: Limite do trade e reinício

- **WHEN** a execução para por limite do trade na terceira busca, o jogador reinicia o app e clica "Price missing only"
- **THEN** as duas buscas concluídas não são enviadas de novo, só as que faltam, e `reused` conta os tiers mantidos

### Requirement: Falha transitória tentada de novo

Uma falha que pode passar sozinha (poe2scout ou trade indisponível, taxas que não convertem os anúncios) SHALL ser marcada como transitória e buscada de novo por "Price missing only"; falhas definitivas (sem anúncios, sem stats casados) SHALL ficar como prontas.

Código: `crates/pricing/src/build_cost.rs` (`TierOutcome::Failed`, `failed`, `is_missing`)

#### Scenario: Taxas indisponíveis

- **WHEN** um slot falhou porque o poe2scout estava fora e outro não teve anúncios
- **THEN** "Price missing only" busca o primeiro de novo e mantém o segundo
