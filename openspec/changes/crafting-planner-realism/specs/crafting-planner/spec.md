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

#### Scenario: Valor rolado

- **WHEN** o alvo tem "135% increased Elemental Damage with Attacks" sem tier
- **THEN** o requisito é "tier 1 ou melhor", nunca "pelo menos 135"

### Requirement: Afrouxar o alvo

A UI SHALL mostrar os tiers do alvo planejado como seletores editáveis e SHALL deixar o jogador desmarcar mods e aceitar tiers piores ("Accept one tier lower").

Código: `src/lib/CraftPanel.svelte` (`adoptTiers`, `loosenAll`)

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

O mod crafted, as runas, os encantamentos e os implícitos MUST NOT entrar no alvo, cada caso com uma nota. Num item corrompido, o alvo SHALL avisar que o resultado não será corrompido.

Código: `crates/domain/src/craft.rs` (`CraftTarget::from_slot`)

#### Scenario: Item corrompido com mod crafted

- **WHEN** o item é corrompido e tem o mod crafted de Onslaught
- **THEN** o Onslaught fica fora do alvo com nota, e o alvo avisa que o resultado não será corrompido

### Requirement: Busca por todas as estratégias

O planner SHALL avaliar todos os templates que os dados permitem e a política ótima do MDP, ordenando pelo custo esperado; a política SHALL ter parte garantida do orçamento de tempo. Um omen sem preço ou fora das currencies do jogador SHALL fazer o template usar a currency simples.

Código: `crates/crafting/src/strategies/optimize.rs` (`Engine::optimize`), `crates/crafting/src/strategies/mod.rs`

#### Scenario: O template simples não vence

- **WHEN** existe uma rota melhor (base fraturada, dessacração, política)
- **THEN** "Transmute, augment, regal, exalt" não é o primeiro plano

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
