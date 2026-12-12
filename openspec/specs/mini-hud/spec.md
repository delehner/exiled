# mini-hud Specification

## Purpose

Mini HUD sobre o jogo: o selo do F2 aparece no cursor do aperto e os ícones da bolsa duram só o resultado daquele F2, sem tirar o foco do jogo.

## Requirements

### Requirement: Ícone da bolsa só dura o resultado do F2

O ícone de um item da bolsa SHALL durar só o resultado do próprio F2 e MUST sumir no próximo F2, quando o resultado some (o selo apaga, a overlay é escondida) ou quando o inventário fecha. Os ícones dos slots equipados SHALL ficar, por personagem, alternados pelo F10.

Código: `crates/domain/src/inventory.rs` (`forget_bag`, `remember_press`), `src-tauri/src/inventory.rs` (`forget_bag`)

#### Scenario: Próximo F2

- **WHEN** um anel da bolsa tem ícone e o jogador aperta F2 sobre outro item
- **THEN** o ícone do anel some; o do elmo equipado fica

#### Scenario: Inventário fechado

- **WHEN** o jogador fecha o inventário com um ícone na bolsa e outro num slot equipado
- **THEN** ao abrir de novo só o do slot equipado aparece

### Requirement: Selo do F2 no cursor

O selo do F2 SHALL ficar no cursor lido no aperto (a mesma leitura do aperto; sem o jogo em frente, lido ao mostrar), um pouco abaixo e à direita para não cobrir a ponta, invertido perto das bordas e sempre dentro da janela do jogo no monitor do cursor. Posições SHALL ser em pixels físicos; só a folga e o tamanho escalam com o DPI do monitor.

Código: `crates/domain/src/placement.rs`, `src-tauri/src/hud.rs` (`pill_anchor`)

#### Scenario: Item da bolsa a 150%

- **WHEN** num monitor a 150% o jogador aperta F2 sobre um item da bolsa
- **THEN** o selo aparece 24 px físicos abaixo e à direita do cursor, não fora da grade

#### Scenario: Perto da borda da janela do jogo

- **WHEN** o jogo está em janela e o cursor perto da borda direita dela
- **THEN** o selo vai para a esquerda do cursor, dentro da janela do jogo
