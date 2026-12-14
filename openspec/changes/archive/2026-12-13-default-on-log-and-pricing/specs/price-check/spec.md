## RENAMED Requirements

- FROM: `### Requirement: Trade API opcional e desligada por padrão`
- TO: `### Requirement: Trade API opcional e ligada por padrão`

## MODIFIED Requirements

### Requirement: Trade API opcional e ligada por padrão

Itens normais, mágicos, raros e únicos de equipamento SHALL ser precificados pela API de trade enquanto `trade_enabled` está ligado. O padrão é `true` desde o 1.0.2 (ADR 0016). Desligado em Ajustes › Privacidade, a checagem SHALL responder `trade_disabled` e nada MUST ser enviado ao trade.

Código: `src-tauri/src/lib.rs` (`price_event`, `TRADE_DISABLED`, `warm_up_trade`), `src-tauri/src/settings.rs` (`trade_enabled`), `src/App.svelte`

#### Scenario: Instalação nova

- **WHEN** o jogador aperta F2 sobre um anel raro numa instalação nova
- **THEN** o app faz uma busca e um fetch no trade, na liga selecionada, e mostra o preço

#### Scenario: Lista de stats

- **WHEN** o app inicia com o trade ligado, ou o jogador o liga
- **THEN** a lista de stats é baixada uma vez

#### Scenario: Raro com trade desligado

- **WHEN** o jogador desligou a opção de trade e checa um anel raro
- **THEN** o overlay oferece abrir as configurações, diz que itens raros, mágicos e normais usam o site de trade, que está desligado, e nenhuma requisição vai ao trade
