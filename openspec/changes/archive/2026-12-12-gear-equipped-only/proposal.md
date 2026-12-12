> **Substituída em parte pela change `character-profiles`** (perfil por personagem e liga em `profiles.json`, sem build "sem personagem", sem oferta automática de builds salvas, estado neutro sem perfil confirmado). Onde esta change contradiz aquela, vale aquela.

## Why

No teste 25 o Denilson relatou: "continua salvando os preços dos itens no inventário, mas a ideia é salvar só os itens equipados!". O equipamento capturado (`gear.json`, Wealth, slots do Build) aceitava qualquer item copiado: a captura guiada guardava o item de qualquer aperto do F2 no slot esperado, só checando a classe, e "Usar como meu item atual" guardava o último item verificado, com o preço dele, viesse da bolsa, do baú ou do vendedor. Nada sabia onde o cursor estava.

Ele pediu ainda, explicitamente: (1) que o F2 sobre um item equipado (inventário aberto) o salve sozinho no equipamento do personagem ativo, com o preço, sem clique extra; (2) uma tecla para mostrar ou esconder o valor dos itens equipados. Pedidas por ele, as três partes contam como aprovadas (ADR 0008 do handbook).

## What Changes

- **Só item equipado vira equipamento.** No aperto do F2 (o mesmo do único Ctrl+C), o cursor é lido passivamente (`GetCursorPos`) junto com a área cliente do jogo e mapeado pela geometria calibrada do inventário (`domain::inventory::press_place`): sobre um slot do equipamento = equipado naquele slot; na grade da bolsa ou em outro lugar = não equipado (é precificado, nunca salvo); sem calibração para aquele tamanho de janela, ou sem o jogo em primeiro plano = desconhecido (nada salvo). O layout padrão é estimativa e nunca decide que um item está equipado.
- **Captura guiada:** um aperto só é guardado no slot esperado se foi sobre aquele slot do equipamento (um slot de troca de arma aceita o lugar da arma); senão a captura espera no mesmo slot e diz por quê ("aperte sobre este slot" ou "calibre o inventário").
- **F2 sobre um slot do equipamento salva sozinho** o item naquele slot do personagem ATIVO (`gear.json`, por personagem), substituindo o anterior, e o preço do aperto vai para o item quando chega. A view do item mostra "Salvo em <slot>". Sem personagem ativo nada é salvo e a view diz para escolher um. Item da bolsa e geometria desconhecida continuam sem salvar.
- **"Usar como meu item atual"** só aceita o último item se ele foi apertado sobre aquele slot do equipamento.
- **Entradas antigas:** o `gear.json` não guarda onde o item estava, então itens da bolsa salvos antes não se distinguem dos equipados e ficam. Cada slot capturado tem um controle para removê-lo ("Remover?" ✓ ✕) quando não há build importada; com build, "Restaurar do PoB" faz o mesmo.
- **Tecla de valores do equipamento** (nova ação `gear_values`, padrão **F10**, configurável em Configurações como os outros atalhos; `null` desliga): alterna os ícones de valor sobre os slots do equipamento no inventário (os da bolsa continuam), guarda o estado em `settings.json` (`show_gear_values`, ligado por padrão, só a tecla o muda) e mostra um aviso curto no mini HUD ("Valores: on/off"). Registrada pelo mesmo mecanismo dos outros atalhos globais; nada é enviado ao jogo. Se outro atalho já usa F10, ela vai para F11 ou F7.

- **Teste 26, ícones e selo** (pedidos dele, aprovados): o ícone de um item da bolsa dura só o resultado do próprio F2 (some no próximo F2, quando o selo apaga ou a overlay é escondida, ou quando o inventário fecha); os dos slots equipados ficam. O selo do F2 fica no cursor lido no aperto, logo abaixo e à direita, dentro da janela do jogo. Causa do selo longe: na grade da bolsa ele era posto de propósito fora da grade (`outside_grid`, abaixo ou acima dela, centrado na coluna), e a posição do cursor era lida de novo depois da espera do clipboard; DPI não era o problema (cursor, monitor e janela já em pixels físicos).

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `gear-capture` (da change `guided-character-capture`, ainda aberta): só item apertado sobre o slot do equipamento é guardado; F2 sobre um slot equipado salva sozinho no personagem ativo.
- `hotkeys`: novo atalho de valores do equipamento.
- `mini-hud`: ícone da bolsa só pelo resultado do F2; selo do F2 no cursor.

## Impact

- `crates/domain/src/inventory.rs` (`PressPlace`, `press_place`, `icon_shows`), `crates/domain/src/capture.rs` (`route_press` com o lugar, `Offer::NotEquipped`, `equipped_in`, `NotEquipped`, `GearStore::save_pressed`, `set_price_of`, `SaveSkip`), `crates/hotkey/src/lib.rs` (`Action::GearValues`, `Hotkeys::gear_values`).
- `src-tauri/src/lib.rs` (`price_check`, `LastCheck::place`, `CheckEvent::Parsed::gear`, `spawn_price`), `src-tauri/src/gear.rs` (`route`, `save_pressed`, `price_pressed`, `GearNote`), `src-tauri/src/inventory.rs` (`press_spot` sem depender dos ícones, `press_place`, `on_gear_values_hotkey`, filtro dos ícones), `src-tauri/src/targets.rs` (`use_as_current`), `src-tauri/src/settings.rs` (`show_gear_values`), `src-tauri/src/hud.rs` (`Toast::ValuesOn/ValuesOff`), `src-tauri/src/telemetry.rs` (a nova tecla não é contada).
- UI: `ItemHub.svelte`, `CapturePanel.svelte`, `KindActions.svelte`, `BuildCostPanel.svelte`, `Hud.svelte`, `App.svelte`, `gear.svelte.ts`, `types.ts`, `hud.ts`, `names.ts`, 7 catálogos.
- Inegociáveis: nenhuma entrada nova ao jogo (o mesmo Ctrl+C por aperto manual), nenhuma leitura de tela ou memória; o cursor é lido só no aperto do jogador (`GetCursorPos`), como os ícones do inventário já faziam. Nomes de outros jogadores nunca são guardados (só o personagem ativo). Sem dependência nova.
- Limitações aceitas: sem calibração a captura guiada e o salvamento automático não funcionam (conservador de propósito); as armas mostradas são o conjunto ativo e vão para "Weapon 1"/"Weapon 2" (o exiled não sabe se é I ou II); com "Copiar o item por mim" desligado, vale a posição do cursor no aperto do F2.
