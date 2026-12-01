## ADDED Requirements

### Requirement: Janela do mini HUD

O app SHALL ter uma segunda janela `hud` no processo do overlay: transparente, sempre no topo, não focável, oculta ao iniciar. Ela MUST NOT tirar o foco do jogo e SHALL aparecer só enquanto o Path of Exile 2 roda. Sua capability MUST ter só `core:event:default`.

Código: `src-tauri/tauri.conf.json`, `src-tauri/capabilities/hud.json`, `src-tauri/src/hud.rs`, `src-tauri/src/lifecycle.rs`

#### Scenario: O jogo mantém o foco

- **WHEN** o HUD aparece ou o jogador clica nele
- **THEN** o Path of Exile 2 continua sendo a janela em primeiro plano

#### Scenario: O jogo fecha

- **WHEN** o Path of Exile 2 fecha com o HUD visível
- **THEN** o HUD esconde e não aparece de novo até o jogo voltar

### Requirement: Posição perto do cursor

O selo e os toasts SHALL aparecer abaixo e à direita do cursor, com um pequeno afastamento, do outro lado perto da borda direita ou de baixo, sempre dentro do monitor em que o cursor está. Os toasts SHALL deixar os cliques passarem; o selo recebe cliques.

Código: `src-tauri/src/hud.rs` (`near_cursor`, `show_at_cursor`, `pill_anchor`, testes)

#### Scenario: Cursor perto da borda

- **WHEN** o cursor está no canto inferior direito de um monitor 1920×1080
- **THEN** o HUD aparece acima e à esquerda do cursor, inteiro dentro do monitor

### Requirement: Selo fora da grade do inventário

Com "Ícones no inventário" ligado e o cursor sobre a grade do inventário (`domain::inventory`), o selo SHALL ficar logo fora da grade, abaixo dela e centrado sob a coluna da célula apertada, ou acima da grade quando não cabe embaixo (sem espaço nos dois, ao lado do cursor). Ele MUST NOT cobrir o item apertado nem as células vizinhas.

Código: `src-tauri/src/hud.rs` (`outside_grid`, `grid_spot`, testes)

#### Scenario: Aperto sobre a grade do inventário

- **WHEN** o jogador aperta F2 sobre uma armadura de 2×3 células na grade do inventário em 1920×1080
- **THEN** o selo aparece logo abaixo da grade, sob a coluna da célula apertada, sem cobrir nenhuma célula

### Requirement: Janela do tamanho do selo

A janela do selo SHALL ter exatamente o tamanho do selo desenhado: a página informa o tamanho (`hud_fit`, limitado aos tamanhos de um selo) e o Rust dimensiona e posiciona a janela. Até lá a janela MUST deixar os cliques passarem, para que nada invisível os bloqueie. O tamanho e a posição podem chegar em qualquer ordem.

Código: `src-tauri/src/hud.rs` (`hud_fit`, `PillFit`, testes), `src/Hud.svelte` (`fit`), `src-tauri/capabilities/hud.json`

#### Scenario: A janela é só o selo

- **WHEN** o selo aparece com a seta e o preço
- **THEN** a janela tem a largura e a altura do selo desenhado, e um clique fora dele chega ao jogo

### Requirement: F6 mostra um toast sem abrir o overlay

Um aperto do atalho de busca no vendedor SHALL mostrar o resultado como um toast de 2–3 s no mini HUD ("Busca aplicada", "O jogo não está em foco", sem build, sem termos, falha, outro atalho em andamento) e MUST NOT abrir o overlay. As teclas enviadas ao jogo SHALL continuar as do ADR 0010.

Código: `src-tauri/src/vendor_hotkey.rs`, `src-tauri/src/hud.rs` (`toast`), `src/lib/hud.ts` (`TOAST_KEYS`)

#### Scenario: Busca aplicada

- **WHEN** o jogador aperta F6 com o jogo em foco e um build importado
- **THEN** o jogo recebe Ctrl+F, Ctrl+A e Ctrl+V uma vez, o mini HUD mostra "Busca aplicada" por cerca de 2,5 s e o overlay continua oculto

#### Scenario: O jogo perde o foco no meio

- **WHEN** o jogo deixa de estar em primeiro plano entre as teclas
- **THEN** o resto não é enviado e o mini HUD mostra "O jogo não está em foco"

### Requirement: Selo do F2 em modo mini

