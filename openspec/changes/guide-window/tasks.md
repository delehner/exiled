## 1. Núcleo

- [x] 1.1 `domain::guide_window`: layout, lugar relativo ao jogo, `place`, `clamp`, `anchor_of`, `dragged`, `resized`, `panel_height`; testes de resolução, deslocamento, escala, borda e arquivo editado
- [x] 1.2 `hotkey::Action::ZoneGuide` (F7, alternativa F11); testes
- [x] 1.3 `ActiveGuide::reopen` e `Pump::reopen`; testes de ✕ e volta, zona marcada, categoria desligada, esconderijo e HUD ocupado
- [x] 1.4 `log_watcher`: `NpcLine` e `SystemLine` sem chat; testes
- [x] 1.5 `DoneWhen`, `ActiveGuide::complete`, `HighlightMarks`, `MarkStore`; testes de linha na mesma zona, outra zona, clique e persistência

## 2. App e interface

- [x] 2.1 `hud.rs`: lugar salvo, layout, `hud_guide_unlock`, `hud_guide_drag`, `hud_guide_layout`, `guide_window_reset`; `settings.json` `guide_window`
- [x] 2.2 `active_guide.rs`: atalho, bandeja, `active_guide_show`, pílula atualizada ao vivo, `guide-marks.json` por personagem
- [x] 2.3 `GuidePill.svelte`: painel vertical, Mover com arrasto e alça, linha clicável; Configurações; aba Guia; textos nos 7 idiomas
- [x] 2.4 Preview (`&layout=vertical&unlocked=1`) e `npm run monkey` com as telas do guia

## 3. Fechamento

- [ ] 3.1 No lançamento: capturar a fala de morte de cada chefe (`docs/launch-day.md`) e acrescentar o `done_when` com `says`
- [ ] 3.2 No jogo: F7, mover, painel vertical e marcação ao vivo (checklist em `docs/launch-day.md`)
