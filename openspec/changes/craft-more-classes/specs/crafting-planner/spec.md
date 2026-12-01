## ADDED Requirements

### Requirement: Frascos e amuletos são craftáveis, só como mágicos

Os dados SHALL ter frascos de vida, de mana e amuletos (do jogo), só mágicos (1 prefixo e 1 sufixo). O planner SHALL planejá-los. A base de um item mágico SHALL ser achada pelo nome dentro da linha de nome do item.

Código: `xtask/src/main.rs`, `xtask/rules/forbidden-rites/rules.json`, `from_parsed.rs` (`base_named`)

#### Scenario: Frasco mágico de vida

- **WHEN** o alvo é "Bubbling Ultimate Life Flask of the Bottomless" (ilvl 80) com "#% of Recovery applied Instantly ≥ 30" e "#% increased Charges gained ≥ 47"
- **THEN** o planner devolve um plano com Transmutation e Augmentation (e Annulment, se compensar) e nenhum passo com Regal, Exalted, Chaos ou Alchemy

### Requirement: Nunca propor método que a classe não usa

O planner MUST NOT propor um método que a classe não pode usar: os que levam ao raro numa classe só mágica (Regal, Alchemy, essências, Chaos, Exalted, fratura, profanação).

Código: `crates/crafting/src/engine.rs` (`usable_on`, `check`)

#### Scenario: Limite do mágico

- **WHEN** o alvo de um frasco pede dois prefixos
- **THEN** o planner recusa com o motivo de afixos demais, com o limite de 1 prefixo

### Requirement: Classe sem craft com moeda tem mensagem própria

Quando o item é de uma classe que nenhuma moeda craftea (Relics), o planner SHALL responder "Relics can't be crafted with currency" (traduzido nos 7 idiomas) em vez de "no crafting data".

Código: `crates/domain/src/craft.rs` (`uncraftable_class`, `CraftError::NotCraftable`), `src-tauri/src/crafting.rs`

#### Scenario: Relic

- **WHEN** o Craft recebe um item da classe "Relics"
- **THEN** a tela mostra "Relics can't be crafted with currency"
