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

### Requirement: Selo no cursor também na grade do inventário

Também sobre a grade do inventário o selo SHALL ficar junto ao cursor lido no aperto, como em qualquer outro lugar (change `gear-equipped-only`; antes ia para fora da grade, longe do cursor).

Código: `src-tauri/src/hud.rs` (`pill_anchor`), `crates/domain/src/placement.rs`

#### Scenario: Aperto sobre a grade do inventário

- **WHEN** o jogador aperta F2 sobre uma armadura na grade do inventário
- **THEN** o selo aparece logo abaixo e à direita do cursor, sem cobrir a ponta dele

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

Com "Ícones no inventário" ligado, cada F2 com o jogo em primeiro plano e o cursor sobre a grade 12×5 ou sobre um slot de equipamento SHALL lembrar o item nessa célula ou slot, sem mudar o estado do painel, e SHALL guardar com ele o resultado do aperto (preço ou sem preço) quando chegar.

Código: `src-tauri/src/inventory.rs` (`remember`, `set_result`), `crates/domain/src/inventory.rs` (`Grid::place_at`), `src-tauri/src/lib.rs` (`spawn_price`)

#### Scenario: Aperto sobre o inventário

- **WHEN** o jogador aperta F2 sobre um anel na terceira coluna da primeira linha do inventário
- **THEN** o anel fica lembrado na célula (2, 0), com um só Ctrl+C enviado

#### Scenario: Aperto sobre um item equipado

- **WHEN** o jogador aperta F2 sobre as botas equipadas no painel de equipamento
- **THEN** as botas ficam lembradas no slot Boots, e o resultado do aperto fica guardado com elas

#### Scenario: Aperto fora do inventário

- **WHEN** o cursor está no baú ou no vendedor
- **THEN** nada é lembrado

### Requirement: Lugar do aperto só pela geometria

A célula ou o slot de um aperto MUST vir só do cursor, da área cliente do jogo e do layout, como quer que o inventário tenha aberto (tecla, baú, vendedor); nada é lido da tela.

Código: `src-tauri/src/inventory.rs` (`remember`, `set_result`), `crates/domain/src/inventory.rs` (`Grid::place_at`), `src-tauri/src/lib.rs` (`spawn_price`)

#### Scenario: Inventário aberto pelo baú

- **WHEN** o baú abriu o inventário (sem a tecla) e o jogador aperta F2 sobre um anel na grade
- **THEN** o anel fica lembrado, e o estado do painel não muda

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

A tecla do inventário (padrão `I`), Esc e Enter SHALL ser observados por um hook de teclado de baixo nível que MUST sempre passá-los adiante (`CallNextHookEx`), nunca registrados como atalho. O hook SHALL existir só com o jogo rodando e a opção ligada (ADRs 0012, 0014 e 0015). Nenhuma entrada MUST ser enviada ao jogo.

Código: `src-tauri/src/inventory.rs` (`hook`, `mouse_hook`, `watch_clicks`, `apply`, `KeyDown`), `crates/hotkey/src/watch.rs` (`watched_key`, `VK_SPACE`)

#### Scenario: Corrida entre o fim do jogo e um salvamento

- **WHEN** o jogo fecha enquanto o jogador desliga "Ícones no inventário"
- **THEN** o hook fica desligado: início, fim do jogo e salvamento recalculam o estado em série (`hotkey::watch::watched_key`)

#### Scenario: O jogo recebe a tecla

- **WHEN** o jogador aperta I, Esc, Enter ou Espaço com o hook ativo
- **THEN** o jogo recebe a tecla normalmente (abre o inventário, fecha os painéis, abre o chat)

### Requirement: O que o hook de teclado repassa

O hook de teclado SHALL repassar ao exiled só a tecla do inventário, Esc e Enter e, só enquanto o painel é tido como aberto, o Espaço ("fechar todos os painéis"): só o primeiro key-down, nunca teclas injetadas, junto com se Ctrl, Alt, Shift ou Windows estava pressionado. Qualquer outra tecla MUST NOT sair dele.

