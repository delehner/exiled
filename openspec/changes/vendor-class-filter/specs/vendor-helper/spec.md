## MODIFIED Requirements

### Requirement: Preset de upgrades

O preset `upgrades` SHALL usar as linhas de prefixo, sufixo e explícitas dos itens do build e as bases dos itens não únicos como alternativas e, em grupo separado que todo item MUST casar, as classes de item do build (`class: (crossbows|rings|...)`, casada com a linha `Item Class:` ou, sem ela, deduzida do nome da base). O filtro MUST ficar na string quando o limite obriga a tirar alternativas; se nem ele cabe, nenhuma alternativa entra. Com a classe de algum slot desconhecida, o filtro SHALL ser omitido, com uma nota. Linhas implícitas, de runa, de encantamento e de único MUST NOT entrar.

Código: `crates/upgrades/src/vendor.rs` (`upgrade_terms`, `class_filter`, `assemble`)

#### Scenario: Upgrades do build

- **WHEN** o build tem botas raras com velocidade de movimento, resistência ao fogo e vida, dois anéis raros e um elmo único
- **THEN** a string começa com `"movement speed|`, inclui resistências, vida, destreza e as bases das botas e dos anéis, e termina com `"class: (helmets|boots|rings)"`

#### Scenario: Build de besta

- **WHEN** o build usa uma besta, botas e anéis
- **THEN** o filtro é `class: (boots|rings|crossbows)` e nenhuma varinha, lança ou arco casa

#### Scenario: Limite apertado

- **WHEN** o limite é menor que a string completa
- **THEN** alternativas de menor prioridade ficam de fora e o filtro de classe continua na string

#### Scenario: Só o filtro sobrando

- **WHEN** o jogador desliga todas as alternativas
- **THEN** a string é vazia e uma nota pede para ligar um termo

#### Scenario: Build do PoB sem linha Item Class

- **WHEN** o item do PoB na arma é "Gemini Crossbow" e não tem `Item Class:`
- **THEN** o filtro inclui `crossbows`

#### Scenario: Base de arma desconhecida

- **WHEN** a base de um slot de arma não tem nenhuma palavra de classe conhecida
- **THEN** a string não tem filtro de classe e uma nota diz de quais slots a classe é desconhecida

#### Scenario: Limite menor que o filtro

- **WHEN** o limite é menor que o filtro de classe sozinho
- **THEN** a string é vazia: alternativas sem o filtro nunca entram
