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

## 3. Verificação

- [x] 3.1 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build && npm test`, `openspec validate --all --strict`
- [ ] 3.2 Conferir no Windows com o jogo: o selo não tira o foco, o clique abre o overlay, os toasts deixam o clique passar, posição em monitor com escala diferente