Código: `src-tauri/src/inventory.rs` (`hook`, `mouse_hook`, `watch_clicks`, `apply`, `KeyDown`), `crates/hotkey/src/watch.rs` (`watched_key`, `VK_SPACE`)

#### Scenario: Outra tecla

- **WHEN** o jogador aperta W, uma habilidade ou qualquer tecla que não a do inventário, Esc, Enter ou (com o painel aberto) Espaço
- **THEN** o hook não repassa nada ao exiled e o jogo recebe a tecla como sempre

### Requirement: Cliques observados passivamente com o painel aberto

Só enquanto o painel é tido como aberto com o jogo em primeiro plano, um hook de mouse de baixo nível (`WH_MOUSE_LL`) SHALL observar os cliques esquerdos: MUST sempre passá-los adiante (`CallNextHookEx`), nunca engolir evento, e repassar só a posição de um clique esquerdo real (não injetado); movimento, outros botões e roda MUST NOT sair dele.

Código: `src-tauri/src/inventory.rs` (`hook`, `mouse_hook`, `watch_clicks`, `apply`, `KeyDown`), `crates/hotkey/src/watch.rs` (`watched_key`, `VK_SPACE`)

#### Scenario: O jogo recebe o clique

- **WHEN** o jogador clica num item do inventário ou no X do painel com o hook de mouse ativo
- **THEN** o jogo recebe o clique normalmente (pega o item, fecha o painel)

#### Scenario: Hook de mouse só com o painel aberto

- **WHEN** o painel é tido como fechado, ou o jogo não está em primeiro plano
- **THEN** não há hook de mouse instalado e o Espaço não sai do hook de teclado

### Requirement: Ícones ao abrir o inventário

Os ícones SHALL seguir o painel que o exiled acredita estar aberto (`Panel`), com o jogo em primeiro plano. Com ele aberto, o mini HUD SHALL mostrar cada célula e slot lembrados da liga e personagem (seta e preço, ou um ponto). A tecla sozinha SHALL abrir um painel fechado e fechar um aberto; com Ctrl, Alt, Shift ou Windows MUST NOT mudar nada.

Código: `crates/domain/src/inventory.rs` (`Panel`), `src-tauri/src/inventory.rs`, `src/Hud.svelte`

#### Scenario: Abrir e fechar

- **WHEN** o jogador aperta B (sua tecla do inventário) com três itens lembrados e depois aperta B de novo
- **THEN** os três ícones aparecem e depois somem

#### Scenario: Célula sem seta nem preço

- **WHEN** o item lembrado não tem preço (busca falhou ou desligada) nem seta (sem build)
- **THEN** a célula mostra um ponto neutro, para o jogador ver que o item foi lembrado

#### Scenario: Esquiva com Espaço

- **WHEN** o jogador aperta Espaço (a esquiva) com o inventário aberto e fora do chat
- **THEN** o jogo fecha todos os painéis, o exiled considera o inventário fechado e os ícones somem (ADR 0015)

#### Scenario: Estado fora de passo

- **WHEN** o jogador fechou o inventário de um jeito que o exiled não vê (a tecla de outro painel) com os ícones visíveis
- **THEN** os ícones só aparecem enquanto o cursor está sobre onde o painel estava, até o próximo clique ou tecla de fechar; Esc volta o estado para fechado

### Requirement: Chat não muda o painel

Enter SHALL abrir o chat, e Enter ou Esc SHALL fechá-lo; enquanto uma linha do chat é digitada, a tecla do inventário e o Espaço são letras e MUST NOT mudar o painel, e o Esc fecha só o chat. Alt+Enter (tela cheia) MUST NOT mudar o chat. Um chat sem Enter nem Esc por 20 s SHALL ser tido como fechado.

Código: o mesmo do requisito "Ícones ao abrir o inventário".

#### Scenario: Digitar no chat com o inventário aberto

- **WHEN** o jogador abre o inventário com B, aperta Enter, digita "trade bob", aperta Enter e depois B
- **THEN** os "b" e o espaço digitados não mudam nada, e o último B fecha o inventário e esconde os ícones

#### Scenario: Esc no chat

