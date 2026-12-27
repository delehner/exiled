## ADDED Requirements

### Requirement: Equipamento salvo volta após reiniciar

O equipamento salvo do personagem ativo SHALL voltar como itens lembrados nos slots, com o preço salvo e sem busca nova, na primeira vez em que os ícones são desenhados para ele numa execução do jogo.

Código: `crates/domain/src/inventory.rs` (`restore_equipped`), `src-tauri/src/inventory.rs` (`restore_saved_gear`)

#### Scenario: Reiniciar o PC

- **WHEN** o jogador fecha o exiled e o jogo, reinicia o PC e abre o inventário de novo
- **THEN** os ícones do equipamento salvo aparecem, com a etiqueta de preço, e o clique abre os detalhes do item

#### Scenario: Clear (nunca volta na mesma execução)

- **WHEN** o jogador clica em Clear e reabre o inventário na mesma execução
- **THEN** os ícones não voltam até a próxima execução do jogo

#### Scenario: Prioridade e mochila

- **WHEN** o jogador aperta F2 num slot depois de o equipamento salvo voltar
- **THEN** o item do F2 vale mais que o salvo, e a mochila nunca volta
