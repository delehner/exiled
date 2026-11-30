## ADDED Requirements

### Requirement: Resultado salvo por build e liga

O último resultado de cada build e liga SHALL ser salvo em `build-price.json` (config do app), por hash do código (nunca o código), com cotações por slot e tier, momento de cada preço, fim da execução, estado de cada tier e motivo da parada. No início e ao reimportar a mesma build, SHALL ser restaurado e mostrado com a idade, sem buscas.

Código: `crates/pricing/src/build_cost/saved.rs` (`SavedBuildPrices`, `code_hash`), `src-tauri/src/builds.rs` (`Builds::load`, `import_build`, `run_price`)

#### Scenario: Reabrir o overlay

- **WHEN** o jogador precifica a build, fecha o app e o abre de novo
- **THEN** a view mostra o mesmo resultado com a idade, sem pedir para precificar e sem nenhuma requisição ao trade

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

Com um resultado parcial (tiers `pending`, ou `trade_disabled` com o trade ligado agora), a view SHALL oferecer "Price missing only" como ação principal e "Re-price all" como alternativa; sem tiers faltando, só "Re-price all". As buscas continuam só no clique, uma por vez pelo limitador.

Código: `src-tauri/src/builds.rs` (`price_build`), `src/lib/BuildCostPanel.svelte`, `crates/pricing/src/build_cost.rs` (`PriceMode`, `BuildCost::has_missing`)

#### Scenario: Resultado completo

- **WHEN** nenhum tier está pendente
- **THEN** a view mostra só "Re-price all"

### Requirement: Retomada reaproveita o que está pronto

"Price missing only" SHALL reaproveitar os tiers com preço ou com falha definitiva do último resultado da mesma build e liga e buscar só os que faltam; únicos SHALL ser reprecificados pelo poe2scout. Um resultado de outra liga MUST NOT ser reaproveitado. "Re-price all" SHALL precificar tudo de novo (o cache de 30 minutos continua valendo).

Código: `crates/pricing/src/build_cost.rs` (`Pricer::price_build_resuming`, `same_slot`, `rebased`)

#### Scenario: Limite do trade e reinício

- **WHEN** a execução para por limite do trade na terceira busca, o jogador reinicia o app e clica "Price missing only"
- **THEN** as duas buscas concluídas não são enviadas de novo, só as que faltam, e `reused` conta os tiers mantidos
