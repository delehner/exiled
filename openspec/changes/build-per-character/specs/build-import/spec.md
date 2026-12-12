## REMOVED Requirements

### Requirement: Só o código salvo em build.json

**Reason**: a build única e global em `build.json` não sabia de qual personagem era; trocar de personagem mostrava a build do anterior.

**Migration**: substituído por "Builds salvas por personagem em builds.json" e "Migração do build.json global"; o `build.json` é migrado na primeira partida.

## ADDED Requirements

### Requirement: Builds salvas por personagem em builds.json

O app SHALL guardar em `builds.json` os códigos, um rótulo curto, o vínculo nome do personagem → build e a build "sem personagem". O nome é o do próprio jogador (o do `gear.json`), MUST NOT ser de outro jogador nem sair da máquina. A escrita SHALL ser atômica, com o estado mais novo. O código MUST NOT ir para o log.

Código: `crates/domain/src/build_link.rs`, `src-tauri/src/builds.rs` (`Builds::persist`)

#### Scenario: Reabrir o app

- **WHEN** o jogador importa uma build para um personagem e reinicia o app
- **THEN** a build volta para esse personagem a partir de `builds.json`, decodificada no primeiro uso

### Requirement: Arquivo de builds inválido e códigos sem uso

`builds.json` inválido ou grande demais MUST virar "nenhuma build", com só linha e coluna do erro no log. O mesmo código SHALL ser guardado uma vez, e o código que nenhum personagem usa (nem a build sem personagem) SHALL ser apagado.

Código: `crates/domain/src/build_link.rs` (`BuildLibrary::sanitized`, `prune`), `src-tauri/src/builds.rs` (`load_library`)

#### Scenario: Arquivo inválido

- **WHEN** `builds.json` está corrompido na partida
- **THEN** o app ignora o arquivo, sem builds, e o log traz só linha e coluna do erro, nunca o conteúdo

### Requirement: A build segue o personagem ativo

A build mostrada SHALL ser a do personagem ativo (o do equipamento: nomeado pelo log ou escolhido à mão). Quando ele muda, o overlay SHALL carregar a build dele, com o preço salvo dela. Personagem sem build MUST NOT ver a de outro: a aba Build mostra a importação e as builds salvas. Sem personagem conhecido, vale a build sem personagem.

Código: `src-tauri/src/builds.rs` (`set_character`), `src-tauri/src/gear.rs` (`push_to_builds`)

#### Scenario: Personagem novo

- **WHEN** o jogador tem uma build no personagem antigo e o log passa a nomear um personagem novo
- **THEN** o overlay não mostra build nenhuma para o novo, e a aba Build oferece importar ou usar a build salva do antigo

#### Scenario: Volta ao personagem antigo

- **WHEN** o jogador volta ao personagem antigo
- **THEN** a build dele volta, com o preço salvo

### Requirement: Importar ou escolher vincula ao personagem ativo

`import_build` SHALL vincular o código ao personagem ativo (sem personagem: à build sem personagem). `list_builds` SHALL devolver o personagem ativo e as builds que não são a dele, a sem personagem primeiro, cada uma com quem a usa. `choose_build` SHALL vincular a escolhida ao personagem ativo. `clear_build` SHALL desvincular só o personagem ativo.

Código: `src-tauri/src/builds.rs` (`import_build`, `list_builds`, `choose_build`, `clear_build`), `src/lib/BuildPanel.svelte`

#### Scenario: Importar com personagem ativo

- **WHEN** o log nomeia "Novo" e o jogador importa um código
- **THEN** a build fica vinculada a "Novo", e a do personagem antigo continua vinculada ao antigo

#### Scenario: Escolher a build de outro personagem

- **WHEN** o personagem ativo não tem build e o jogador clica "Usar" numa build salva do antigo
- **THEN** os dois personagens passam a usar a mesma build, guardada uma vez

### Requirement: Esquecer e reimportar por personagem

Esquecer o equipamento de um personagem SHALL apagar o vínculo de build dele. Importar ou remover a build de um personagem SHALL apagar só as mudanças da árvore ao vivo dele; os outros mantêm as suas.

Código: `src-tauri/src/gear.rs` (`forget_character`), `src-tauri/src/passives.rs` (`on_import`)

#### Scenario: Reimportar num personagem

- **WHEN** o jogador importa de novo a build de "Novo"
- **THEN** a árvore ao vivo de "Novo" volta à importada, e a do personagem antigo continua com as mudanças dela

### Requirement: Migração do build.json global

Sem `builds.json` e com o `build.json` antigo, o app SHALL migrar a build na partida. O antigo não diz de quem ela era, então ela MUST NOT ser vinculada a personagem: vira a build sem personagem, oferecida primeiro ao próximo. O `build.json` só SHALL ser apagado depois de o `builds.json` ser escrito.

Código: `src-tauri/src/builds.rs` (`load_library`)

#### Scenario: Atualização com o personagem novo ativo

- **WHEN** o jogador atualiza com uma build em `build.json` e o personagem ativo é o novo do 1.0
- **THEN** o novo não mostra build, a lista oferece a build antiga primeiro, e "Usar" a vincula a ele

#### Scenario: Log desligado

- **WHEN** o jogador atualiza com o log desligado e sem personagem escolhido
- **THEN** a build antiga continua aparecendo, como antes
