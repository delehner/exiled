## 1. Implementação

- [x] 1.1 `default_league` (liga em branco) sem adivinhar entre ligas atuais
- [x] 1.2 Descartar o preço do último check e o resultado da UI ao trocar a liga
- [x] 1.3 Craft sem fallback para outra liga; snapshot só da liga alvo
- [x] 1.4 Testes
- [x] 1.5 Lista de ligas do poe.ninja (`economyLeagues`) junto com a do poe2scout; fallback para o poe2scout
- [x] 1.6 Testes com o index-state real (recortado) e teste ao vivo ignorado
- [x] 1.7 Lista de ligas do site de trade (`data/leagues`) como fonte principal, poe.ninja e poe2scout como reserva; sem ligas passadas, SSF ou privadas
- [x] 1.8 Busca ao abrir o jogo, a cada 30 min com o jogo aberto e ao abrir Settings (mais de 5 min); última lista salva em `leagues.json`; log por fonte
- [x] 1.9 Seletor de liga com a lista inteira no lugar do `<datalist>` filtrado pelo valor atual
- [x] 1.10 Testes com a lista real do trade (recortada) e testes ao vivo ignorados (`live_trade_leagues`, `live_league_list`)
- [x] 1.11 Liga encerrada: volta para automática (`retire_ended_league`), lista do trade antes da primeira busca, "Invalid query" explicado, `settings.json` migrado (`save_ended`), aviso em Settings e "Liga atual (automática)" no seletor
- [x] 1.12 Testes: liga encerrada salva, liga no ar à mão, nenhuma busca para liga morta, liga que termina com o app aberto
