> **Substituída em parte pela change `character-profiles`** (perfil por personagem e liga em `profiles.json`, sem build "sem personagem", sem oferta automática de builds salvas, estado neutro sem perfil confirmado). Onde esta change contradiz aquela, vale aquela.

## Why

Bug do Denilson no dia do lançamento do 1.0 (2026-12-11): ele criou outro personagem para o 1.0 e o overlay continuou carregando a build do personagem antigo. A build não ficava atrelada ao personagem: o app guardava um único código em `build.json`, global, e trocar de personagem (pelo log ou à mão) só trocava o equipamento capturado. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Cada build fica atrelada a um personagem, pelo nome do personagem do próprio jogador (o mesmo nome que o `gear.json` já usa; só local, nunca sai da máquina, nunca nome de outro jogador). As builds ficam em `builds.json` (`domain::build_link::BuildLibrary`): os códigos salvos, o vínculo personagem → build e um espaço "sem personagem".
- Quando o personagem ativo muda (identidade do log ou escolha à mão), o overlay carrega a build daquele personagem. Personagem sem build: estado de importação/escolha, nunca a build de outro personagem.
- Importar ou escolher uma build com um personagem ativo a vincula a ele. Sem personagem conhecido (log desligado ou ainda sem nome), vale o espaço "sem personagem".
- Na aba Build, a lista "Builds salvas" mostra as builds dos outros personagens e a sem personagem; "Usar" vincula a escolhida ao personagem ativo (comando `choose_build`; lista por `list_builds`). "Remover" desvincula só o personagem ativo; o código some quando ninguém mais o usa.
- Migração: o `build.json` antigo nunca registrou de qual personagem era a build, então ela vira a build "sem personagem" (continua aparecendo com o log desligado) e é oferecida primeiro ao próximo personagem, sem aparecer sozinha para nenhum. O `builds.json` é escrito antes de o `build.json` ser apagado.
- A pílula "Personagem mudou" (requisito da change `character-switch`, ajustado aqui) passa a aparecer quando o personagem ativo muda para um sem build (antes: a cada volta à seleção com qualquer build salva) e some quando ele tem build.
- A árvore ao vivo: importar ou remover a build de um personagem apaga só as mudanças dele; os outros personagens mantêm as suas.

## Capabilities

### Modified Capabilities

- `build-import`: builds por personagem, troca pela identidade, escolha de build salva, migração do `build.json`.

Também ajusta o texto de requisitos ainda em changes abertas que contradiziam isto: `character-switch` (aviso de build ao trocar de personagem) e `passive-tree-from-log` (reimportação apaga só o personagem da build).

## Impact

- `crates/domain/src/build_link.rs` (novo), `crates/build/src/summary.rs` (`BuildSummary::label`), `src-tauri/src/builds.rs`, `src-tauri/src/gear.rs`, `src-tauri/src/passives.rs`, `src-tauri/src/lib.rs`, `src-tauri/permissions/overlay.toml`, `src/lib/BuildPanel.svelte`, `src/lib/buildLink.ts`, `src/App.svelte`, 7 catálogos de i18n, mocks do preview.
- Inegociáveis: nada novo é lido do jogo nem enviado; o `Client.txt` não é copiado; o nome do personagem do próprio jogador fica só em `builds.json`, local, como no `gear.json`; o código do PoB nunca vai para o log. Sem dependência nova.