- **WHEN** o inventário está aberto, o jogador abre o chat com Enter e o fecha com Esc
- **THEN** só o chat fecha: os ícones continuam, e o próximo B os esconde

### Requirement: Esc e Espaço fecham o painel

Esc e Espaço, fora do chat, SHALL sempre fechar o painel e esconder os ícones; com o painel fechado, MUST NOT mudar nada.

Código: o mesmo do requisito "Ícones ao abrir o inventário".

#### Scenario: Fechar com Esc

- **WHEN** o jogador abre o inventário com B e fecha com Esc
- **THEN** os ícones somem, e o próximo B os mostra de novo

#### Scenario: Fechar com Espaço

- **WHEN** o jogador abre o inventário com I e aperta Espaço
- **THEN** os ícones somem, e o próximo I os mostra de novo

#### Scenario: Esc com o inventário fechado

- **WHEN** o jogador aperta Esc sem o inventário aberto
- **THEN** nada muda, e o próximo B mostra os ícones

### Requirement: Cliques fecham o painel

Um clique esquerdo no X do painel ou fora do painel (mundo do jogo, baú, vendedor, outro painel) SHALL fechar o painel e esconder os ícones; um clique em outro lugar do painel (itens, slots, moldura, cabeçalho) MUST NOT fechá-lo. Um clique fora da área cliente do jogo ou sobre uma janela do exiled MUST NOT mudar nada. `Grid::click_at` e `Grid::close_button_area` dão a área.

Código: o mesmo do requisito "Ícones ao abrir o inventário".

#### Scenario: Fechar pelo X do painel

- **WHEN** o jogador abre o inventário com I e fecha clicando no X do painel (teste 24)
- **THEN** os ícones somem na hora, e o próximo I os mostra de novo

#### Scenario: Clique em itens do painel

- **WHEN** o inventário está aberto e o jogador clica em itens da grade e nos slots de equipamento
- **THEN** os ícones continuam

#### Scenario: Clique no mundo do jogo

- **WHEN** o inventário está aberto e o jogador clica no mundo do jogo, fora do painel
- **THEN** os ícones somem

#### Scenario: Clique no overlay do exiled

- **WHEN** o inventário está aberto e o jogador clica dentro do overlay do exiled aberto por um ícone
- **THEN** os ícones continuam

### Requirement: Troca de zona fecha o painel

Uma troca de zona no log do jogo (entrar numa área, voltar à seleção de personagem) SHALL fechar o painel; as linhas antigas lidas na partida MUST NOT. `src-tauri/src/game_log.rs` (`pass_on`) as repassa.

Código: o mesmo do requisito "Ícones ao abrir o inventário".

#### Scenario: Troca de zona

- **WHEN** o inventário está aberto e o jogador entra numa área nova (o log mostra a troca de zona)
- **THEN** os ícones somem, e o próximo I os mostra de novo

### Requirement: Jogo fora da frente ou cursor longe escondem os ícones

O jogo sair do primeiro plano (alt-tab, outra janela, minimizar) SHALL esconder os ícones na hora; a volta do jogo SHALL mostrá-los de novo se o painel estava aberto. O cursor fora da área do painel (cabeçalho, equipamento, grade e moldura) por 4 s SHALL esconder os ícones até ele voltar; o painel continua aberto, e a tecla o fecha.

Código: o mesmo do requisito "Ícones ao abrir o inventário".

#### Scenario: Alt-tab

- **WHEN** o jogador está com o inventário aberto e troca de janela com alt-tab
- **THEN** os ícones somem; quando ele volta ao jogo, eles reaparecem, e o B seguinte os esconde (fecha o inventário)

#### Scenario: Minimizar

- **WHEN** o jogo é minimizado com o inventário aberto e restaurado depois
- **THEN** os ícones somem ao minimizar e voltam ao restaurar

#### Scenario: Cursor longe do painel

- **WHEN** o inventário está aberto e o cursor fica 4 s no mundo do jogo, longe do painel
- **THEN** os ícones somem e voltam quando o cursor volta ao painel

### Requirement: O F2 e o painel

O F2 MUST NOT mudar o estado do painel. O selo do F2 cobre os ícones enquanto aparece; eles voltam quando ele some, com o painel aberto. Um aviso do guia ativo espera atrás dos ícones.

