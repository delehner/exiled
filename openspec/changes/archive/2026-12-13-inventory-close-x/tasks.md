## 1. Domínio

- [x] 1.1 `Grid::close_button_area` e `Grid::click_at` (`ClickSpot`: botão de fechar, painel, fora; nada fora da área cliente); `panel_area` inclui o cabeçalho; testes em 1080p, 1440p, 21:9, 5:4, janela deslocada e com calibração; todo centro de célula e de slot é painel
- [x] 1.2 `Panel`: sinais `Space` (letra no chat), `Click` e `ZoneChange`; `watches_clicks`; testes de cada caminho de fechamento

## 2. App

- [x] 2.1 Hook de mouse `WH_MOUSE_LL` passivo, só com o painel aberto e o jogo em primeiro plano, na thread do hook de teclado; só a posição do clique esquerdo real
- [x] 2.2 Espaço repassado pelo hook de teclado só com o painel aberto; `on_click` ignora janelas do exiled e a calibração
- [x] 2.3 Troca de zona do log (`ZoneEntered`, `CharacterSelect`) fecha o painel

## 3. Docs

- [x] 3.1 ADR 0015, `CLAUDE.md`, `README.md`, `docs/install.md`, `docs/launch-day.md`
