## ADDED Requirements

### Requirement: Troca de personagem esquece o anterior

A linha `Async connecting to <host>.login.pathofexile2.com:<porta>` (login ou volta à seleção de personagem) SHALL gerar o evento `CharacterSelect`, que MUST apagar personagem, classe, nível e zona do progresso e somar 1 a `switches`. Só uma subida de nível posterior SHALL voltar a informar o personagem. Chat MUST NOT gerar o evento.

Código: `crates/log_watcher/src/parse.rs` (`login_server`, `Event::CharacterSelect`), `crates/log_watcher/src/watch.rs` (`Progress::apply`, `switches`)

#### Scenario: Volta à seleção de personagem

- **WHEN** o log mostra `: Old (Mercenary) is now level 11` e depois a conexão ao servidor de login
- **THEN** o progresso fica sem personagem, classe e nível, e `switches` aumenta em 1

#### Scenario: Troca de zona

- **WHEN** o jogador só muda de zona (conexão ao servidor de instância)
- **THEN** o progresso não é apagado

#### Scenario: Novo personagem sobe de nível

- **WHEN** depois da seleção chega `: New (Witch Hunter) is now level 97`
- **THEN** o progresso fica com essa classe e esse nível

### Requirement: Classe e nível à mão para personagem desconhecido

Enquanto o log não conhece o personagem, a linha do overlay SHALL oferecer um seletor de classe e nível (`set_log_character`), validado no Rust (nível de 1 a 100). O valor SHALL valer só para aquele login (`switches`) e MUST ser substituído assim que o log nomear o personagem. O seletor MUST NOT agir no jogo.

Código: `src-tauri/src/game_log.rs` (`Manual`, `with_manual`, `validate_manual`, `GameLog::set_character`), `src-tauri/src/lib.rs` (`set_log_character`), `src/App.svelte`

#### Scenario: Personagem desconhecido

- **WHEN** o log foi lido depois de uma seleção de personagem e ainda não trouxe subida de nível
- **THEN** a linha mostra "Level ?" e o botão "Set class and level"

#### Scenario: Valor à mão substituído pelo log

- **WHEN** o jogador definiu "Witch Hunter" nível 96 e depois chega uma subida de nível do personagem
- **THEN** o overlay mostra a classe e o nível do log

#### Scenario: Nova seleção

- **WHEN** o jogador definiu classe e nível e volta à seleção de personagem
- **THEN** o valor à mão é descartado

### Requirement: Aviso de build ao trocar de personagem

Cada personagem tem a sua build (change `build-per-character`). Quando o personagem ativo muda com o app aberto para um personagem sem build, o overlay SHALL perguntar "Personagem mudou: importar build?", com um botão que abre a aba Build e um botão para dispensar. A primeira leitura (histórico) MUST NOT gerar o aviso.

Código: `src/App.svelte` (`switchPrompt`)

#### Scenario: Troca para personagem sem build

- **WHEN** o jogador entra com um personagem sem build depois de jogar com outro que tem build
- **THEN** o aviso aparece e "Open Build" abre a aba Build

#### Scenario: App aberto depois da troca

- **WHEN** o app inicia e o histórico do log já tem uma seleção de personagem
- **THEN** nenhum aviso aparece
