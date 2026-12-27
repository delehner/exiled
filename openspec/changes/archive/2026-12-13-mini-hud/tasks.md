## 1. Backend

- [x] 1.1 `domain::GearTrend`/`GearVerdict` e `upgrades::gear_trend` (mesma regra de valor da comparação; item capturado ou do build; o slot com mais ganho), com testes
- [x] 1.2 Janela `hud` em `tauri.conf.json` (não focável, transparente, sempre no topo, oculta) e capability `hud` só com `core:event:default`
- [x] 1.3 `hud.rs`: posição perto do cursor no monitor dele (teste puro), toast, selo, preço em ex/div, timers de fade, `get_hud`, `hud_open`, `hud_hold`
- [x] 1.4 F6: toast no mini HUD no lugar de `overlay::show`
- [x] 1.5 F2: `f2_opens` (padrão mini), selo com o overlay oculto, poe2scout/poe.ninja no aperto para empilháveis, trade só com o preço automático; captura guiada sem mudança

## 2. Interface

- [x] 2.1 `Hud.svelte` (selo, spinner, toast, fade) e região `aria-live` no overlay
- [x] 2.2 "F2 abre" nas configurações com Hint; textos nos 7 idiomas
- [x] 2.3 Estados no preview (`?view=hud&hud=…`) e capturas em tamanho real

## 3. Ícones no inventário

- [x] 3.1 `domain::inventory`: layout da grade (16:9, 21:9, 4:3, calibração) e `remember`, com testes
- [x] 3.2 `hotkey::watch`: tecla do inventário → código virtual, com testes
- [x] 3.3 `inventory.rs`: itens lembrados por liga e personagem, hook passivo `WH_KEYBOARD_LL` ligado ao `lifecycle`, ícones e calibração no mini HUD, Limpar; ADR 0012
- [x] 3.4 Configurações "Ícones no inventário", tecla, Calibrar, Limpar nos 7 idiomas; estados `inventory` e `calibrate` no preview

- [x] 3.5 Revisão: `apply`/`exited` em série com `watched_key` testado; F2 só lembra com o inventário aberto; reset das teclas no `watch`; calibração não fica presa numa falha; ACL por janela (`build.rs`, `permissions/overlay.toml`, capabilities)
- [x] 3.6 Teste no Windows (tecla B, calibrado, ícones não apareciam): `domain::inventory::Panel` (só a visibilidade dos ícones, testada, com recuperação de um desvio em até 30 s); F2 na grade lembra mesmo com o inventário aberto pelo baú, sem mexer no estado; célula sem seta nem preço mostra um ponto; log `debug` por decisão da tecla (sem o nome da tecla, ADR 0012) e `info` por item lembrado e ícones mostrados; campo da tecla grava a tecla apertada (letras)
- [x] 3.7 Selo compacto (teste 15): pílula com o olho do exiled, a seta e o preço curto, sem nome, total na dica; olho pulsando no lugar do spinner; janela do tamanho exato do selo (`hud_fit`); fora da grade do inventário sob a célula (`outside_grid`, testes); ícones do inventário no mesmo estilo; "Clique para abrir no exiled" nos 7 idiomas; capturas antes/depois

## 4. Verificação

- [x] 4.1 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build && npm test`, `openspec validate --all --strict`
- [ ] 4.2 Conferir no Windows com o jogo (`docs/launch-day.md`, "Mini HUD"): foco, clique no selo, toasts, layout da grade em 1080p e calibração, a tecla I ainda abre o inventário
