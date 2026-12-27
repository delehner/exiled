## Why

No teste do pacote 1.0.2, o Denilson pediu duas mudanças de padrão:

- Todo F2 sobre um item SHALL buscar o preço sozinho, para qualquer tipo de item (currency, únicos, equipamento, raros), sem outro clique. Até o 1.0.1 isso pedia ligar duas opções: "Ver o preço automaticamente" (`hotkey_check_price`) e "Precificar raros pelo site de trade" (`trade_enabled`).
- "Ler o log do jogo" (`log_enabled`) fica ligado por padrão.

Ele pediu explicitamente, então a change conta como aprovada (ADR 0008 do handbook).

O `settings.json` grava todos os campos, então um arquivo de antes do 1.0.2 não distingue "nunca escolheu" de "desligou". Por isso há uma migração única.

## What Changes

- **Instalação nova:** `log_enabled`, `hotkey_check_price` e `trade_enabled` vêm ligados.
- **Atualização:** o arquivo ganha `defaults_version` (ausente = 0). Um arquivo abaixo da versão 1 tem essas três opções ligadas uma vez ao carregar e é regravado na hora com a versão 1. Nenhum outro campo muda (tecla do inventário, atalhos, etc.). Depois disso, vale a escolha do jogador, e todo salvamento pela UI grava a versão atual.
- **Continuam opcionais:** cada uma desliga em Ajustes, e o texto diz que vem ligada.
- **Regras mantidas:** uma busca e um fetch por aperto, limites e espera do site de trade, liga selecionada, sem servidor de preços, sem cookie ou credencial, um Ctrl+C por aperto, nenhuma entrada simulada. O log continua só leitura e nunca copiado; só o nome do personagem do próprio jogador fica na máquina; nenhum chat nem nome de outro jogador é registrado ou guardado.
- **ADR 0016** substitui o ponto "desligada por padrão" do ADR 0002.

## Capabilities

### Modified Capabilities

- `price-check`: trade API ligada por padrão.
- `game-log`: leitura ligada por padrão.
- `item-hub` (da change `f2-item-overview`, ainda aberta): o F2 vê o preço por padrão.
- `overlay-shell`: migração única dos padrões do 1.0.2.
- `build-cost`: o trade vem ligado, e "só únicos" vale quando o jogador o desliga (delta acrescentado no arquivamento, 2026-12-13).
- `item-kinds`: ver o preço no aperto vem ligado para qualquer tipo (delta acrescentado no arquivamento, 2026-12-13).

## Impact

- `src-tauri/src/settings.rs` (`DEFAULTS_VERSION`, `defaults_version`, `migrate_defaults`, `load`, testes).
- `src/lib/types.ts` (`DEFAULT_SETTINGS`) e os textos de Ajustes nos 7 idiomas.
- `README.md`, `docs/install.md`, `CLAUDE.md`, `docs/adr/0016-game-log-and-price-check-on-by-default.md` e `CHANGELOG.md`.
- Guias do site (exiled-site), num PR separado.