Com "F2 abre" = selo mini e o overlay oculto, um F2 que leu um item SHALL mostrar uma pílula de ~24 px: o olho do exiled (ícone do app), a seta ↑ = ↓ (só equipamento) e o preço curto em Exalted ou Divine com o ícone da moeda (pilha: só o unitário). O selo MUST NOT mostrar o nome. O overlay MUST NOT abrir e o aperto MUST continuar com um só Ctrl+C.

Código: `src-tauri/src/hud.rs` (`item`, `price`), `src/Hud.svelte`, `src/lib/hud.ts` (`shortAmount`)

#### Scenario: Anel melhor

- **WHEN** o jogador aperta F2 sobre um anel raro melhor que o anel mais fraco, com o preço automático ligado
- **THEN** o selo mostra o olho pulsando e ↑, e depois o preço curto do trade com o ícone da moeda; a fonte fica na dica

#### Scenario: Pilha de moedas

- **WHEN** o jogador aperta F2 sobre 20 Chaos Orbs com o preço automático desligado
- **THEN** o selo mostra o olho e o preço de uma (poe.ninja ou poe2scout, sem trade), e a dica mostra "×20" e o total

#### Scenario: Erro no aperto

- **WHEN** o jogo não está em foco ou o texto não é um item
- **THEN** o mini HUD mostra o toast correspondente e o overlay continua oculto

### Requirement: Dica e rótulo do selo

O selo SHALL ter uma dica (`title`) e um `aria-label` com o nome do item, o veredito, o preço completo com a fonte (ou "Sem preço"), o total da pilha e "Clique para abrir no exiled", nos 7 idiomas.

Código: `src/Hud.svelte`, `src/lib/hud.ts` (`summary`), `src/lib/i18n/locales/*.ts` (`hud.open`)

#### Scenario: Dica de uma pilha

- **WHEN** o jogador para o ponteiro sobre o selo de 20 Chaos Orbs
- **THEN** a dica mostra "Chaos Orb", o preço de uma com a fonte, "Pilha de 20" com o total e "Clique para abrir no exiled"

### Requirement: Preço do selo sem busca nova no trade

No modo mini, moedas, gemas e outros itens que não vão ao trade SHALL ser precificados no aperto pelo poe2scout/poe.ninja, na liga selecionada. Raros, mágicos, normais e únicos MUST NOT disparar busca no trade sem "Ver o preço automaticamente"; o selo mostra então "—".

Código: `src-tauri/src/hud.rs` (`prices_without_trade`), `src-tauri/src/lib.rs` (`price_check`)

#### Scenario: Raro sem o preço automático

- **WHEN** o preço automático está desligado e o item é raro
- **THEN** nenhuma busca vai ao trade e o selo mostra a seta e "—"

### Requirement: Tempo de vida do selo

Enquanto o preço carrega, o olho do selo SHALL pulsar de leve (sem spinner; mais devagar com movimento reduzido). Ele SHALL sumir cerca de 4 s depois de completo, no próximo aperto ou quando o overlay abrir, e MUST ficar enquanto o ponteiro está sobre ele.

Código: `src-tauri/src/hud.rs` (`hide_after`, `hud_hold`), `src/Hud.svelte`

#### Scenario: Ponteiro sobre o selo

- **WHEN** o jogador para o ponteiro sobre o selo
- **THEN** o selo fica até o ponteiro sair, e some uns 4 s depois

### Requirement: Seta de equipamento

A seta SHALL usar a regra de valor da comparação de slots (stats desejados do build, pesos e tetos) contra o item capturado no slot, ou o do build sem captura. Vale o slot de maior ganho; até 3% do valor do slot conta como igual. Item que não é equipamento ou sem slot no build MUST NOT ter seta.

Código: `crates/upgrades/src/trend.rs` (`gear_trend`, `SAME_SHARE`), `crates/upgrades/tests/trend.rs`, `crates/domain/src/upgrade.rs` (`GearTrend`, `GearVerdict`)

#### Scenario: Anéis capturados fracos

- **WHEN** o jogador usa dois anéis piores que os do build e aperta F2 sobre o anel do build
- **THEN** a seta é ↑ para o slot do anel mais fraco

### Requirement: Abrir o overlay a partir do selo

Um clique no selo, ou o atalho de mostrar/ocultar (F3), SHALL esconder o mini HUD e abrir o overlay na tela do item do aperto, sem tirar o foco do jogo. O overlay SHALL guardar o resumo do selo numa região `aria-live` e anunciá-lo quando for aberto.

