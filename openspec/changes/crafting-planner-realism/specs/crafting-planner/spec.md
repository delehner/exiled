## ADDED Requirements

### Requirement: Item level do item

Um alvo de craft tirado de um item (item checado ou item do PoB num slot) SHALL usar o item level do próprio item.

Código: `crates/domain/src/craft.rs` (`CraftTarget::from_slot`, `from_item`), `crates/domain/src/build.rs` (`SlotTarget::from_item`)

#### Scenario: Besta de item level 86

- **WHEN** o jogador pede o craft da Onslaught Core (Gemini Crossbow, item level 86) importada do PoB
- **THEN** o plano usa item level 86

### Requirement: Tier em vez de valor exato

Cada linha sem tier no texto SHALL ser mapeada pelo planner para o tier em que os valores rolados caem (todos os números da linha), pedindo "esse tier ou melhor", mais `tier_tolerance` tiers abaixo quando pedido. O planner MUST NOT pedir o valor exato rolado. O alvo planejado SHALL voltar com os tiers.

Código: `crates/crafting/src/domain.rs` (`EnginePlanner::map_target`, `tier_of_roll`), `crates/domain/src/build.rs` (`StatTarget::values`)

#### Scenario: Valor acima de todos os tiers

- **WHEN** a linha tem um valor acima de toda faixa da base (santificado, legado) ou duas faixas ("Adds 9 to 313")
- **THEN** o valor acima de tudo vira tier 1, e a linha de dois valores usa os dois para achar o tier, nunca um mínimo exato nem "inalcançável"

#### Scenario: Valor rolado

- **WHEN** o alvo tem "135% increased Elemental Damage with Attacks" sem tier
- **THEN** o requisito é "tier 1 ou melhor", nunca "pelo menos 135"

### Requirement: Afrouxar o alvo

A UI SHALL mostrar os tiers do alvo planejado como seletores editáveis e SHALL deixar o jogador desmarcar mods e aceitar tiers piores ("Accept one tier lower").

Código: `src/lib/CraftPanel.svelte` (`adoptTiers`, `loosenAll`)

#### Scenario: Dois caminhos para afrouxar

- **WHEN** um pedido traz `tier_tolerance` maior que 0
- **THEN** ele só vale para linhas sem tier, mapeadas pelo valor rolado; a UI manda `tier_tolerance` 0 e afrouxa pelo `max_tier` de cada linha (o tier que o plano devolveu), e uma linha com `max_tier` nunca recebe a tolerância

#### Scenario: Um tier abaixo

- **WHEN** o jogador clica em "Accept one tier lower" e planeja de novo
- **THEN** cada mod marcado aceita um tier abaixo do anterior

### Requirement: Mod fraturado

Um mod fraturado no item SHALL gerar planos que começam de uma base com esse mod fraturado, além do caminho pela Fracturing Orb. Sem preço informado pelo jogador, a base fraturada SHALL ser contada como base comum e listada em `unpriced`.

Código: `crates/crafting/src/strategies/mod.rs` (`fractured_base`, `finish_fractured`), `crates/crafting/src/domain.rs`

#### Scenario: Base fraturada

- **WHEN** o item tem "135% increased Elemental Damage with Attacks" fraturado
- **THEN** há planos que partem de uma base com esse mod fraturado

### Requirement: Mod dessacrado

Um mod dessacrado no item SHALL gerar planos com uma etapa de dessacração (ossos, omens de necromancy, Omen of Light para refazer), não só rolagens comuns. A dessacração SHALL revelar mods regulares e abissais, e o mod que ela adiciona SHALL contar como dessacrado.

Código: `crates/crafting/src/strategies/mod.rs` (`desecrate_for`), `crates/crafting/src/engine.rs` (`with_regular`, `has_desecrated`)

#### Scenario: Dano de raio dessacrado

- **WHEN** o item tem "Adds 9 to 313 Lightning Damage" dessacrado
- **THEN** há planos que dessacram para esse mod

### Requirement: Linhas fora do alvo

As runas, os encantamentos e os implícitos MUST NOT entrar no alvo, com uma nota. Uma linha marcada crafted SHALL entrar no alvo com a origem: o mod que rola, senão a essência que a dá; só sem nenhum dos dois ela fica de fora. Cada caso SHALL ter nota. Num item corrompido, o alvo SHALL avisar que o resultado não será corrompido.

Código: `CraftTarget::from_slot`, `EnginePlanner::map_target`, `Lib::essence_guard`

#### Scenario: Item corrompido com mod crafted

- **WHEN** o item é corrompido e tem o mod crafted de Onslaught, que só a Perfect Essence of Haste dá
- **THEN** o Onslaught entra no alvo com nota da essência, os planos usam a essência (ela troca um mod fora do alvo, com o omen do lado cheio), e o alvo avisa que o resultado não será corrompido

#### Scenario: Linha crafted sem essência

- **WHEN** nenhum mod nem essência dos dados dá a linha marcada crafted
- **THEN** ela fica fora do alvo com a nota "Crafted mod left out"

### Requirement: Busca por todas as estratégias

O planner SHALL avaliar todos os templates que os dados permitem e a política ótima do MDP, ordenando pelo custo esperado; a política SHALL ter parte garantida do orçamento de tempo. Um omen sem preço ou fora das currencies do jogador SHALL fazer o template usar a currency simples.

Código: `crates/crafting/src/strategies/optimize.rs` (`Engine::optimize`), `crates/crafting/src/strategies/mod.rs`

