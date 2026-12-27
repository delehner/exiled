## Why

O Denilson pediu (2026-12-01) que as ações rápidas parem de abrir o overlay inteiro: "Não precisa tudo abrir o overlay completo". Hoje o F6 (busca no vendedor) abre o overlay só para mostrar um toast, e o F2 ("Selecionar item") abre o overlay inteiro mesmo quando o jogador só quer saber se o item serve e quanto vale. Pedida explicitamente por ele e aprovada para o 1.0, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- **Mini HUD:** uma segunda janela do Tauri (`hud`), pequena, transparente, sempre no topo, não focável (nunca tira o foco do jogo) e que deixa os cliques passarem, menos sobre o próprio selo. Fica no mesmo processo do overlay, perto do cursor, no monitor do cursor (o do jogo). Capability própria só com `core:event:default`.
- **F6 sem o overlay:** o resultado do aperto vira um toast de 2–3 s no mini HUD ("Busca aplicada"; "O jogo não está em foco"; sem build; sem termos; falha; outro atalho em andamento). As teclas enviadas ao jogo não mudam (ADR 0010).
- **F2 em modo mini (padrão):** com o overlay oculto, o aperto mostra um selo compacto em forma de pílula (~24 px de altura) perto do cursor: o olho do exiled (o ícone do app, que indica que dá para abrir o item), a seta de equipamento (↑ melhor, = igual, ↓ pior que o item do slot: o capturado, ou o do build) e o preço curto em Exalted ou Divine com o ícone da moeda (empilháveis: só o unitário). Sem o nome do item; nome, veredito, preço completo com a fonte e total da pilha ficam na dica e no `aria-label`. Sobre a grade do inventário, o selo fica logo fora dela, sob a coluna da célula, sem cobrir o item nem as vizinhas; a janela tem exatamente o tamanho do selo. Pedido do Denilson no teste 15 ("ficou muito grande e sobrepõe os demais itens"). Some em ~4 s ou no próximo F2; enquanto o preço carrega, o olho pulsa. Clicar no selo, ou apertar o atalho de mostrar/ocultar (F3), abre o overlay nesse item, como o F2 fazia.
- **Configuração "F2 abre":** Selo mini (padrão) / Overlay completo (`f2_opens` em `settings.json`; arquivo antigo ou valor desconhecido = selo mini), com Hint, nos 7 idiomas.
- **Preço no modo mini:** moedas e outros empilháveis são precificados no aperto pelo poe2scout/poe.ninja (sem trade); raros, mágicos, normais e únicos só mostram preço com "Ver o preço automaticamente" ligado (a busca no trade continua opt-in). A liga é a do pricer (configuração **Liga**).
- A captura guiada de equipamento continua abrindo o overlay. Com o overlay já aberto, o F2 continua atualizando o overlay.
- Acessibilidade: o selo tem rótulo com o resumo; o overlay guarda o mesmo resumo numa região `aria-live` e o anuncia quando é aberto.
- **Ícones no inventário** (parte C, aprovada por ele para o 1.0, no modelo do poe2mt, que registra os itens conforme o jogador os copia e nunca automatiza entrada): cada F2 com o cursor sobre a grade 12×5 lembra o item na célula (o inventário aberto pela tecla, pelo baú ou por um vendedor; a tecla do inventário só alterna a visibilidade dos ícones) (posição do cursor + área cliente do jogo + layout puro e testado, ou calibração de dois cliques por tamanho de janela). Ao apertar a tecla do inventário (padrão `I`, configurável), observada por um hook de teclado passivo que nunca a bloqueia ([ADR 0012](../../../docs/adr/0012-passive-inventory-key.md)), o mini HUD mostra ↑ = ↓ e um preço curto em cada célula lembrada, na mesma pílula compacta do selo, menor (só o hud chama seus comandos: lista de comandos do app em `build.rs` e permissões por janela); somem na tecla de novo, com Esc ou em 30 s. Um F2 numa célula substitui a entrada; as entradas ficam na memória por liga e personagem e são esquecidas quando o jogo fecha ou em "Limpar". Configuração "Ícones no inventário", ligada por padrão.
- O mini HUD e o hook seguem o ciclo de vida do jogo (`lifecycle`): só com o Path of Exile 2 rodando.

## Capabilities

### New Capabilities

- `mini-hud`: a janela do mini HUD, o toast do F6, o selo do F2, a configuração "F2 abre" e os ícones no inventário.

### Modified Capabilities

- `price-check`: "Texto que não é item" e "Overlay aparece sem roubar o foco" passam a valer também para o selo mini (o overlay fica oculto).
- `vendor-helper` e `overlay-shell`: o toast do F6 sai do overlay para o mini HUD (substitui os cenários da change `vendor-search-hotkey`).

## Impact

- `src-tauri/src/hud.rs` (novo), `src-tauri/src/lib.rs` (`price_check`, `spawn_price`, `setup`, comandos), `src-tauri/src/overlay.rs` (`show` esconde o HUD), `src-tauri/src/vendor_hotkey.rs`, `src-tauri/src/settings.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/hud.json`; `crates/domain` (`GearTrend`, `GearVerdict`), `crates/upgrades` (`trend.rs`); `src/Hud.svelte`, `src/main.ts`, `src/App.svelte`, `src/lib/hud.ts`, `src/lib/SettingsPanel.svelte`, `src/lib/types.ts`, `src/lib/domain.ts`, 7 catálogos; `design/preview`; `README.md`, `CLAUDE.md`, `docs/install.md`, `docs/launch-day.md`. Parte C: `src-tauri/src/inventory.rs` (novo), `crates/domain/src/inventory.rs` (novo), `crates/hotkey/src/watch.rs` (novo), `src-tauri/src/lifecycle.rs`, features `Win32_Graphics_Gdi` e `Win32_System_LibraryLoader` do `windows-sys` (já dependência), `docs/adr/0012-passive-inventory-key.md`.
- Política: continua exatamente um Ctrl+C por aperto do F2 e as teclas do ADR 0010 no F6; nenhuma entrada nova, nenhum hover ou varredura do inventário, nenhuma leitura de tela ou clipboard nova. O selo só mostra o que o aperto já leu. A única novidade é observar (nunca tomar nem enviar) a tecla do inventário e o Esc, documentada no ADR 0012. O Ctrl+C feito pelo próprio jogador não é observado: o app não vê a área de transferência fora do F2.
- Sem dependência nova.
- Ordem de arquivamento: depois de `vendor-helper` e `vendor-search-hotkey` (o delta `vendor-helper` modifica uma spec que só existe depois deles).
- Substitui os cenários de toast da change `vendor-search-hotkey` (deltas `vendor-helper` e `overlay-shell`) e, no modo mini, o "nenhuma consulta de preço" da change `item-hub` para moedas e empilháveis.
