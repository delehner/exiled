## ADDED Requirements

### Requirement: Janela do mini HUD

O app SHALL ter uma segunda janela `hud`, no mesmo processo do overlay: pequena, transparente, sem decoração, sempre no topo, fora da barra de tarefas, não focável e oculta ao iniciar. Ela SHALL aparecer perto do cursor, no monitor em que o cursor está, dentro dele; MUST NOT tirar o foco do jogo; e SHALL deixar os cliques passarem quando mostra um toast. A capability da janela MUST ter só `core:event:default`.

Código: `src-tauri/tauri.conf.json` (janela `hud`), `src-tauri/capabilities/hud.json`, `src-tauri/src/hud.rs` (`near_cursor`, `show_at_cursor`, testes), `src/Hud.svelte`

#### Scenario: Cursor perto da borda

- **WHEN** o cursor está no canto inferior direito de um monitor 1920×1080
- **THEN** o HUD aparece acima e à esquerda do cursor, inteiro dentro do monitor

#### Scenario: O jogo mantém o foco

- **WHEN** o HUD aparece ou o jogador clica nele
- **THEN** o Path of Exile 2 continua sendo a janela em primeiro plano

### Requirement: F6 mostra um toast sem abrir o overlay

Um aperto do atalho de busca no vendedor SHALL mostrar o resultado como um toast de 2–3 s no mini HUD ("Busca aplicada", "O jogo não está em foco", sem build, sem termos ligados, falha ao enviar, outro atalho em andamento) e MUST NOT abrir o overlay. As teclas enviadas ao jogo SHALL continuar as do ADR 0010.

Código: `src-tauri/src/vendor_hotkey.rs`, `src-tauri/src/hud.rs` (`toast`), `src/lib/hud.ts` (`TOAST_KEYS`)

#### Scenario: Busca aplicada

- **WHEN** o jogador aperta F6 com o jogo em foco e um build importado
- **THEN** o jogo recebe Ctrl+F, Ctrl+A e Ctrl+V uma vez, o mini HUD mostra "Busca aplicada" por cerca de 2,5 s e o overlay continua oculto

#### Scenario: O jogo perde o foco no meio

- **WHEN** o jogo deixa de estar em primeiro plano entre as teclas
- **THEN** o resto não é enviado e o mini HUD mostra "O jogo não está em foco"

### Requirement: Selo do F2 em modo mini

Com "F2 abre" = selo mini e o overlay oculto, um aperto do atalho Selecionar item que leu um item SHALL mostrar no mini HUD um selo com o nome do item, a seta de equipamento (↑ melhor, = igual, ↓ pior que o item do slot) e o preço em Exalted Orbs (Divine Orbs a partir de um divine) com o ícone da fonte; para uma pilha de mais de um, o preço unitário e o total da pilha. Enquanto o preço carrega, o selo SHALL mostrar um spinner. O selo SHALL sumir cerca de 4 s depois de completo (ou no próximo aperto) e MUST ficar enquanto o ponteiro está sobre ele. O overlay MUST NOT abrir; ele recebe os eventos `check` do aperto oculto. O aperto MUST continuar com exatamente um Ctrl+C e uma leitura da área de transferência.

Código: `src-tauri/src/lib.rs` (`price_check`, `spawn_price`), `src-tauri/src/hud.rs` (`wanted`, `item`, `price`, `hud_hold`), `src/Hud.svelte`

#### Scenario: Anel melhor

- **WHEN** o jogador aperta F2 sobre um anel raro que vale mais que o anel mais fraco do build, com o preço automático ligado
- **THEN** o selo mostra o nome, ↑ e um spinner, e depois o preço do trade com o ícone do trade

#### Scenario: Pilha de moedas

- **WHEN** o jogador aperta F2 sobre 20 Chaos Orbs, com o preço automático desligado
- **THEN** o selo mostra o preço de uma (poe.ninja ou poe2scout, sem busca no trade), "×20" e o total da pilha

#### Scenario: Raro sem o preço automático

- **WHEN** o preço automático está desligado e o item é raro
- **THEN** nenhuma busca vai ao trade e o selo mostra a seta e "—" no lugar do preço

#### Scenario: Erro no aperto

- **WHEN** o jogo não está em foco ou o texto não é um item
- **THEN** o mini HUD mostra o toast correspondente e o overlay continua oculto

### Requirement: Seta de equipamento

A seta SHALL usar a mesma regra de valor da comparação de slots (stats desejados do build, com pesos e tetos). O item comparado SHALL ser o capturado no slot quando há build importado e equipamento capturado, senão o item do build. Entre os slots em que o item cabe, vale o de maior ganho; diferença de até 3% do valor do slot SHALL contar como igual. Itens que não são equipamento ou sem slot no build MUST NOT ter seta.

Código: `crates/upgrades/src/trend.rs` (`gear_trend`, `SAME_SHARE`), `crates/upgrades/tests/trend.rs`, `crates/domain/src/upgrade.rs` (`GearTrend`, `GearVerdict`)

#### Scenario: Anéis capturados fracos

- **WHEN** o jogador usa dois anéis piores que os do build e aperta F2 sobre o anel do build
- **THEN** a seta é ↑ para o slot do anel mais fraco

### Requirement: Abrir o overlay a partir do selo

Um clique no selo, ou o atalho de mostrar/ocultar (F3), SHALL esconder o mini HUD e abrir o overlay na tela do item do aperto, sem tirar o foco do jogo. Abrir o overlay por qualquer caminho SHALL esconder o mini HUD. O overlay SHALL guardar o resumo do selo numa região `aria-live` e anunciá-lo quando for aberto.

Código: `src-tauri/src/hud.rs` (`hud_open`), `src-tauri/src/overlay.rs` (`show`), `src/App.svelte` (`onHud`), `src/lib/hud.ts` (`summary`)

#### Scenario: Clique no selo

- **WHEN** o jogador clica no selo de um anel
- **THEN** o selo some e o overlay abre na tela do item com esse anel

### Requirement: Configuração "F2 abre"

As configurações SHALL ter "F2 abre" (com a tecla atual do atalho no rótulo) com Selo mini (padrão) e Overlay completo, e um Hint explicando o selo, nos 7 idiomas. `settings.json` SHALL guardar `f2_opens` (`mini` ou `overlay`); ausente ou desconhecido MUST valer `mini`. Com Overlay completo, o F2 SHALL abrir o overlay como antes. A captura guiada de equipamento SHALL sempre usar o overlay, e com o overlay já aberto o F2 SHALL atualizar o overlay.

Código: `src-tauri/src/settings.rs` (`F2Opens`, `f2_opens`, testes), `src/lib/SettingsPanel.svelte`, `src/lib/i18n/locales/*.ts`

#### Scenario: Arquivo antigo

- **WHEN** o `settings.json` não tem `f2_opens`
- **THEN** o F2 mostra o selo mini

#### Scenario: Overlay completo

- **WHEN** o jogador escolhe Overlay completo e aperta F2
- **THEN** o overlay abre na tela do item e o mini HUD não aparece
