## Why

Pedido do Denilson (pedido explícito, conta como aprovado pelo ADR 0008 do handbook): "seria legal conseguir abrir o overlay no guia do mapa. Agora se eu fecho a janela tenho que sair e voltar pro mapa. Também seria legal uma visão em que eu possa mover a janela e talvez até deixar um pouco mais vertical." E depois: "o log de to-dos no mapa também não atualiza em tempo real; só muda quando troco de mapa. Seria legal marcar os itens com ela aberta, conforme as tarefas forem cumpridas."

Hoje o ✕ esconde o guia da zona até a próxima zona, a pílula fica sempre no topo central, só existe o layout horizontal, e os highlights da pílula só mudam quando o jogador entra em outra área: uma linha do log dentro da zona não atualiza a pílula na tela, e nada no log marca um chefe como feito.

## What Changes

- **Reabrir:** um atalho global novo (`hotkeys.zone_guide`, padrão **F7**, configurável; F11 se F7 estiver ocupado) mostra o guia do lugar atual ou o esconde quando está na tela; o item **Guia da zona** do menu da bandeja e o botão **Mostrar no jogo** do cartão da aba Guia trazem o guia de volta. Fechar só esconde: o estado da zona continua na memória. Entrar numa zona nova continua mostrando o guia sozinho.
- **Mover:** o botão **Mover** destrava a janela; destravada, ela é arrastada (o ponteiro vai para Rust, que move a janela dentro da área do jogo) e o lugar fica salvo em `settings.json` (`guide_window`) relativo à área cliente do jogo (fração da largura e da altura), então vale em qualquer resolução, deslocamento de janela e escala. Travada, só os botões recebem clique; ela nunca toma o foco do jogo (janela não focável) e trava de novo quando some.
- **Vertical:** um botão alterna entre a pílula horizontal e um painel estreito e alto (300 px) com todos os highlights; cada layout tem o seu lugar salvo; destravado, o painel tem uma alça embaixo para mudar a altura (salva). Em Configurações: o layout e **Restaurar posição**.
- **Atualização ao vivo:** cada leitura do log que muda um highlight atualiza a pílula na tela na hora (mesmo id, sem medir de novo) e a aba Guia.
- **To-dos pelo log:** `log_watcher` passa a reconhecer falas de NPC e chefe (`<Nome>: <texto>`, só nomes com espaço ou vírgula, que um jogador não pode ter; chat tem prefixo de canal) e as outras mensagens de sistema (`: <texto>`), transitórias, nunca guardadas, registradas ou enviadas. Os dados (`campaign.json`) ganham `done_when` por highlight (`npc` + `says`, `system`, `level`); um to-do só é concluído quando a tarefa foi feita de verdade: a fala de derrota ou morte do chefe (`npc` + `says`, obrigatório), uma mensagem de sistema de recompensa ou um nível; a fala de abertura nunca conta. As falas de morte do 1.0 ainda não foram conferidas, então nenhum padrão de chefe vai nos dados agora: `docs/launch-day.md` lista os chefes para capturar a fala de morte no jogo.
- **Só clique ou linha ao vivo marcam** (bug do test27: ao entrar numa zona, até nova, tudo aparecia feito): o "feito" deduzido da rota, das zonas visitadas, da classe e do ✓ da zona some (substitui o requisito "Highlights feitos pelo log" da change `guide-full-highlights`); o histórico lido no início nunca marca; sem personagem confirmado nada é marcado nem salvo.
- **Marcar com um clique:** cada linha da pílula e do painel marca ou desmarca o highlight (`active_guide_tick`), como a aba Guia; a escolha do jogador vence o log.
- **Persistência por personagem:** marcas e conclusões ficam em `guide-marks.json` por personagem, atrás da interface `guide::active::MarkStore` com um id de personagem (`active_guide::character_id`), que os perfis de personagem podem substituir.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `active-guide`: reabrir, mover, layout vertical, atualização ao vivo, to-dos pelo log, clique na linha, persistência por personagem.
- `hotkeys`: atalho do guia da zona.
- `game-log`: falas de NPC e mensagens de sistema.

## Impact

- `crates/domain/src/guide_window.rs` (novo: layout, lugar relativo, clamp, arrasto, altura), `crates/hotkey/src/lib.rs` (`Action::ZoneGuide`), `crates/log_watcher/src/parse.rs` (`NpcLine`, `SystemLine`), `crates/guide/src/active/{mod,data,screen,tests}.rs` (`reopen`, `Pump::reopen`, `DoneWhen`, `complete`, `HighlightMarks`, `MarkStore`), `crates/guide/data/campaign.json` (`done_when`).
- `src-tauri/src/{hud,active_guide,settings,lib,hotkeys,telemetry,passives}.rs`, `permissions/overlay.toml`, `capabilities/hud.json`.
- `src/lib/{GuidePill,CampaignStep,SettingsPanel}.svelte`, `src/Hud.svelte`, `src/App.svelte`, `src/lib/{types,hud}.ts`, `src/lib/i18n/{names.ts,locales/*}`; preview e `npm run monkey` (3 telas do HUD).
- Inegociáveis: nada é enviado ao jogo (o atalho só mostra ou esconde uma janela nossa); nenhuma leitura nova de arquivo (os eventos novos vêm do mesmo leitor do `Client.txt`); falas e mensagens de sistema nunca são guardadas, registradas no log do app nem enviadas; só ids de highlight vão para o disco; a janela nunca toma o foco.
- Sem dependência nova.
