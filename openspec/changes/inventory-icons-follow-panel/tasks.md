## 1. Domínio

- [x] 1.1 `domain::inventory::Panel`: estados fechado, aberto (com o cursor perto ou longe) e em segundo plano; sinais tecla, Esc, Enter (chat), primeiro plano e cursor; testes de cada sequência (tecla, tecla; tecla, Esc; Esc fechado; tecla, Enter, "b b" no chat, Enter, tecla; Esc no chat; chat esquecido; alt-tab; minimizar; cursor longe e de volta; fechamento não observado)
- [x] 1.2 `EquipSlot` e `Place`: geometria dos slots em células a partir da grade (medida no print 47), `slot_at`, `place_at`, `icons_area`, `panel_area`; calibração move e escala os slots; testes
- [x] 1.3 `remember` por lugar: o mesmo item equipado sai da célula antiga

## 2. App

- [x] 2.1 Hook: Enter para o chat, Esc; Espaço não observado (esquiva no PoE 2); modificador repassado; decisões no log sem a tecla
- [x] 2.2 Leitura do painel enquanto aberto: cursor e primeiro plano; ícones mostrados e escondidos em passo com o `Panel`; de volta depois do selo
- [x] 2.3 F2 em slot de equipamento lembrado; resultado (`priced`/`no_price`) guardado por F2; preço do equipamento capturado nos slots sem F2
- [x] 2.4 Ícones clicáveis: `hud_icons_fit`, janela clicável só sobre um ícone, `inventory_open` sem busca nova, aba Build para o equipamento capturado; ACL

## 3. Interface e docs

- [x] 3.1 `Hud.svelte`: ícones posicionados por área (célula ou slot), botões com dica; `App.svelte`: `stored` sem as ações do aperto, `open-build`
- [x] 3.2 Preview com os slots de equipamento; prints
- [x] 3.3 ADRs 0013 e 0014 (revisão: chat, sem Espaço, overlay sem foco), README, `docs/install.md`, `docs/launch-day.md`, `CLAUDE.md`
