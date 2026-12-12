## ADDED Requirements

### Requirement: Guia volta depois de reiniciar o app

Depois de o app reiniciar com o jogo aberto, o guia do lugar em que o histórico deixou o jogador SHALL aparecer uma vez sozinho, com as marcas do personagem confirmado, só se a entrada no lugar o mostraria. Sem personagem confirmado MUST esperar um; entrada ao vivo noutro lugar, login ou histórico lido com o jogo fechado MUST cancelar a volta.

Código: `crates/guide/src/active/mod.rs` (`ActiveGuide::resume`), `src-tauri/src/active_guide.rs` (`pump`, `on_character_picked`)

#### Scenario: Reinstalou no meio da zona

- **WHEN** o jogador marcou to-dos de The Grelwood, reinstala o exiled com o jogo aberto e continua em The Grelwood
- **THEN** a janela do guia de The Grelwood volta sozinha com os mesmos to-dos marcados, sem F7

#### Scenario: Zona marcada como feita

- **WHEN** o jogador marcou The Grelwood com ✓ e o app reinicia com ele lá
- **THEN** a janela não volta sozinha, como não apareceria ao entrar

#### Scenario: Sem personagem confirmado

- **WHEN** o app reinicia sem personagem confirmado
- **THEN** a janela não volta até o jogador escolher o personagem, e então volta com as marcas dele

#### Scenario: Login antes

- **WHEN** depois do reinício o jogador volta à seleção de personagem antes de a janela voltar
- **THEN** a janela do lugar antigo não volta; o guia segue o que o log mostrar depois

#### Scenario: App aberto antes do jogo

- **WHEN** o app abre com o Windows, lê o histórico da sessão de ontem e o jogo abre depois
- **THEN** a janela do lugar de ontem não volta

#### Scenario: Mudou de zona antes

- **WHEN** depois do reinício o jogador entra ao vivo em outra zona antes de a janela voltar
- **THEN** só aparece o guia da zona nova
