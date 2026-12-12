# item-parsing Specification

## Purpose

Crate `item_parser`: converte o texto de um item de Path of Exile 2, como o jogo o põe na área de transferência com Ctrl+C (simples) ou Ctrl+Alt+C (avançado), num `Item` tipado. Rust puro, sem Tauri e sem I/O; usado pela checagem de preço e pela importação de builds.

## Requirements

### Requirement: Rust puro e só cliente em inglês

O crate `item_parser` SHALL ser Rust puro, sem Tauri, rede ou arquivos, expondo `parse(text) -> Result<Item, ParseError>`. SHALL suportar só o texto do cliente em inglês (incerto: não há detecção explícita de outro idioma; texto em outro idioma tende a sair com campos vazios ou `MissingRarity`).

Código: `crates/item_parser/src/lib.rs`, `crates/item_parser/Cargo.toml`

#### Scenario: Biblioteca isolada

- **WHEN** `cargo test -p item_parser` roda sem rede
- **THEN** todos os testes passam usando só as fixtures locais

### Requirement: Recusa de texto que não é item

`parse` SHALL devolver `ParseError::Empty` para texto vazio ou só com espaços, `ParseError::MissingRarity` quando o cabeçalho não tem a linha `Rarity:` e `ParseError::MissingBaseType` quando o cabeçalho não tem nome nem base. Finais de linha CRLF SHALL ser aceitos como LF.

Código: `crates/item_parser/src/lib.rs` (`ParseError`, `parse`, `parse_header`)

#### Scenario: Frase do chat

- **WHEN** o texto é "gg wp"
- **THEN** `parse` devolve `MissingRarity`

#### Scenario: Texto em branco

- **WHEN** o texto é "  \r\n "
- **THEN** `parse` devolve `Empty`

### Requirement: Cabeçalho do item

O cabeçalho (primeira seção antes de `--------`) SHALL dar `item_class` (`Item Class:`), `rarity` (Normal, Magic, Rare, Unique, Currency, Gem, Quest; o resto vira `Other`), `name` e `base_type` (com duas linhas de nome, a primeira é o nome e a segunda a base; com uma, só a base) e `waystone_tier` de uma base como "Waystone (Tier 14)".

Código: `crates/item_parser/src/lib.rs` (`parse_header`), `crates/item_parser/src/model.rs` (`Item`, `Rarity`)

#### Scenario: Anel raro

- **WHEN** o cabeçalho é "Item Class: Rings / Rarity: Rare / Grim Coil / Sapphire Ring"
- **THEN** `rarity` é `Rare`, `name` é "Grim Coil" e `base_type` é "Sapphire Ring"

### Requirement: Propriedades, requisitos e marcadores

O parser SHALL ler `Item Level`, `Quality` (também `Quality (X Modifiers)`), `Sockets`, `Stack Size`, nível de gema, `Note:`, propriedades `Chave: valor` antes do item level (com `augmented`), requisitos nos formatos `Requires:` e `Requirements:`, e os marcadores `Corrupted`, `Unidentified`, `Mirrored` e `Fractured Item`.

Código: `crates/item_parser/src/lib.rs` (`parse_properties`, `parse_requirements`, `is_property_section`)

#### Scenario: Requisitos no formato antigo

- **WHEN** o texto tem a seção "Requirements: / Level: 65 / Str: 121"
- **THEN** `requirements.level` é 65 e `requirements.str` é 121

#### Scenario: Item corrompido

- **WHEN** o texto tem uma seção só com "Corrupted"
- **THEN** `corrupted` é `true`

### Requirement: Mods do texto avançado

Seções com cabeçalho `{ Prefix Modifier "Nome" (Tier: 1) - Tags }` SHALL virar `Modifier` com tipo, nome, tier, tags e flags (fractured, desecrated, crafted), e `advanced = true`. Cada valor SHALL guardar a faixa de roll com mín ≤ máx. Cabeçalho não reconhecido MUST descartar a seção.

Código: `crates/item_parser/src/mods.rs` (`parse_advanced`), `crates/item_parser/src/model.rs`

#### Scenario: Faixa invertida

- **WHEN** uma linha avançada é "79(80-70)% reduced ..."
- **THEN** o `Roll` tem valor 79, `min` 70 e `max` 80

