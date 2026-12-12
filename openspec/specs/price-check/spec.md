# price-check Specification

## Purpose

Checagem de preço do item sob o mouse: o atalho de price check (padrão F2; na UI, **Selecionar item**) captura o texto do item (com no máximo um Ctrl+C enviado ao jogo, ADR 0007), o `item_parser` o lê e o overlay mostra o preço do poe2scout (moedas, únicos, gemas) ou, com a opção ligada, da API de trade (itens normais, mágicos e raros; ADRs 0002 e 0005). Política da GGG: só leitura, uma ação por tecla.

## Requirements

### Requirement: Disparo só por tecla manual

A checagem de preço SHALL começar só quando o jogador aperta o atalho de price check (padrão F2, ADR 0008). Um aperto que chega enquanto a captura anterior ainda roda MUST ser descartado, sem novo Ctrl+C nem nova leitura. Nada (timer, mudança de arquivo, leitura de tela) MUST disparar uma checagem.

Código: `src-tauri/src/lib.rs` (`on_price_check`, `price_check`), `src-tauri/src/capture.rs` (`BUSY`, `item_text`)

#### Scenario: Aperto durante uma captura

- **WHEN** o jogador aperta F2 duas vezes e o segundo aperto chega antes de a primeira captura terminar
- **THEN** o segundo aperto é ignorado: nenhum Ctrl+C e nenhuma leitura da área de transferência a mais

### Requirement: Um único Ctrl+C só com o jogo em primeiro plano

Com **Copy the item for me** ligado (padrão) e no Windows, o app SHALL enviar exatamente um Ctrl+C num único `SendInput`, só se a janela em primeiro plano tiver o título exato "Path of Exile 2" e a classe `POEWindowClass` ou um executável `PathOfExile*.exe`. Nenhuma outra tecla, repetição, clique ou movimento do cursor MUST ser enviado.

Código: `src-tauri/src/capture.rs` (`copy_from_game`, `is_game_window`, `win::send_ctrl_c`)

#### Scenario: Pasta com o título do jogo

- **WHEN** a janela em primeiro plano é uma pasta do Explorer chamada "Path of Exile 2" e o jogador aperta F2
- **THEN** nenhum Ctrl+C é enviado e a área de transferência é lida uma vez, como está

#### Scenario: Opção desligada

- **WHEN** **Copy the item for me** está desligado e o jogador aperta F2 com o jogo em primeiro plano
- **THEN** nenhuma tecla é enviada ao jogo e a área de transferência é lida uma vez

### Requirement: Ctrl+C limpo apesar dos modificadores do atalho

Ao enviar o Ctrl+C, o app SHALL soltar (key-up) cada Shift ou Alt ainda pressionado pelo atalho e MUST NOT injetar Ctrl quando o jogador já o segura. Sem Ctrl seguro, a ordem SHALL ser Ctrl down, key-ups, C down, C up, Ctrl up. Os key-ups MUST NOT ser desfeitos depois.

Código: `src-tauri/src/capture.rs` (`win::send_ctrl_c`)

#### Scenario: Atalho com Ctrl+Shift

- **WHEN** o atalho é Ctrl+Shift+Y e o jogador ainda segura Ctrl e Shift
- **THEN** o lote enviado é Shift up, C down, C up, sem Ctrl injetado

### Requirement: Espera pela área de transferência e uma leitura

Depois do Ctrl+C, o app SHALL esperar até 500 ms pela mudança do número de sequência da área de transferência (sem ler o conteúdo) e então ler a área de transferência exatamente uma vez. Sem mudança no prazo, SHALL ler como está. Fora do Windows, a tecla SHALL só ler a área de transferência uma vez.

Código: `src-tauri/src/capture.rs` (`COPY_TIMEOUT`, `COPY_POLL`, `clipboard_sequence`, `item_text`)

#### Scenario: Cursor fora de um item

- **WHEN** o Ctrl+C é enviado mas o jogo não muda a área de transferência em 500 ms
- **THEN** o app lê a área de transferência uma vez, como está, e segue a checagem com esse texto

### Requirement: Texto que não é item

