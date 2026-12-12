## ADDED Requirements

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