#### Scenario: O template simples não vence

- **WHEN** existe uma rota melhor (base fraturada, dessacração, política)
- **THEN** "Transmute, augment, regal, exalt" não é o primeiro plano

### Requirement: Limites e cancelamento da busca

A política do MDP SHALL parar no cancelamento; `timed_out` SHALL valer só quando a busca inteira estoura o orçamento. As políticas SHALL partir de 0, não do custo de um template (bem acima do delas, ele as atrasa). O `craft_plan` do agente SHALL ter 8 s e os limites rígidos da tela de craft.

Código: `SolveOptions::cancel`, `Engine::optimize`, `craft_plan_for_agent`

#### Scenario: Agente

- **WHEN** o agente pede um plano para um slot
- **THEN** a resposta vem em até 8 s de cálculo com `timed_out` dizendo se a busca parou antes de avaliar tudo (o plano é o melhor até ali), ou um erro dizendo que não terminou

### Requirement: Omens, ossos e orbs especiais nos dados

Os dados da liga SHALL trazer os omens de crafting (`omens.json`, opcional no loader e no bundle), os ossos, a Fracturing Orb e o Hinekora's Lock, cada entrada citando o texto do jogo.

Código: `crates/crafting/src/loader.rs`, `crates/crafting/src/remote.rs`, `xtask/rules/forbidden-rites/`

#### Scenario: Omen de lado

- **WHEN** a liga Forbidden Rites é carregada
- **THEN** o Exalted Orb tem as variantes com Omen of Sinistral e Dextral Exaltation

### Requirement: Comparação com a compra

A UI SHALL comparar o custo esperado do plano com o preço de compra conhecido (preço do build, item checado ou uma busca no trade feita só por clique) e dizer "Buying is cheaper" quando for o caso.

Código: `src/lib/CraftPanel.svelte` (`verdict`), `src-tauri/src/crafting.rs` (`craft_buy_price`)

#### Scenario: Comprar sai mais barato

- **WHEN** o preço de compra é menor que o custo esperado do plano
- **THEN** a UI diz "Buying is cheaper"

### Requirement: Plano irrealista

Um custo acima de 10.000 div MUST ser mostrado como "> 10,000 div", com a mensagem de que o craft não é realista (comprar ou afrouxar o alvo).

Código: `src/lib/CraftPanel.svelte` (`money`, `unrealistic`)

#### Scenario: Plano absurdo

- **WHEN** o melhor plano custa mais de 10.000 div
- **THEN** a UI mostra "> 10,000 div" e "Not realistic to craft: buy instead, or loosen the targets"

### Requirement: Preço da base fraturada no trade

Com um mod fraturado no alvo e o trade ligado, a UI SHALL oferecer a busca do preço de uma base com esse mod (tipo de base, mod no grupo `fractured`, item level mínimo, não corrompida), só no clique, uma busca e um fetch pelo rate limiter (ADR 0005). O preço SHALL virar o preço da base fraturada do plano.

Código: `Pricer::price_fractured_base` (`crates/pricing`), `craft_fractured_base_price` (`src-tauri/src/crafting.rs`), `CraftPanel.svelte`

#### Scenario: Buscar a base fraturada

- **WHEN** o jogador clica em "Search price" ao lado do preço da base fraturada
- **THEN** o app faz uma busca no trade por uma Gemini Crossbow com o mod de dano elemental fraturado, item level 86 ou mais, não corrompida, e planeja de novo com o preço encontrado

### Requirement: Política a partir da base fraturada

Com um mod fraturado no alvo, o planner SHALL resolver também (e antes) a política ótima do MDP a partir de uma base com esse mod fraturado, recomeçando com outra base dessas pelo preço informado, além da política a partir de uma base nova.

Código: `crates/crafting/src/strategies/optimize.rs` (`PolicyStart`, `solve_policy`), `crates/crafting/src/strategies/mod.rs` (`fractured_start`)

#### Scenario: Duas políticas

- **WHEN** o alvo tem um mod fraturado e há tempo para as duas políticas
- **THEN** os planos trazem "Best policy" e "Best policy from the fractured base"

### Requirement: Essências das tabelas do jogo

O xtask SHALL poder gerar o `essences.json` a partir das tabelas de essências da versão fixada (`dat_patch`), exportadas para o cache e nunca versionadas: um método por essência com o mod garantido por classe de item. Só as famílias comuns (Lesser a Perfect) SHALL entrar; os mods garantidos SHALL entrar no `mods.json`. Tabelas sem essência MUST falhar o build.

Código: `xtask/src/essences.rs`, `xtask/src/main.rs`, `xtask/dat/`

#### Scenario: Exportação das essências

- **WHEN** o desenvolvedor roda `cargo xtask crafting-data --id forbidden-rites --essences fetch`
- **THEN** `data/forbidden-rites/essences.json` traz as essências da 0.5.5.10 e as estratégias de essência entram no ranking

### Requirement: Ferramenta de exportação fixada

A exportação SHALL rodar o `pathofexile-dat` da árvore do `xtask/dat/package-lock.json`, sem scripts de instalação. As tabelas exportadas MUST bater com o SHA-256 fixado por `dat_patch` no `league.json` (`dat_tables`), senão o build falha.

Código: `essences::run_dat_tool`, `essences::verify_tables`

#### Scenario: Deriva da ferramenta

- **WHEN** outra versão do schema ou do jogo muda uma tabela exportada
- **THEN** o build falha com os dois hashes, em vez de publicar essências lidas com as colunas erradas