Quando o texto lido não for um item de Path of Exile (erro do `item_parser`), o overlay SHALL mostrar a mensagem "not an item" e o texto MUST NOT ser registrado em log nem exibido.

Código: `src-tauri/src/lib.rs` (`price_check`, `CheckEvent::NotAnItem`), `src/App.svelte`

#### Scenario: Área de transferência com texto comum

- **WHEN** a área de transferência contém uma frase do chat e o jogador aperta F2
- **THEN** o overlay mostra "No Path of Exile item found..." (ou o aviso de copiar com Ctrl+C, com a opção desligada) e o log não contém a frase

### Requirement: Overlay aparece sem roubar o foco

Numa checagem, o overlay SHALL aparecer perto da borda direita do monitor sem tirar o foco do jogo, e SHALL emitir o evento `check` com `parsed` (item lido, preço em busca) seguido de `priced` ou `no_price`.

Código: `src-tauri/src/lib.rs` (`show_near_right_edge`, `CheckEvent`), `src-tauri/tauri.conf.json` (`focus: false`)

#### Scenario: Item lido

- **WHEN** o texto é um item válido
- **THEN** o overlay mostra nome, base, classe, ilvl e mods com "Looking up price…" até chegar o preço ou o motivo da falta dele

### Requirement: Moedas, únicos e gemas pelo poe2scout

Moedas, gemas e únicos SHALL ser precificados pelo snapshot do poe2scout na moeda base da liga, com valores acima de um Divine Orb mostrados em divines. O snapshot SHALL ser baixado por categoria inteira (nunca uma requisição por item) e renovado a cada 60 minutos. Sem dado, o overlay SHALL dizer "No price data for this item yet".

Código: `crates/pricing/src/lib.rs` (`Pricer::price`, `Snapshot::quote`, `Config::default`), `crates/pricing/src/scout.rs`

#### Scenario: Mirror of Kalandra

- **WHEN** o jogador checa um Mirror of Kalandra
- **THEN** a cotação vem do poe2scout em "Divine Orb", com faixa mínima–máxima da semana e volume diário

### Requirement: Falha do poe2scout sem repetição a cada tecla

Sem nenhum snapshot e com o último download do poe2scout falho há menos de 60 s, a checagem SHALL devolver o mesmo erro sem nova requisição. Falhas SHALL virar `ScoutUnavailable` com um motivo curto, e a mensagem MUST NOT conter a URL nem o corpo da resposta.

Código: `crates/pricing/src/lib.rs` (`SCOUT_RETRY`, `Pricer::price`, `http_reason`, `Error`)

#### Scenario: poe2scout fora do ar

- **WHEN** o poe2scout não responde e o jogador aperta F2 duas vezes em 10 s num único
- **THEN** só uma requisição é feita e as duas checagens mostram "poe2scout is unavailable right now (can't be reached)..." sem URL

### Requirement: Trade API opcional e desligada por padrão

Itens normais, mágicos e raros SHALL ser precificados pela API de trade só com `trade_enabled` ligado (padrão `false`). Desligado, a checagem SHALL responder `trade_disabled`, o overlay SHALL oferecer abrir as configurações e nada MUST ser enviado ao trade. A lista de stats SHALL ser baixada só ao ligar (ou na partida, se já ligado).

Código: `src-tauri/src/lib.rs` (`price_event`, `TRADE_DISABLED`, `warm_up_trade`), `src-tauri/src/settings.rs`, `src/App.svelte`

#### Scenario: Raro com trade desligado

- **WHEN** o jogador checa um anel raro com a opção de trade desligada
- **THEN** o overlay diz que itens raros, mágicos e normais usam o site de trade, que está desligado, e nenhuma requisição vai ao trade

### Requirement: Uma busca e um fetch por ação, sem credenciais

Cada checagem de raro ou clique em "Search again" SHALL fazer no máximo uma busca e um fetch (até 10 anúncios), sem retentativa. O cliente MUST NOT usar cookies, `POESESSID` ou conta, e SHALL usar o User-Agent `exiled/<versão> (+https://exiled.denilsonlehner.com)`. HTTP 401 SHALL virar `LoginRequired`, sem contorno.

