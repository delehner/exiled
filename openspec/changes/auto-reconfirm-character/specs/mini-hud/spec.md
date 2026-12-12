## ADDED Requirements

### Requirement: Pergunta de personagem no jogo

A pergunta "Qual personagem?" SHALL ser uma janela compacta do mini HUD (13–14 px) no alto do jogo: personagens da liga (emblema, nome, classe, nível; mais recente primeiro, até 6), "Outro / novo personagem" e ✕. MUST NOT ser focável; só com o jogo rodando e o overlay fechado; MUST NOT tomar o lugar do selo do F2, dos ícones ou da calibração; o aviso do guia espera. MUST listar só perfis do jogador.

Código: `src-tauri/src/hud.rs` (`pick`), `src/lib/hud/PickPrompt.svelte`

#### Scenario: Pergunta sem roubar o foco

- **WHEN** a pergunta aparece e o jogador clica em Fenrir
- **THEN** Fenrir é escolhido, a janela some e o jogo continua em primeiro plano

#### Scenario: F2 com a pergunta aberta

- **WHEN** a pergunta está na tela e o jogador aperta F2
- **THEN** o selo do F2 aparece e, quando ele some, a pergunta volta

#### Scenario: Dispensar

- **WHEN** o jogador clica em ✕ na pergunta
- **THEN** ela some e só volta depois do próximo login
