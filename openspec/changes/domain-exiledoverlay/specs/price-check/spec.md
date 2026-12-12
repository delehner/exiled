## MODIFIED Requirements

### Requirement: Uma busca e um fetch por ação, sem credenciais

Cada checagem de raro ou clique em "Search again" SHALL fazer no máximo uma busca e um fetch (até 10 anúncios), sem retentativa. O cliente MUST NOT usar cookies, `POESESSID` ou conta, e SHALL usar o User-Agent `exiled/<versão> (+https://exiledoverlay.com)`. HTTP 401 SHALL virar `LoginRequired`, sem contorno.

Código: `crates/pricing/src/trade/mod.rs` (`TradeSource::new`, `quote_inner`, `check_status`), `crates/pricing/src/lib.rs` (`Config::default`, `RareOptions`)

#### Scenario: Trade pede login

- **WHEN** a busca recebe HTTP 401
- **THEN** a checagem mostra que a API de trade pede login e que o exiled nunca faz login, sem tentar de novo
