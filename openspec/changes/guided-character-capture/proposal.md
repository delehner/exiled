## Why

Pedido do Denilson: carregar os itens atuais do personagem sem depender da API da GGG. O app não pode ler a memória nem a tela do jogo, e não sabe quando o painel do personagem é aberto. O que ele pode fazer, dentro dos inegociáveis, é guiar o jogador: abrir o painel (C), passar o mouse sobre cada slot e apertar a hotkey de price check, que já envia um único Ctrl+C por aperto manual (ADR 0007). Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Novo modo "Capturar equipamento" na view Build: percorre Arma 1, Arma 2/off-hand, elmo, armadura, luvas, botas, cinto, amuleto, anéis 1 e 2, frascos e talismãs. Cada aperto da hotkey de price check (o mesmo Ctrl+C único de sempre) entrega o item ao slot esperado em vez de abrir a view do item.
- A classe do item é validada contra o slot; se não servir, o jogador confirma ou tenta de novo. Dá para pular, voltar e refazer um slot.
- Ao salvar, o equipamento vale para o personagem (nome e classe do log; quando o log não o nomeia, o jogador escolhe um salvo ou digita o nome, só neste computador) em `gear.json`, e passa a ser o equipamento atual das views Build, Upgrades e Craft: os itens capturados substituem os da build importada nos mesmos slots.
- A view Build mostra a idade de cada slot capturado ("há 3 dias") e deixa recapturar um slot clicando nele. A interface diz que o app NÃO detecta a abertura do painel e por isso nada se atualiza sozinho.
- A árvore de passivas não pode ser lida do jogo: o fluxo oferece, como última etapa, a importação já existente (código do Path of Building). Sem importação nova; links (pobb.in, poe.ninja) continuam sem ser abertos.
- Decisões de campanha: pesquisa só de leitura no `Client.txt`; o log traz as falas de NPC (`<NPC>: <fala>`), mas nenhuma linha de escolha ou recompensa de missão, então nada foi construído (ver design).

## Capabilities

### New Capabilities

- `gear-capture`: captura guiada do equipamento por personagem.

### Modified Capabilities

- `build-import`: os itens capturados do personagem ativo ficam sobre a build importada.

## Impact

- `crates/domain` (`capture.rs`), `crates/build` (`overlay.rs`), `crates/item_parser` (`Deserialize` nos tipos do item, para guardar itens em `gear.json`), `src-tauri` (`gear.rs`, `builds.rs`, `lib.rs`, `game_log.rs`, `upgrades.rs`), `src/` (`CapturePanel.svelte`, `SlotGrid.svelte`, `BuildPanel.svelte`, `BuildCostPanel.svelte`, `gear.svelte.ts`), 7 catálogos de i18n.
- Inegociáveis: nenhum input novo ao jogo (um Ctrl+C por aperto manual, como no price check), nenhuma leitura de memória ou tela, `Client.txt` só lido. `gear.json` fica na máquina; o nome do personagem nunca vai ao provedor de IA nem à telemetria. Sem dependência nova.
