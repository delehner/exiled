## 1. App

- [x] 1.1 `hud::Surface` (uma janela por vista) e `hud::Views` (uma vista por janela); temporizador, orçamento de movimentos e estado por janela; testes de que cada janela abre e fecha sozinha
- [x] 1.2 Guia e pergunta sem recusa por outra vista; ícones sem esperar o HUD livre; overlay sem esconder o HUD; clique no selo esconde só o selo
- [x] 1.3 Minimizar, restaurar e fechar o jogo valem para todas as janelas do HUD
- [x] 1.4 `tauri.conf.json` e `capabilities/hud.json` com as janelas `hud-toast`, `hud-icons`, `hud-guide` e `hud-pick`
- [x] 1.5 Uma pílula por item: o ícone do item do selo do F2 na tela espera o selo sumir (`domain::inventory::drawn`, `hud::badge_id`, `inventory::redraw`)
- [x] 1.6 O overlay aberto esconde o selo, o guia e a pergunta (regra do 1.0.1, `domain::hud_windows`, `hud::overlay_opened`); o guia e a pergunta esperam o overlay fechar; "ver no guia" esconde a pílula
- [x] 1.7 Trocar a tecla deixa o painel desconhecido até uma prova; o F2 salva equipamento só com o painel aberto ou provado aberto por ele (`domain::inventory::gear_place`, R-INV-012)

## 2. Página

- [x] 2.1 `main.ts` monta o HUD em toda janela `hud*`; `Hud.svelte` desenha só os eventos `hud` e `hud-fade` da própria janela

## 3. Docs

- [x] 3.1 CHANGELOG (1.0.2, Fixed)
