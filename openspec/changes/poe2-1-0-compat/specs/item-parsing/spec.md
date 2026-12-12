## ADDED Requirements

### Requirement: Classes de escudo do 1.0

`Tower Shields`, `Crest Shields` e `Targes` (o 1.0 dividiu "Shields" em três) SHALL ser escudos no app: trade em `armour.shield`, só no off-hand e slots da build. `Shields` SHALL continuar valendo na leitura.

Código: `crates/pricing/src/trade/query.rs`, `crates/domain/src/slot.rs` (`SHIELD_CLASSES`), `crates/domain/src/capture.rs`, `crates/filter/src/generate.rs`, `crates/filter/src/classes.rs`

#### Scenario: Targe raro

- **WHEN** o jogador checa um item com `Item Class: Targes`
- **THEN** a classe é lida como `Targes` e a busca de trade usa a categoria `armour.shield`

#### Scenario: Escudo na mão principal

- **WHEN** o jogador tenta pôr um item `Tower Shields` no slot Weapon 1
- **THEN** o slot o recusa, como recusa `Shields`

### Requirement: Filtro só com classes do 1.0

O filtro gerado MUST escrever em `Class ==` só nomes da tabela `ItemClasses` do cliente 1.0 (`POE2_ITEM_CLASSES`), porque o jogo pode recusar o filtro inteiro por uma classe desconhecida. O 1.0 não tem `Shields`: o filtro MUST NOT escrevê-la e SHALL escrever `Tower Shields`, `Crest Shields` e `Targes` no lugar dela.

Código: `crates/filter/src/classes.rs`, `crates/filter/src/generate.rs` (`writable_class`, `classes_of`, `EQUIPMENT_CLASSES`)

#### Scenario: Escudo capturado antes do 1.0

- **WHEN** a build tem um item com `Item Class: Shields` e o filtro destaca as classes da build
- **THEN** o bloco nomeia `Tower Shields`, `Crest Shields` e `Targes`, e nunca `Shields`

#### Scenario: Esconder inúteis

- **WHEN** o "esconder inúteis" gera o bloco de classes
- **THEN** toda classe escrita está na lista do 1.0, e uma classe fora dela nunca é escrita
