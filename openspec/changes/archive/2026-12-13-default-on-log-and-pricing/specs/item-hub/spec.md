## RENAMED Requirements

- FROM: `### Requirement: O atalho só seleciona o item por padrão`
- TO: `### Requirement: O atalho seleciona o item e vê o preço por padrão`
- FROM: `### Requirement: Cada ação automática é opt-in`
- TO: `### Requirement: Ver o preço no aperto por padrão, as outras ações opt-in`

## MODIFIED Requirements

### Requirement: O atalho seleciona o item e vê o preço por padrão

Num aperto manual do atalho de preço, o app SHALL copiar o item (um Ctrl+C pelo guarda de entrada, ADR 0007), lê-lo e mostrar a tela do item. Com "Ver o preço automaticamente" ligada (padrão desde o 1.0.2, ADR 0016), o app SHALL também buscar o preço de qualquer tipo de item, sem outro clique:

- currency e únicos pelo poe2scout ou pelo poe.ninja;
- equipamento normal, mágico, raro e único com uma busca e um fetch no trade, se "Precificar raros pelo site de trade" está ligada (também padrão).

Desligada em Ajustes, que é o único jeito de parar, nenhuma busca nem consulta de preço MUST acontecer por causa do aperto.

Código: `src-tauri/src/lib.rs` (`price_check`, `spawn_price`), `src-tauri/src/capture.rs` (`INPUT`), `src/App.svelte` (`onCheck`)

#### Scenario: Aperto numa instalação nova

- **WHEN** o jogador aperta F2 sobre um anel raro numa instalação nova
- **THEN** a tela do item (ou o selo) mostra o anel e o preço do trade, de uma busca e um fetch, sem outro clique

#### Scenario: Aperto com tudo desligado

- **WHEN** o jogador desligou "Ver o preço automaticamente" (e as outras ações do aperto) e aperta F2 sobre um anel raro
- **THEN** a tela do item mostra o anel e os botões, nenhuma requisição vai ao trade ou ao poe2scout e o evento `check` é só `parsed` com `pricing` falso

#### Scenario: Uma só tecla

- **WHEN** o jogador aperta F2 uma vez
- **THEN** exatamente um Ctrl+C é enviado ao jogo e nada mais

### Requirement: Ver o preço no aperto por padrão, as outras ações opt-in

As configurações SHALL ter, no grupo "Com F2" de Ajustes › Atalhos, três opções: ver o preço, mostrar os anúncios e atualizar a Riqueza. Ver o preço MUST ser `true` por padrão. Num `settings.json` de antes do 1.0.2, ela é ligada uma vez (migração dos padrões). As outras duas MUST ser `false` por padrão.

Cada opção SHALL rodar só a sua ação no aperto, e nenhuma MUST enviar entrada ao jogo. Nenhuma opção MUST levar o aperto para outra tela que não a visão do item, e abrir o craft MUST NOT ser ação automática. Um `settings.json` antigo com `hotkey_open_craft` SHALL carregar normalmente, com o campo ignorado.

Código: `src-tauri/src/settings.rs` (`hotkey_*`, `migrate_defaults`), `src/lib/settings/Hotkeys.svelte`, `src/App.svelte` (`onCheck`)

#### Scenario: Instalação existente

- **WHEN** o `settings.json` é de antes do 1.0.2 e não tem os campos novos
- **THEN** ver o preço carrega ligada, e anúncios e Riqueza carregam desligadas

#### Scenario: Só o preço

- **WHEN** só "Ver o preço automaticamente" está ligada e o jogador aperta F2 sobre um raro
- **THEN** o app faz uma busca e um fetch e não abre anúncios, craft nem altera a Riqueza

#### Scenario: Anúncios e preço

- **WHEN** "Ver o preço" e "Mostrar os anúncios" estão ligadas
- **THEN** os anúncios aparecem depois do preço, reaproveitando a página já buscada, sem segunda busca

#### Scenario: Arquivo do 1.0 com o craft automático ligado

- **WHEN** o `settings.json` tem `"hotkey_open_craft": true` e o jogador aperta F2 sobre um raro
- **THEN** o arquivo carrega sem erro, o overlay mostra a visão do item na aba Preço (não o craft) e o campo não é gravado de volta no próximo salvamento