Código: `crates/pricing/src/trade/mod.rs` (`TradeSource::new`, `quote_inner`, `check_status`), `crates/pricing/src/lib.rs` (`Config::default`, `RareOptions`)

#### Scenario: Trade pede login

- **WHEN** a busca recebe HTTP 401
- **THEN** a checagem mostra que a API de trade pede login e que o exiled nunca faz login, sem tentar de novo

### Requirement: Limite de requisições do nosso lado

Antes de cada busca, o app SHALL reservar busca e fetch juntos no limitador alimentado por `X-Rate-Limit-Rules`, `X-Rate-Limit-<regra>`, `-State` e `Retry-After`; se não couberem ou houver penalidade, SHALL recusar localmente com `RateLimited { wait_secs }` sem enviar nada. Um 429 sem `Retry-After` SHALL bloquear por 60 s.

Código: `crates/pricing/src/trade/rate_limit.rs`, `crates/pricing/src/trade/mod.rs` (`acquire`, `DEFAULT_BACKOFF`)

#### Scenario: Teclas rápidas demais

- **WHEN** o jogador checa raros mais rápido do que a regra anunciada pelo servidor permite
- **THEN** a checagem que excede mostra "trade rate limit reached; try again in Ns" e nenhuma requisição é enviada

### Requirement: Cache e lista de stats do trade

Resultados de trade SHALL ser reaproveitados por 5 minutos por (liga, quantidade de anúncios, corpo da busca). A lista pública `data/stats` SHALL ser baixada no máximo uma vez por dia, e uma falha nesse download MUST NOT ser repetida por 60 s.

Código: `crates/pricing/src/trade/mod.rs` (`STATS_REFRESH`, `STATS_BACKOFF`, `cached`, `remember`), `crates/pricing/src/lib.rs` (`trade_cache_ttl`)

#### Scenario: Mesmo item duas vezes

- **WHEN** o jogador checa o mesmo raro duas vezes em 2 minutos
- **THEN** a segunda cotação vem do cache, sem requisição ao trade

### Requirement: Busca padrão a partir dos mods

A busca padrão SHALL casar cada linha de mod com um stat de trade pelo `template`, somar resistências, vida, mana e atributos em totais pseudo e buscar cada valor em ±`trade_range_pct` (padrão 10, 1–50). Linhas sem correspondência SHALL aparecer como "Not searched". O preço SHALL ser a mediana dos anúncios mais baratos, na moeda base.

Código: `crates/pricing/src/trade/query.rs`, `crates/pricing/src/trade/listings.rs`

#### Scenario: Mod sem stat de trade

- **WHEN** um raro tem uma linha que não casa com nenhum stat de trade
- **THEN** a cotação lista essa linha em "Not searched" e a busca usa só os outros mods

#### Scenario: Nenhum mod casa

- **WHEN** nenhuma linha do item casa com um stat de trade
- **THEN** a checagem responde "none of the item's mods match a trade stat" sem enviar busca

### Requirement: Filtros editáveis e Search again só no clique

A cotação de trade SHALL trazer os filtros usados (stats com incluir/excluir e mín/máx; ilvl, qualidade e corrompido desligados por padrão; categoria, raridade e base fixas). "Search again" SHALL fazer uma busca e um fetch só no clique, pelo mesmo limitador e cache, sem ler a área de transferência. Nada MUST buscar ao digitar ou por timer.

Código: `crates/pricing/src/filters.rs`, `src-tauri/src/lib.rs` (`search_again`), `src/lib/TradeFilterEditor.svelte`

#### Scenario: Editar e buscar de novo

- **WHEN** o jogador desliga um stat, muda o mínimo de outro e clica "Search again"
- **THEN** uma busca e um fetch são enviados com os filtros editados e a nova cotação aparece marcada como editada

#### Scenario: Digitar não busca

- **WHEN** o jogador altera valores nos campos do editor sem clicar
- **THEN** nenhuma requisição é enviada ao trade

### Requirement: Validação e exclusão mútua do Search again

Os filtros vindos da UI SHALL ser validados (id, limites finitos até 1e9, mín ≤ máx nos incluídos, categoria conhecida, até 64 stats, algo a buscar) antes de virar requisição. Um segundo "Search again" em andamento MUST ser recusado. Com limite atingido, o botão SHALL mostrar "Wait Ns" desabilitado; com click-through, o editor fica desabilitado.

