> **Substituída em parte pela change `character-profiles`** (perfil por personagem e liga em `profiles.json`, sem build "sem personagem", sem oferta automática de builds salvas, estado neutro sem perfil confirmado). Onde esta change contradiz aquela, vale aquela.

## Why

Bug do Denilson: ao trocar de um Mercenary nível 11 para um Witch Hunter nível 96, a linha do overlay continuou mostrando "Level 11 • Mercenary". O `Client.txt` nunca diz qual personagem foi escolhido na tela de seleção: só traz `: <nome> (<classe>) is now level <n>` numa subida de nível. O app guardava o último desses para sempre. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Nova linha reconhecida do log: `Async connecting to <host>.login.pathofexile2.com:<porta>`, que o cliente escreve ao entrar no servidor de login (login ou volta à seleção de personagem; não em troca de zona). Ela vira o evento `CharacterSelect`.
- `CharacterSelect` esquece personagem, classe, nível e zona, e soma 1 a `switches`. Só a próxima subida de nível, que nomeia o personagem, volta a preencher.
- Enquanto o log não conhece o personagem, a linha do overlay oferece um seletor rápido de classe e nível (comando `set_log_character`); o valor da mão vale só para aquele login e some quando o log nomeia o personagem ou o jogador volta à seleção.
- Ao detectar uma troca com uma build salva, o overlay pergunta "Personagem mudou: importar build?" com atalho para a aba Build (a build não está atrelada a personagem).

## Capabilities

### Modified Capabilities

- `game-log`: evento de seleção de personagem, esquecimento do anterior, classe e nível à mão, aviso de build.

## Impact

- `crates/log_watcher` (`parse.rs`, `watch.rs`), `src-tauri/src/game_log.rs`, `src-tauri/src/lib.rs` (`set_log_character`), `src/App.svelte`, `src/lib/types.ts`, 7 catálogos de i18n.
- Inegociáveis: só leitura do log, nada enviado ao jogo nem para fora da máquina; a classe e o nível digitados ficam só no app (e só vão ao provedor de IA sob o `ProgressPermit` já existente, como os do log). Sem dependência nova.