Código: `src-tauri/src/hud.rs` (`hud_open`), `src-tauri/src/overlay.rs` (`show`), `src/App.svelte` (`onHud`), `src/lib/hud.ts` (`summary`)

#### Scenario: Clique no selo

- **WHEN** o jogador clica no selo de um anel
- **THEN** o selo some e o overlay abre na tela do item com esse anel

### Requirement: Configuração "F2 abre"

As configurações SHALL ter "F2 abre" (com a tecla atual no rótulo): Selo mini (padrão) e Overlay completo, com Hint, nos 7 idiomas. `f2_opens` ausente ou desconhecido MUST valer `mini`. Com Overlay completo, ou com o overlay já aberto, o F2 SHALL abrir ou atualizar o overlay como antes; a captura guiada SHALL sempre usar o overlay.

Código: `src-tauri/src/settings.rs` (`F2Opens`, testes), `src/lib/SettingsPanel.svelte`, `src/lib/i18n/locales/*.ts`

#### Scenario: Arquivo antigo

- **WHEN** o `settings.json` não tem `f2_opens`
- **THEN** o F2 mostra o selo mini

#### Scenario: Overlay completo

- **WHEN** o jogador escolhe Overlay completo e aperta F2
- **THEN** o overlay abre na tela do item e o mini HUD não aparece

### Requirement: Itens lembrados por célula do inventário

Com "Ícones no inventário" ligado, cada F2 com o jogo em primeiro plano e o cursor sobre a grade 12×5 SHALL lembrar o item na célula sob o cursor, como quer que o inventário tenha aberto (tecla, baú, vendedor), sem mudar o estado dos ícones. A célula MUST vir só do cursor, da área cliente e do layout; nada é lido da tela.

Código: `src-tauri/src/inventory.rs` (`remember`), `crates/domain/src/inventory.rs` (`Grid::cell_at`)

#### Scenario: Aperto sobre o inventário

- **WHEN** o jogador aperta F2 sobre um anel na terceira coluna da primeira linha do inventário
- **THEN** o anel fica lembrado na célula (2, 0), com um só Ctrl+C enviado

#### Scenario: Aperto fora do inventário

- **WHEN** o cursor está no baú ou no vendedor
- **THEN** nada é lembrado

#### Scenario: Inventário aberto pelo baú

- **WHEN** o baú abriu o inventário (sem a tecla) e o jogador aperta F2 sobre um anel na grade
- **THEN** o anel fica lembrado, e o estado dos ícones não muda

#### Scenario: Rótulo do chão na área da grade

- **WHEN** o inventário está fechado e o jogador aperta F2 num rótulo do chão sobre a área da grade
- **THEN** o rótulo fica lembrado nessa célula (caso raro aceito) e o próximo F2 de um item nela o substitui

### Requirement: Entradas velhas saem

Um aperto numa célula lembrada SHALL substituir a entrada dela, inclusive por outro item. O mesmo item (nome, base, nível, linhas) apertado noutra célula SHALL ficar só na nova; pilhas iguais em células diferentes são entradas diferentes. As entradas SHALL ficar só na memória, por liga e personagem, e MUST ser esquecidas quando o jogo fecha ou em "Limpar".

Código: `crates/domain/src/inventory.rs` (`remember`, teste), `src-tauri/src/inventory.rs` (`identity`, `exited`, `inventory_clear`)

#### Scenario: Outro item na célula

- **WHEN** a célula (0, 0) lembra um anel e o jogador aperta F2 sobre um amuleto nela
- **THEN** a célula passa a lembrar o amuleto

### Requirement: Layout da grade

O layout SHALL ser uma função pura testada: grade ancorada no canto inferior direito da área cliente, escalando com a altura (ou largura × 3/4 abaixo de 4:3). Uma calibração por tamanho de janela (dois cliques nas células dos cantos) SHALL substituir o layout.

Código: `crates/domain/src/inventory.rs`, `src-tauri/src/inventory.rs` (`inventory_calibrate_*`)

#### Scenario: Ultrawide

- **WHEN** a janela do jogo tem 2560×1080
- **THEN** a grade tem o mesmo tamanho da de 1920×1080, deslocada 640 px para a direita

#### Scenario: Calibração

- **WHEN** o jogador clica em Calibrar, abre o inventário e clica no centro das células dos dois cantos
- **THEN** a calibração é salva para esse tamanho de janela e passa a valer

### Requirement: Tecla do inventário observada passivamente