Código: o mesmo do requisito "Ícones ao abrir o inventário".

#### Scenario: F2 com o inventário aberto

- **WHEN** o jogador aperta F2 sobre um item com o inventário aberto
- **THEN** o estado do painel não muda e os ícones continuam seguindo o painel

### Requirement: Painéis que o exiled não vê

Painéis abertos com teclas que o exiled não conhece (mapa, social, opções) MUST NOT ser adivinhados: um fechamento que ele não vê deixa os ícones só enquanto o cursor está sobre onde o painel estava, até o próximo clique fora do painel, Esc ou Espaço. Nada MUST ser enviado ao jogo nem lido da tela.

Código: o mesmo do requisito "Ícones ao abrir o inventário".

#### Scenario: Outro painel fecha o inventário

- **WHEN** o jogador abre o mapa, que fecha o inventário sem o exiled ver, e tira o cursor de onde o painel estava
- **THEN** os ícones somem e só voltam com o cursor de novo sobre essa área, até o próximo clique fora do painel, Esc ou Espaço

### Requirement: Log da tecla e dos ícones

Cada decisão do painel (só a decisão e o estado, nunca o nome ou o código da tecla, ADR 0012) SHALL ir ao log em `debug`; cada item lembrado (célula ou slot e contagem, sem o nome), cada F2 não lembrado (motivo e posição), cada exibição dos ícones (contagem) e cada clique num ícone SHALL ir em `info`. Nenhuma tecla apertada MUST ir ao log.

Código: `src-tauri/src/inventory.rs` (`remember`, `on_key`, `watch_panel`, `show`, `inventory_open`, `apply`), `crates/hotkey/src/watch.rs` (`key_name`)

#### Scenario: Diagnóstico

- **WHEN** o jogador aperta F2 sobre um item da grade, abre o inventário com a tecla e fecha com Esc
- **THEN** o log tem uma linha `info` "item remembered", uma "icons shown" com o número de lugares e uma `debug` "close signal", sem dizer qual tecla

### Requirement: Ícones do inventário em pílula

Cada ícone do inventário SHALL ser a mesma pílula compacta do selo, menor (~17 px de altura), no canto inferior direito da célula ou do slot, com o olho do exiled quando o lugar tem espaço (a partir de ~67 px; em 1080p, nas células, só a seta e o preço), uma dica com a seta e o preço e "Clique para abrir no exiled".

Código: `src/Hud.svelte` (`.tag`), `src/lib/hud.ts` (`iconSummary`)

#### Scenario: Inventário em 1440p

- **WHEN** o jogador abre o inventário com itens lembrados num jogo em 2560×1440
- **THEN** cada célula e slot lembrados mostram a pílula com o olho, a seta e o preço curto

### Requirement: Configuração "Ícones no inventário"

As configurações SHALL ter "Ícones no inventário" (ligado por padrão) com Hint, a tecla do inventário (gravada apertando a tecla: letra, dígito, F1–F12 ou Tab; inválida vale `I`), Calibrar, Usar o layout padrão e Limpar, nos 7 idiomas. A calibração MUST mudar só pelos seus comandos, nunca por um salvamento das configurações.

Código: `src-tauri/src/settings.rs`, `src-tauri/src/lib.rs` (`set_settings`), `src/lib/InventoryKeyField.svelte`, `src/lib/inventoryKey.ts`

#### Scenario: Tecla inválida

- **WHEN** o arquivo tem `"inventory_key": "Ctrl+Q"`
- **THEN** a tecla observada é `I`

#### Scenario: Letra gravada

- **WHEN** o jogador clica no campo da tecla do inventário e aperta B
- **THEN** a tecla salva é `B` e o hook passa a observar B

### Requirement: Ícones nos itens equipados

O painel de equipamento SHALL ter geometria fixa em relação à grade (`domain::inventory::EquipSlot`: armas I/II do conjunto visível, elmo, corpo, amuleto, anéis, luvas, cinto, botas, frascos e amuletos de carga), em células a partir do canto da grade; a calibração da grade SHALL mover e escalar os slots junto. Os ícones dos slots SHALL aparecer sempre que os da grade aparecem.

