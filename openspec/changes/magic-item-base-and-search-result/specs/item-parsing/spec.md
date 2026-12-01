## ADDED Requirements

### Requirement: Base de item mágico pelos nomes dos afixos

Um item mágico tem uma só linha de nome, "<prefixo> <Base> <sufixo>". No texto avançado, que nomeia os afixos, o parser SHALL tirar o nome do prefixo do começo e o do sufixo do fim da linha (só palavras inteiras, nomes vazios ignorados), dar o resto como `base_type` e a linha inteira como `name`. No texto simples, MUST NOT adivinhar: a linha inteira fica como `base_type` e `name` fica vazio.

Código: `crates/item_parser/src/lib.rs` (`split_magic_name`)

#### Scenario: Luva mágica avançada

- **WHEN** o texto avançado de "Glinting Gauze Wraps of Skill" tem o prefixo "Glinting" e o sufixo "of Skill"
- **THEN** `base_type` é "Gauze Wraps" e `name` é "Glinting Gauze Wraps of Skill"

#### Scenario: Texto simples

- **WHEN** o mesmo item vem em texto simples, sem nomes de afixos
- **THEN** `base_type` é "Glinting Gauze Wraps of Skill" e `name` é vazio