Código: `crates/pricing/src/filters.rs` (`validate`), `src-tauri/src/lib.rs` (`search_busy`), `src/lib/TradeFilterEditor.svelte`

#### Scenario: Mínimo acima do máximo

- **WHEN** o jogador inclui um stat com mín 50 e máx 40 e clica "Search again"
- **THEN** o app recusa com "invalid search filters: min is above max" e nada é enviado

#### Scenario: Espera do limite

- **WHEN** "Search again" é recusado com `wait_secs` 12
- **THEN** o botão mostra "Wait 12s" desabilitado e volta a "Search again" ao fim da contagem

### Requirement: Edit search quando a busca não achou preço

Quando a checagem de um raro montou a busca mas não obteve preço (sem anúncios, limite, busca rejeitada, trade fora), o evento `no_price` SHALL trazer a busca editável, feita só com dados em memória, e o overlay SHALL mostrar o motivo e "Edit search". Sem busca montável (sem mods casados, sem liga, login, liga desconhecida), MUST NOT oferecer o painel.

Código: `src-tauri/src/lib.rs` (`search_was_built`), `crates/pricing/src/lib.rs` (`editable_search`), `src/App.svelte`

#### Scenario: Nenhum anúncio

- **WHEN** a busca de um raro não encontra anúncios
- **THEN** o overlay mostra "no listings found on trade for this item" e o painel "Edit search" para afrouxar os filtros

### Requirement: Liga atual seguida sem reiniciar

Sem liga definida, o app SHALL usar a liga atual do poe2scout e reconsultar a lista de ligas a cada 10 minutos; ao mudar a liga atual, SHALL baixar os preços da nova e MUST NOT servir preços de outra liga. A configuração **League** SHALL fixar uma liga (em branco = atual), aplicada na próxima consulta sem reinício.

Código: `crates/pricing/src/lib.rs` (`Pricer::set_league`, `refresh`, `league_check`), `src-tauri/src/league.rs` (`apply`, `get_leagues`), `src-tauri/src/settings.rs`

#### Scenario: Início de liga

- **WHEN** o poe2scout marca uma nova liga como atual com o app aberto e sem liga definida
- **THEN** em até 10 minutos as checagens passam a usar a nova liga, sem reiniciar o app

#### Scenario: Liga definida pelo jogador

- **WHEN** o jogador define a liga "Dawn" que o poe2scout ainda não tem
- **THEN** moedas e únicos respondem que o poe2scout ainda não tem preços para "Dawn" e as buscas de trade usam "Dawn"

### Requirement: Falhas do trade com motivo curto

Falhas de transporte, timeout ou status de erro do trade SHALL virar `TradeUnavailable` com motivo curto ("HTTP 503", "no answer in time", "can't be reached"), MUST NOT conter URL nem corpo, e liga recusada pelo trade (400 citando a liga ou 404) SHALL virar `TradeUnknownLeague`, apontando a configuração de liga.

Código: `crates/pricing/src/trade/mod.rs` (`unavailable`, `unknown_league`, `check_status`), `crates/pricing/src/lib.rs` (`http_reason`)

#### Scenario: Trade com HTTP 503

- **WHEN** a busca recebe HTTP 503
- **THEN** a checagem mostra "the trade site is unavailable right now (HTTP 503); try again in a few minutes"

### Requirement: Exibição da cotação

O overlay SHALL mostrar o valor e a unidade; para trade, "median of N listings" com a faixa do mais barato ao N-ésimo; para poe2scout, a faixa e o volume; e sempre a fonte e a liga. O rodapé SHALL manter o aviso "Not affiliated with or endorsed by Grinding Gear Games."

Código: `src/lib/QuoteView.svelte`, `src/App.svelte`

#### Scenario: Cotação de trade

- **WHEN** chega uma cotação de trade baseada em 7 anúncios
- **THEN** o overlay mostra o valor, "median of 7 listings", a faixa cheapest–7th, "trade site · <liga>" e o aviso de não afiliação