Código: `crates/domain/src/inventory.rs` (`SLOTS`, `Grid::slot_area`, `Grid::icons_area`, testes)

#### Scenario: Equipamento aberto

- **WHEN** o jogador apertou F2 no elmo e nas botas equipados e abre o inventário
- **THEN** o elmo e as botas mostram seus ícones nos slots, junto com os ícones da grade

### Requirement: Preço do equipamento capturado nos slots

Um slot equipado sem F2 lembrado SHALL mostrar o preço do equipamento capturado da aba Build, quando ela tem um: o último resultado da liga atual, só da memória. Isso MUST NOT fazer busca nova. O slot com F2 lembrado mostra o do F2.

Código: `src-tauri/src/inventory.rs` (`gear_icons`, `gear_prices`, testes)

#### Scenario: Equipamento capturado com preço

- **WHEN** a aba Build tem o preço do equipamento capturado com o amuleto a 249 div, e o jogador não apertou F2 no amuleto
- **THEN** o slot do amuleto mostra o ícone com 249 e o ícone da Divine, sem busca nova

### Requirement: Só os ícones recebem cliques

A janela dos ícones SHALL aceitar cliques só enquanto o cursor está sobre um ícone; no resto MUST deixar os cliques passarem para o jogo. A página informa onde desenhou os ícones (`hud_icons_fit`, limitado e conferido). A janela MUST NOT ser ativada (`WS_EX_NOACTIVATE`): o jogo continua em primeiro plano.

Código: `src-tauri/src/hud.rs` (`hud_icons_fit`, `icon_hit`, `set_icons_clickable`, `IconHits`, testes), `src-tauri/src/inventory.rs` (`reconcile`), `src-tauri/capabilities/hud.json`

#### Scenario: Clique ao lado do ícone

- **WHEN** o jogador clica na mesma célula, fora do ícone
- **THEN** o clique chega ao jogo (pega o item)

### Requirement: Clique no ícone abre o resultado guardado

O clique num ícone SHALL abrir o overlay na tela do item com o item e o resultado guardados daquele F2, sem tirar o foco do jogo e sem rodar as ações do aperto. Ele MUST NOT fazer busca nova; buscar de novo só pelo botão da tela do item, no clique do jogador. No slot com preço do equipamento capturado, o clique SHALL abrir a aba Build.

Código: `inventory.rs` (`inventory_open`), `overlay.rs` (`show_without_focus`), `Hud.svelte`, `App.svelte`

#### Scenario: Clique no ícone de um frasco

- **WHEN** o jogador clica no ícone de um frasco lembrado com preço
- **THEN** o overlay abre na tela do item com esse frasco e o preço guardado, nenhuma busca vai ao trade e o jogo continua em primeiro plano

#### Scenario: O overlay só ganha o foco no clique dentro dele

- **WHEN** o overlay abriu pelo clique num ícone e o jogador volta a apertar teclas no jogo
- **THEN** as teclas vão ao jogo, os ícones continuam, e o overlay só recebe o foco se o jogador clicar dentro dele

### Requirement: Botão de fechar e área do painel por geometria

O X do painel SHALL ter geometria fixa em relação à grade (fim à direita do cabeçalho), movida pela calibração; a área do painel SHALL incluir o cabeçalho. Um clique SHALL ser classificado só por geometria: X, painel ou fora (fora da área cliente, nada).

Código: `crates/domain/src/inventory.rs` (`Grid::click_at`, testes)

#### Scenario: X em 1080p e 1440p

- **WHEN** o jogador clica no X no canto superior direito do painel num jogo em 1920×1080 ou 2560×1440
- **THEN** o clique é do botão de fechar

#### Scenario: Itens nunca são o X

- **WHEN** o jogador clica no centro de qualquer célula da grade ou slot de equipamento
- **THEN** o clique é do painel, nunca do X

#### Scenario: Calibração

- **WHEN** o jogador calibrou a grade para o seu tamanho de tela
- **THEN** o botão de fechar acompanha a grade calibrada
