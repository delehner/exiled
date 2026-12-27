## 1. Domínio

- [x] 1.1 `press_place` com a calibração do tamanho ou o layout padrão; testes (2560x1440 e 1920x1080 sem calibração, calibração de outro tamanho, jogo fora de foco)
- [x] 1.2 `ProfileStore::last_active` e `save_target`; `save_pressed` no ativo, senão no último ativo, senão no único perfil, sem ativar ninguém; testes (log em dúvida, perfil único, ambíguo, perfil esquecido)
- [x] 1.3 Aperto no vão entre slots vai para o slot vizinho em que o item cabe (`Grid::place_for`, `SNAP`); testes com os apertos reais em 2560x1440

## 2. App

- [x] 2.1 `domain::capture::Waiting` (preço, 10 min, slot salvo de novo; testes); `Gear::save_waiting` na escolha, na prova do log e no fim da captura; aviso de jogo fora de foco na captura guiada e em "Usar como meu item atual"; texto "espera o personagem" nos 7 idiomas
- [x] 2.2 Teste de que a migração do 1.0.2 e a mesclagem dos salvamentos mantêm a calibração e todo campo do jogador

## 3. Docs

- [x] 3.1 CLAUDE.md e CHANGELOG (1.0.2, Fixed)