### Requirement: Mods do texto simples

No texto simples, linhas com "(implicit)", "(rune)", "(enchant)" SHALL ganhar esse tipo, e "(crafted)", "(fractured)", "(desecrated)" as flags. A primeira seção comum após o item level de um item mágico, raro ou único identificado SHALL virar mods `Explicit`; seções comuns seguintes (flavour, uso) MUST NOT virar mods.

Código: `crates/item_parser/src/mods.rs` (`MARKERS`, `parse_simple`, `annotated_section_kind`), `crates/item_parser/src/lib.rs`

#### Scenario: Raro simples

- **WHEN** um anel raro copiado com Ctrl+C tem "+24% to Cold Resistance (implicit)" e, na seção seguinte, "+68 to maximum Life"
- **THEN** o primeiro mod é `Implicit` e o segundo é `Explicit`

### Requirement: Template de cada linha

Cada `ModLine` SHALL guardar o texto como no jogo (sem anotações e faixas), o `template` com cada número trocado por `#` (chave para os stats de trade) e os valores numéricos.

Código: `crates/item_parser/src/model.rs` (`ModLine`), `crates/item_parser/src/mods.rs`

#### Scenario: Resistência

- **WHEN** a linha é "+31% to Fire Resistance"
- **THEN** o template é "+#% to Fire Resistance" e o valor é 31

### Requirement: Habilidades concedidas

Linhas `Grants Skill: Level 18 Eternal Rage` SHALL virar `GrantedSkill` (nome e nível, quando houver), também numa seção própria após o item level, e MUST NOT ser lidas como bloco de explícitos no texto simples.

Código: `crates/item_parser/src/lib.rs` (`GRANTS_SKILL`, `parse_granted_skill`), fixtures `rare_amulet_granted_skill*.txt`

#### Scenario: Amuleto com skill no texto simples

- **WHEN** um amuleto raro simples tem a seção "Grants Skill: Level 18 Eternal Rage" depois do item level (fixture `rare_amulet_granted_skill_simple.txt`)
- **THEN** `granted_skills` tem "Eternal Rage" nível 18 e os explícitos continuam em `modifiers`

### Requirement: Fixtures para toda mudança

Toda mudança no parser SHALL adicionar ou atualizar uma fixture em `crates/item_parser/tests/fixtures/*.txt` com teste em `tests/fixtures.rs`, preferindo capturas reais do jogo a textos escritos à mão.

Código: `crates/item_parser/tests/fixtures.rs`, `crates/item_parser/tests/fixtures/`, `CLAUDE.md`

#### Scenario: Correção de parsing

- **WHEN** um PR muda o tratamento de um tipo de linha
- **THEN** o PR inclui uma fixture que cobre o caso e o teste correspondente

### Requirement: Base de item mágico pelos nomes dos afixos

No texto avançado de um item mágico, o parser SHALL tirar o nome do prefixo do começo e o do sufixo do fim da linha de nome (só palavras inteiras, nomes vazios ignorados), dar o resto como `base_type` e a linha inteira como `name`. No texto simples, MUST NOT adivinhar: a linha fica como `base_type` até uma lista de bases separá-la (`resolve_magic_base`: o trecho mais longo de palavras inteiras que está na lista).

Código: `crates/item_parser/src/lib.rs` (`split_magic_name`, `resolve_magic_base`)

#### Scenario: Luva mágica avançada

- **WHEN** o texto avançado de "Glinting Gauze Wraps of Skill" tem o prefixo "Glinting" e o sufixo "of Skill"
- **THEN** `base_type` é "Gauze Wraps" e `name` é "Glinting Gauze Wraps of Skill"

#### Scenario: Texto simples sem lista

- **WHEN** o mesmo item vem em texto simples, sem nomes de afixos, e não há lista de bases
- **THEN** `base_type` é "Glinting Gauze Wraps of Skill" e `name` é vazio

#### Scenario: Texto simples com lista

- **WHEN** a lista de bases tem "Gauze Wraps" e "Runeforged Gauze Wraps" e a linha é "Glinting Runeforged Gauze Wraps"
- **THEN** `base_type` é "Runeforged Gauze Wraps"
