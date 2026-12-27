## MODIFIED Requirements

### Requirement: Um único Ctrl+C só com o jogo em primeiro plano

Com **Copy the item for me** ligado (padrão) e no Windows, o app SHALL enviar exatamente um Ctrl+C num único `SendInput`, só com o título exato "Path of Exile 2" em primeiro plano e a classe `POEWindowClass` ou um `PathOfExile*.exe`. Nenhuma outra tecla, repetição, clique ou movimento do cursor MUST ser enviado. Só o texto desse Ctrl+C SHALL valer.

Código: `src-tauri/src/capture.rs` (`copy_from_game`, `is_game_window`, `win::send_ctrl_c`), `domain::capture::press_text`

#### Scenario: Pasta com o título do jogo

- **WHEN** a janela em primeiro plano é uma pasta do Explorer chamada "Path of Exile 2" e o jogador aperta F2
- **THEN** nenhum Ctrl+C é enviado, a área de transferência é lida uma vez e o aperto mostra o aviso de jogo fora de foco, sem usar o texto que estava lá

#### Scenario: Opção desligada

- **WHEN** **Copy the item for me** está desligado e o jogador aperta F2 com o jogo em primeiro plano
- **THEN** nenhuma tecla é enviada ao jogo e a área de transferência é lida uma vez

#### Scenario: Texto antigo na área de transferência

- **WHEN** com a cópia automática ligada, o Ctrl+C do aperto não muda a área de transferência ou não é enviado
- **THEN** o texto que já estava lá MUST NOT ser precificado, salvo como equipamento nem desenhado no inventário

#### Scenario: Cópia que não mudou nada

- **WHEN** um anel foi copiado antes e o jogador aperta F2 sobre o slot vazio das luvas, e o Ctrl+C não muda a área de transferência
- **THEN** o aperto mostra "Nenhum item encontrado"; o anel não é precificado, não é salvo nas luvas e nenhum ícone é desenhado ali
