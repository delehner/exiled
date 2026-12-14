## MODIFIED Requirements

### Requirement: O atalho só seleciona o item por padrão

Num aperto manual do atalho de preço com as ações automáticas desligadas (padrão), o app SHALL só copiar o item (um Ctrl+C pelo guarda de entrada, ADR 0007), lê-lo e mostrar a tela do item. Nenhuma busca, consulta de preço ou escrita na Riqueza MUST acontecer por causa do aperto.

Código: `src-tauri/src/lib.rs` (`price_check`), `src-tauri/src/capture.rs` (`INPUT`), `src/App.svelte` (`onCheck`)

#### Scenario: Aperto com tudo desligado

- **WHEN** o jogador aperta F2 sobre um anel raro com as três ações desligadas
- **THEN** a tela do item mostra o anel e os botões, nenhuma requisição vai ao trade ou ao poe2scout e o evento `check` é só `parsed` com `pricing` falso

#### Scenario: Uma só tecla

- **WHEN** o jogador aperta F2 uma vez
- **THEN** exatamente um Ctrl+C é enviado ao jogo e nada mais

### Requirement: Tela do item com as ações

A tela do item SHALL mostrar o item lido (nome, base, nível, mods com tier) e as ações Filtros, Ver preço, Anúncios, Craftar e Comprar. Ver preço e Anúncios MUST agir só no clique ou, se ligadas, no aperto; as demais, só no clique. Craftar SHALL abrir a sub-tela de craft com o item como origem.

Código: `src/lib/ItemHub.svelte`, `src/lib/itemHub.svelte.ts`

#### Scenario: Ver preço no clique

- **WHEN** o jogador clica em "Ver preço" com o item só selecionado
- **THEN** uma consulta é feita (uma busca e um fetch para um raro) e o preço aparece

#### Scenario: Guia de craft

- **WHEN** o jogador clica em "Craftar" sobre um item raro
- **THEN** a sub-tela de craft abre com o item checado como origem, sem busca no trade

### Requirement: Cada ação automática é opt-in

As configurações SHALL ter, no grupo "Com F2" de Ajustes › Atalhos, três opções: ver o preço, mostrar os anúncios e atualizar a Riqueza. Todas MUST ser `false` por padrão, inclusive num `settings.json` antigo. Cada uma SHALL rodar só a sua ação no aperto e nenhuma MUST enviar entrada ao jogo. Nenhuma opção MUST levar o aperto para outra tela que não a visão do item: abrir o craft MUST NOT ser ação automática. Um `settings.json` antigo com `hotkey_open_craft` SHALL carregar normalmente, com o campo ignorado.

Código: `src-tauri/src/settings.rs` (`hotkey_*`), `src/lib/settings/Hotkeys.svelte`, `src/App.svelte` (`onCheck`)

#### Scenario: Instalação existente

- **WHEN** o `settings.json` não tem os campos novos
- **THEN** as três opções carregam desligadas

#### Scenario: Só o preço

- **WHEN** só "Ver o preço automaticamente" está ligada e o jogador aperta F2 sobre um raro
- **THEN** o app faz uma busca e um fetch e não abre anúncios, craft nem altera a Riqueza

#### Scenario: Anúncios e preço

- **WHEN** "Ver o preço" e "Mostrar os anúncios" estão ligadas
- **THEN** os anúncios aparecem depois do preço, reaproveitando a página já buscada, sem segunda busca

#### Scenario: Arquivo do 1.0 com o craft automático ligado

- **WHEN** o `settings.json` tem `"hotkey_open_craft": true` e o jogador aperta F2 sobre um raro
- **THEN** o arquivo carrega sem erro, o overlay mostra a visão do item na aba Preço (não o craft) e o campo não é gravado de volta no próximo salvamento

## ADDED Requirements

### Requirement: F2 sempre abre a visão geral do item

Todo aperto do F2 que lê um item SHALL abrir a visão do item na aba Preço e limpar o histórico de "Voltar", qualquer que seja o item, a tela aberta e as opções "Com F2". O aperto MUST NOT abrir o craft.

Código: `src/lib/routes.ts` (`routeForCheck`), `src/lib/nav.svelte.ts` (`showPriceCheck`), `src/App.svelte` (`onCheck`), `src/lib/ItemHub.svelte`

#### Scenario: F2 sobre um raro vindo do craft

- **WHEN** o jogador está na sub-tela de craft e aperta F2 sobre um anel raro
- **THEN** o overlay mostra a visão do anel na aba Preço, sem histórico de "Voltar", e a sub-tela de craft não abre

#### Scenario: Qualquer tipo de item

- **WHEN** o jogador aperta F2 sobre uma moeda, um único, uma gema ou um item normal ou mágico
- **THEN** o overlay mostra a visão do item na aba Preço

#### Scenario: Modo mini HUD

- **WHEN** o F2 abre o mini HUD e o jogador depois abre o overlay
- **THEN** o overlay está na visão do item, na aba Preço

### Requirement: Craft a um clique da visão do item

A visão do item SHALL ter o botão "Craftar" para itens normais, mágicos e raros, que abre a sub-tela de craft com o item como origem, sem busca no trade, com a aba Preço acesa e "Voltar" para a visão do item.

Código: `src/lib/ItemHub.svelte`, `src/lib/routes.ts` (`activeTab`)

#### Scenario: Craftar a um clique

- **WHEN** o jogador clica em "Craftar" na visão de um item raro selecionado pelo F2
- **THEN** a sub-tela de craft abre com o item como origem, a aba Preço continua acesa e "Voltar" retorna à visão do item
