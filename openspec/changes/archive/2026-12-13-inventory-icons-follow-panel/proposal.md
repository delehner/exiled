## Why

No teste 20 o Denilson reportou três problemas dos ícones do inventário, com prints (45–47, 52):

- "agora fica flutuando, as vezes quando eu FECHO O INVENTARIO ELE FICA ALI FLUTUANDO TAMBEM!!": o ícone continua sobre o mundo do jogo depois que ele fecha o inventário. A tecla só alternava a visibilidade dos ícones, e só Esc e um timer de 30 s os escondiam; fechar com Espaço ("fechar todos os painéis"), com outro painel ou com alt-tab deixava o ícone flutuando e o estado fora de passo.
- "o que realmente importa, que é o que está equipado no usuário, nunca APARECE": o F2 sobre um item equipado (armas, elmo, corpo, amuleto, anéis, luvas, cinto, botas, frascos) não era lembrado, porque só a grade 12×5 tinha geometria.
- "não poder clicar no ícone do exiled novamente é péssimo... dá um jeito de arrumar isso": o ícone deixava os cliques passarem; clicar nele deve abrir o resultado guardado daquele item no overlay, como apertar F2 nele de novo.

Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- **O ícone segue o painel** (`domain::inventory::Panel`, máquina de estados pura e testada): a tecla do inventário apertada sozinha (sem Ctrl, Alt, Shift ou Windows) abre um painel fechado e fecha um aberto, menos enquanto uma linha do chat é digitada (Enter abre e envia o chat, Esc o fecha); Esc fora do chat sempre fecha; o jogo sair do primeiro plano (alt-tab, minimizar) esconde os ícones na hora e a volta os mostra de novo (o jogo mantém o inventário aberto); o cursor longe do painel por 4 s esconde os ícones até ele voltar. O timer de 30 s sai. O F2 nunca muda o estado.
- **O hook observa também o Enter** (o chat), passivo como o Esc, e repassa junto se havia modificador; o Espaço não é observado: no Path of Exile 2 ele é a esquiva, não "fechar todos os painéis" (ADR 0014, que substitui o 0013 depois da revisão). Enquanto o painel está aberto, uma leitura (`GetCursorPos` a cada 50 ms; janela em primeiro plano e área cliente a cada 250 ms; com os ícones escondidos, só o primeiro plano e o cursor a cada 250 ms) aplica as regras do cursor e do primeiro plano. Nada é lido da tela; nada é enviado ao jogo.
- **Itens equipados:** o F2 sobre um slot de equipamento lembra o item nesse slot. A geometria dos slots (elmo, armas I/II, corpo, amuleto, anéis, luvas, cinto, botas, frascos, amuletos de carga) é fixa em relação à grade e usa a mesma calibração. Slots equipados sem F2 mostram o preço do equipamento capturado da aba Build, quando ela tem um. Os ícones dos slots aparecem junto com os da grade.
- **Ícones clicáveis:** a janela sobre o painel deixa passar todo clique, menos sobre os ícones: a página informa onde os desenhou (`hud_icons_fit`) e a leitura do cursor faz a janela aceitar cliques só sobre um ícone. A janela não é focável (`WS_EX_NOACTIVATE`): o jogo continua em primeiro plano. O clique (`inventory_open`) abre no overlay o item e o resultado guardados daquele F2, sem tirar o foco do jogo (o overlay aparece sem ser ativado, `overlay::show_without_focus`, também no clique do selo e nos atalhos) e sem busca nova (o "Ver preço" da tela do item busca de novo só no clique do jogador); no slot com preço do equipamento capturado, abre a aba Build.
- Os ícones voltam depois que o selo do F2 some, enquanto o painel está aberto; um aviso do guia ativo espera atrás deles.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `mini-hud` (da change `mini-hud`, ainda aberta): itens lembrados também nos slots de equipamento; tecla e fechamento do painel; ícones clicáveis; log das decisões.

## Impact

- `crates/domain/src/inventory.rs` (`EquipSlot`, `Place`, `Area`, `Panel`, `Signal`, `Change`), `crates/hotkey/src/watch.rs` (`VK_SPACE`).
- `src-tauri/src/inventory.rs` (hook, leitura do painel, `inventory_open`, preços do equipamento capturado), `src-tauri/src/hud.rs` (`View::Inventory` com `Icon`, `hud_icons_fit`, teste de clique), `src-tauri/src/lib.rs` (`CheckEvent::Parsed.stored`, resultado guardado), `src-tauri/permissions/overlay.toml`, `src-tauri/capabilities/hud.json`.
- `src/Hud.svelte`, `src/App.svelte` (`stored`, `open-build`), `src/lib/hud.ts`, `src/lib/types.ts`, `design/preview`.
- `docs/adr/0013-inventory-icons-follow-the-panel.md` e `docs/adr/0014-inventory-icons-chat-not-space.md` (novos; o 0014 substitui o 0013), `src-tauri/src/overlay.rs` (`show_without_focus`), `src-tauri/src/lifecycle.rs`, `src-tauri/src/builds.rs` (`with_gear_cost`), `README.md`, `docs/install.md`, `docs/launch-day.md`, `CLAUDE.md`.
