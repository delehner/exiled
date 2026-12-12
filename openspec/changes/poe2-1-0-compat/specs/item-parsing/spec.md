## ADDED Requirements

### Requirement: Classes de escudo do 1.0

`Tower Shields`, `Crest Shields` e `Targes` (o 1.0 dividiu "Shields" em três) SHALL ser escudos no app: trade em `armour.shield`, só no off-hand e slots da build. O filtro MUST NOT escrever `Tower Shields` nem `Crest Shields` sem confirmação; `Targes` (`ItemClasses` do 1.0) MAY. `Shields` SHALL continuar valendo.

Código: `crates/pricing/src/trade/query.rs`, `crates/domain/src/slot.rs` (`SHIELD_CLASSES`), `crates/domain/src/capture.rs`, `crates/filter/src/generate.rs`

#### Scenario: Targe raro

- **WHEN** o jogador checa um item com `Item Class: Targes`
- **THEN** a classe é lida como `Targes` e a busca de trade usa a categoria `armour.shield`

#### Scenario: Escudo na mão principal

- **WHEN** o jogador tenta pôr um item `Tower Shields` no slot Weapon 1
- **THEN** o slot o recusa, como recusa `Shields`

#### Scenario: Filtro com targe

- **WHEN** o "esconder inúteis" do filtro gera o bloco de classes
- **THEN** ele pode nomear `Targes`, e nunca `Tower Shields` nem `Crest Shields`