A tecla do inventário (padrão `I`) SHALL ser observada por um hook de baixo nível que MUST sempre passá-la adiante, nunca registrada como atalho. O hook SHALL repassar só ela e Esc, só o primeiro key-down, nunca teclas injetadas, e existir só com o jogo rodando e a opção ligada (ADR 0012).

Código: `src-tauri/src/inventory.rs` (`hook`, `apply`), `crates/hotkey/src/watch.rs` (`watched_key`)

#### Scenario: Corrida entre o fim do jogo e um salvamento

- **WHEN** o jogo fecha enquanto o jogador desliga "Ícones no inventário"
- **THEN** o hook fica desligado: início, fim do jogo e salvamento recalculam o estado em série (`hotkey::watch::watched_key`)

#### Scenario: O jogo recebe a tecla

- **WHEN** o jogador aperta I com o hook ativo
- **THEN** o inventário abre no jogo normalmente

### Requirement: Ícones ao abrir o inventário

Com o jogo em primeiro plano, a tecla do inventário SHALL alternar só a visibilidade dos ícones: visíveis, esconde; senão mostra no mini HUD cada célula lembrada da liga e personagem (seta e preço quando os tem, senão um ponto), sem pegar cliques. Esc e 30 s SHALL esconder. Nada MUST ser enviado ao jogo.

Código: `src-tauri/src/inventory.rs` (`on_key`), `crates/domain/src/inventory.rs` (`Panel`), `src/Hud.svelte`

#### Scenario: Abrir e fechar

- **WHEN** o jogador aperta I com três itens lembrados e depois aperta I de novo
- **THEN** os três ícones aparecem nas células e depois somem

#### Scenario: Célula sem seta nem preço

- **WHEN** o item lembrado não tem preço (busca falhou ou desligada) nem seta (sem build)
- **THEN** a célula mostra um ponto neutro, para o jogador ver que o item foi lembrado

#### Scenario: Estado fora de passo

- **WHEN** o jogador fechou o inventário com outra tecla com os ícones visíveis e o abre com a tecla em menos de 30 s
- **THEN** esse aperto esconde os ícones e o fechamento seguinte os mostra sobre o inventário fechado, no máximo por 30 s; depois disso a próxima abertura os mostra de novo

### Requirement: Log da tecla e dos ícones

Cada decisão da tecla do inventário (só a decisão e o estado presumido, nunca o nome ou o código da tecla, ADR 0012) SHALL ir ao log em `debug`; cada item lembrado (célula e contagem, sem o nome) e cada exibição dos ícones (contagem de células) SHALL ir em `info`. Nenhuma tecla apertada MUST ir ao log; só a tecla configurada, quando o hook liga.

Código: `src-tauri/src/inventory.rs` (`remember`, `on_key`, `apply`), `crates/hotkey/src/watch.rs` (`key_name`)

#### Scenario: Diagnóstico

- **WHEN** o jogador aperta F2 sobre um item da grade e abre o inventário com a tecla
- **THEN** o log tem uma linha `info` "item remembered" com a contagem e uma "icons shown" com o número de células

### Requirement: Ícones do inventário em pílula

Cada ícone do inventário SHALL ser a mesma pílula compacta do selo, menor (~17 px de altura), no canto inferior direito da célula, com o olho do exiled quando a célula tem espaço (a partir de ~67 px; em 1080p, só a seta e o preço).

Código: `src/Hud.svelte` (`.tag`)

#### Scenario: Inventário em 1440p

- **WHEN** o jogador abre o inventário com itens lembrados num jogo em 2560×1440
- **THEN** cada célula lembrada mostra a pílula com o olho, a seta e o preço curto

### Requirement: Configuração "Ícones no inventário"

As configurações SHALL ter "Ícones no inventário" (ligado por padrão) com Hint, a tecla do inventário (gravada apertando a tecla: letra, dígito, F1–F12 ou Tab; inválida vale `I`), Calibrar, Usar o layout padrão e Limpar, nos 7 idiomas. A calibração MUST mudar só pelos seus comandos, nunca por um salvamento das configurações.

Código: `src-tauri/src/settings.rs`, `src-tauri/src/lib.rs` (`set_settings`), `src/lib/InventoryKeyField.svelte`, `src/lib/inventoryKey.ts`

#### Scenario: Tecla inválida

- **WHEN** o arquivo tem `"inventory_key": "Ctrl+Q"`
- **THEN** a tecla observada é `I`

#### Scenario: Letra gravada

- **WHEN** o jogador clica no campo da tecla do inventário e aperta B
- **THEN** a tecla salva é `B` e o hook passa a observar B
