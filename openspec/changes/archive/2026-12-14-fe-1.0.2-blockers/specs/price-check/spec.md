## MODIFIED Requirements

### Requirement: Limite de requisições do nosso lado

Antes de cada busca, o app SHALL reservar busca e fetch juntos no limitador alimentado pelos cabeçalhos `X-Rate-Limit-*` e `Retry-After`; sem vaga, nada MUST ser enviado. A checagem de um item SHALL esperar a vez numa fila, em ordem, até 60 s, dizendo quanto falta (`trade-wait`); acima disso SHALL recusar com `RateLimited { wait_secs }`. Um 429 sem `Retry-After` SHALL bloquear por 60 s.

Código: `crates/pricing/src/trade/rate_limit.rs`, `crates/pricing/src/lib.rs` (`queued`)

#### Scenario: Teclas rápidas demais

- **WHEN** o jogador checa raros mais rápido do que a regra anunciada pelo servidor permite
- **THEN** a checagem que excede mostra "Aguardando o limite de buscas do trade: N s", nenhuma requisição é enviada enquanto espera, e depois sai uma busca e um fetch

#### Scenario: Espera longa demais

- **WHEN** o limitador pede mais de 60 s
- **THEN** a checagem mostra "trade rate limit reached; try again in Ns" sem enviar nada

### Requirement: Cache e lista de stats do trade

Buscas de trade SHALL ser reaproveitadas por 5 min. A checagem de um item SHALL valer 10 min se cotada e 2 min se não (o limite não conta): nesse tempo o mesmo item MUST NOT ser buscado de novo. `data/stats` SHALL ser baixada no máximo uma vez por dia; uma falha MUST NOT ser repetida por 60 s.

Código: `crates/pricing/src/trade/mod.rs` (`cached`), `crates/pricing/src/lib.rs` (`item_results`)

#### Scenario: Mesmo item duas vezes

- **WHEN** o jogador checa o mesmo raro duas vezes em 2 minutos
- **THEN** a segunda cotação vem da memória, sem requisição ao trade, com "2 min ago"

#### Scenario: Depois da validade

- **WHEN** o jogador checa de novo um raro cotado há mais de 10 minutos, ou sem anúncios há mais de 2
- **THEN** sai uma busca nova

### Requirement: Edit search quando a busca não achou preço

Quando a checagem de um raro não obteve preço (sem anúncios, nenhum mod casado, limite, busca rejeitada, trade fora), o evento `no_price` SHALL trazer a busca editável, feita só com dados em memória (sem mod casado, pelo tipo base), e o overlay SHALL mostrar o motivo e "Edit search". Sem liga, sem login ou com liga desconhecida, MUST NOT oferecer o painel.

Código: `src-tauri/src/lib.rs` (`search_was_built`), `crates/pricing/src/trade/query.rs` (`editable`)

#### Scenario: Nenhum anúncio

- **WHEN** a busca de um raro não encontra anúncios
- **THEN** o overlay mostra "no listings found on trade for this item" e o painel "Edit search" para afrouxar os filtros

#### Scenario: Nenhum mod reconhecido

- **WHEN** nenhuma linha do item casa com um stat do trade
- **THEN** o overlay mostra o motivo e "Edit search" com a busca pelo tipo base
