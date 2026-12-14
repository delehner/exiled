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

Com **Copy the item for me** ligado (padrão) e no Windows, o app SHALL enviar exatamente um Ctrl+C num único `SendInput`, só com o título exato "Path of Exile 2" em primeiro plano e a classe `POEWindowClass` ou um `PathOfExile*.exe`. Nenhuma outra tecla, repetição, clique ou movimento do cursor MUST ser enviado. Só o texto desse Ctrl+C SHALL valer.

Código: `src-tauri/src/capture.rs` (`copy_from_game`, `is_game_window`, `win::send_ctrl_c`), `domain::capture::press_text`

#### Scenario: Pasta com o título do jogo

- **WHEN** a janela em primeiro plano é uma pasta do Explorer chamada "Path of Exile 2" e o jogador aperta F2
- **THEN** nenhum Ctrl+C é enviado, a área de transferência é lida uma vez e o aperto mostra o aviso de jogo fora de foco, sem usar o texto que estava lá

#### Scenario: Opção desligada

- **WHEN** **Copy the item for me** está desligado e o jogador aperta F2 com o jogo em primeiro plano
- **THEN** nenhuma tecla é enviada ao jogo e a área de transferência é lida uma vez

#### Scenario: Texto antigo na área de transferência

- **WHEN** com a cópia automática ligada, o Ctrl+C do aperto não muda a área de transferência ou não é enviado
- **THEN** o texto que já estava lá MUST NOT ser precificado, salvo como equipamento nem desenhado no inventário

#### Scenario: Cópia que não mudou nada

- **WHEN** um anel foi copiado antes e o jogador aperta F2 sobre o slot vazio das luvas, e o Ctrl+C não muda a área de transferência
- **THEN** o aperto mostra "Nenhum item encontrado"; o anel não é precificado, não é salvo nas luvas e nenhum ícone é desenhado ali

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

Quando o texto lido não for um item de Path of Exile (erro do `item_parser`), o app SHALL dizer "not an item": no mini HUD como toast curto (com "F2 abre" = selo mini, o padrão, e o overlay oculto), senão no overlay. O texto MUST NOT ser registrado em log nem exibido.

Código: `src-tauri/src/lib.rs` (`price_check`, `CheckEvent::NotAnItem`), `src-tauri/src/hud.rs` (`Toast::NotAnItem`), `src/App.svelte`

#### Scenario: Área de transferência com texto comum

- **WHEN** a área de transferência contém uma frase do chat e o jogador aperta F2 com o overlay aberto ou "F2 abre" = Overlay completo
- **THEN** o overlay mostra "No Path of Exile item found..." (ou o aviso de copiar com Ctrl+C, com a opção desligada) e o log não contém a frase

#### Scenario: Selo mini

- **WHEN** a mesma frase é lida com "F2 abre" = selo mini e o overlay oculto
- **THEN** o mini HUD mostra o toast "Nenhum item", o overlay continua oculto e o log não contém a frase

### Requirement: Overlay aparece sem roubar o foco

Numa checagem, o app SHALL emitir o evento `check` (`parsed`, depois `priced` ou `no_price` quando há busca). Com "F2 abre" = Overlay completo, ou o overlay já aberto, o overlay SHALL aparecer sem tirar o foco do jogo; com o selo mini (padrão) e o overlay oculto, ele MUST continuar oculto e o mini HUD mostra o selo.

Código: `src-tauri/src/lib.rs` (`price_check`), `src-tauri/src/hud.rs` (`wanted`)

#### Scenario: Item lido

- **WHEN** o texto é um item válido e "F2 abre" = Overlay completo
- **THEN** o overlay aparece sem tirar o foco do jogo e mostra o item

#### Scenario: Item lido com o selo mini

- **WHEN** o texto é um item válido, "F2 abre" = selo mini e o overlay está oculto
- **THEN** o overlay continua oculto, recebe o evento `check` e abre nesse item no clique do selo ou no F3

#### Scenario: Item lido com preço automático

- **WHEN** o texto é um item válido e o preço automático está ligado
- **THEN** o overlay mostra "Looking up price…" até chegar o preço ou o motivo da falta dele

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

### Requirement: Uma busca e um fetch por ação, sem credenciais

Cada checagem de raro ou clique em "Search again" SHALL fazer no máximo uma busca e um fetch (até 10 anúncios), sem retentativa. O cliente MUST NOT usar cookies, `POESESSID` ou conta, e SHALL usar o User-Agent `exiled/<versão> (+https://exiled.denilsonlehner.com)`. HTTP 401 SHALL virar `LoginRequired`, sem contorno.

Código: `crates/pricing/src/trade/mod.rs` (`TradeSource::new`, `quote_inner`, `check_status`), `crates/pricing/src/lib.rs` (`Config::default`, `RareOptions`)

#### Scenario: Trade pede login

- **WHEN** a busca recebe HTTP 401
- **THEN** a checagem mostra que a API de trade pede login e que o exiled nunca faz login, sem tentar de novo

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

Quando a checagem de um raro não obteve preço (sem anúncios, nenhum mod casado, limite, busca rejeitada, trade fora), o evento `no_price` SHALL trazer a busca editável, feita só com dados em memória (sem mod casado, pelo tipo base), e o overlay SHALL mostrar o motivo e "Edit search". Sem liga, sem login ou com liga desconhecida, MUST NOT oferecer o painel.

Código: `src-tauri/src/lib.rs` (`search_was_built`), `crates/pricing/src/trade/query.rs` (`editable`)

#### Scenario: Nenhum anúncio

- **WHEN** a busca de um raro não encontra anúncios
- **THEN** o overlay mostra "no listings found on trade for this item" e o painel "Edit search" para afrouxar os filtros

#### Scenario: Nenhum mod reconhecido

- **WHEN** nenhuma linha do item casa com um stat do trade
- **THEN** o overlay mostra o motivo e "Edit search" com a busca pelo tipo base

### Requirement: Liga atual seguida sem reiniciar

Sem liga definida, o app SHALL usar a única liga softcore atual da lista de ligas, reconsultada a cada 10 minutos; ao mudar a liga atual, SHALL baixar os preços da nova e MUST NOT servir preços de outra; com duas atuais, MUST NOT precificar. **League** SHALL fixar uma liga (em branco = atual), sem reinício.

Código: `crates/pricing/src/lib.rs` (`set_league`, `refresh`, `blank_league`), `src-tauri/src/league.rs`

#### Scenario: Início de liga

- **WHEN** uma nova liga passa a ser a única atual com o app aberto e sem liga definida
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

### Requirement: Único é precificado pelos rolls

O preço de um item único SHALL vir de uma busca no trade iniciada pelo jogador (clique, ou o aperto quando ele ligou a ação), com nome, base, um filtro por linha que rola (mínimo do roll menos a folga, sem máximo) e o estado corrompido do item (limpo exclui corrompidos). A busca MUST ser uma busca e uma busca de itens, pelo mesmo limitador de taxa dos raros.

Código: `crates/pricing/src/trade/query.rs` (`StatIndex::filters`), `src-tauri/src/lib.rs` (`price_event`)

#### Scenario: Único corrompido

- **WHEN** o jogador pede o preço de um único corrompido
- **THEN** a busca leva o nome, a base, o mínimo de cada linha que rola e corrompido ligado

#### Scenario: Linha fixa

- **WHEN** o único tem uma linha que não rola
- **THEN** ela fica na lista de filtros, desligada

#### Scenario: Cópia melhor rolada

- **WHEN** existe uma cópia melhor rolada anunciada acima do preço do poe2scout
- **THEN** o preço vem das listagens que atendem aos rolls, não do preço pelo nome

### Requirement: Filtros editáveis para únicos

O botão Filtros SHALL abrir, para um único, o mesmo editor dos raros: ligar e desligar cada linha, editar mínimos e máximos, e os filtros de corrompido e qualidade; anúncios e comprar valem para únicos.

Código: `src/lib/ItemHub.svelte`, `src/lib/TradeFilterEditor.svelte`

#### Scenario: Editar e buscar de novo

- **WHEN** o jogador desliga uma linha de um único e busca de novo
- **THEN** a nova busca usa os filtros editados

### Requirement: Preço base rotulado

O preço do poe2scout pelo nome de um único SHALL aparecer só como "Preço base do único", um piso com dica, e MUST NOT ser mostrado como o preço do item. "Por unidade" e a faixa x–y MUST valer só para empilháveis.

Código: `src/lib/ItemHub.svelte`, `src/lib/PriceHero.svelte`

#### Scenario: Único sem busca

- **WHEN** o trade está desligado e o jogador confere um único
- **THEN** a view mostra o preço base rotulado e nenhum preço do item

### Requirement: Veredito compara os rolls com o alvo da build

Quando a build usa o mesmo único num slot, o veredito "para a sua build" SHALL comparar os rolls do item com os do alvo: melhor é melhoria para o slot e pior nunca é melhoria.

Código: `crates/upgrades/src/vendor.rs` (`verdict`)

#### Scenario: Mesmo único pior rolado

- **WHEN** o item é o único do alvo da build com rolls piores
- **THEN** o veredito não é "melhoria" e cita o slot

### Requirement: Empilháveis pelo poe.ninja

Empilháveis (`Rarity: Currency`) SHALL ser precificados pelo poe.ninja (PoE2) para a liga selecionada, com uma requisição por categoria no máximo a cada 30 minutos e só ao precificar um empilhável; MUST NOT haver consulta em segundo plano nem preço de outra liga. A linha de fonte SHALL mostrar "poe.ninja", a liga e há quantos minutos o preço foi baixado.

Código: `crates/pricing/src/ninja.rs`, `crates/pricing/src/lib.rs` (`Pricer::price`), `src/lib/PriceHero.svelte`

#### Scenario: Omen precificado pelo poe.ninja

- **WHEN** o jogador precifica um Omen com a liga Runes of Aldur selecionada
- **THEN** o preço vem do poe.ninja dessa liga e a fonte mostra "poe.ninja · Runes of Aldur · há N min"

### Requirement: Falha parcial do poe.ninja

Falha de uma categoria (429, 5xx, tempo esgotado) MUST manter o que já havia e repetir só essa categoria na próxima checagem. O download SHALL ser simultâneo, com teto de 8 s, sem segurar o cache do poe2scout; o volume mostrado é por hora.

Código: `crates/pricing/src/ninja.rs`, `crates/pricing/src/lib.rs` (`Pricer::price`)

#### Scenario: Categoria com 429

- **WHEN** a categoria Ritual responde 429
- **THEN** ela não é marcada como atualizada e só ela é pedida de novo na próxima checagem

### Requirement: poe.ninja inacessível

Quando a conexão com o poe.ninja falhar, o app SHALL deixá-lo de lado por 1 minuto (nada é gravado em disco) e usar o poe2scout rotulado "poe2scout (estimativa)", com uma dica de que o poe.ninja não respondeu e de que alguns provedores o bloqueiam (VPN ou Cloudflare WARP resolve). Liga sem dados no poe.ninja SHALL cair no poe2scout da mesma liga, nunca em outra liga.

Código: `crates/pricing/src/ninja.rs` (`Answer::Unreachable`), `src/lib/PriceHero.svelte`

#### Scenario: Provedor bloqueia o poe.ninja

- **WHEN** a conexão com o poe.ninja falha
- **THEN** o preço mostrado é o do poe2scout, rotulado como estimativa, com a dica sobre o bloqueio

### Requirement: Preço do jogador

O jogador SHALL poder digitar o preço por unidade de um empilhável; ele SHALL valer só para a liga selecionada, ficar só no computador (`price-pins.json`) e prevalecer sobre qualquer fonte, marcado "seu preço", até ser limpo.

Código: `crates/pricing/src/lib.rs` (`Pricer::set_pin`), `src-tauri/src/pins.rs`, `src/lib/PricePin.svelte`

#### Scenario: Preço fixado

- **WHEN** o jogador salva 19 Exalted Orb para um Omen na liga A e depois troca para a liga B
- **THEN** na liga A o preço mostrado é "seu preço" e na liga B vale o poe.ninja

### Requirement: Par Exalted Orb do item precificado

Ao precificar um empilhável pelo poe.ninja, o app SHALL pedir direto ao poe.ninja os detalhes só desse item (uma requisição por checagem, cache de 30 min por item e liga) e SHALL usar a taxa do par Exalted Orb quando ao menos uma unidade foi negociada nele; senão, a visão geral em divine pela taxa da divine. A fonte SHALL dizer o par.

Código: `crates/pricing/src/ninja.rs` (`Client::pair`), `src/lib/PriceHero.svelte`

#### Scenario: Omen pelo par Exalted

- **WHEN** o jogador precifica Omen of Amelioration e o par Exalted Orb dele negociou 45,86 ex por unidade com volume de algumas unidades
- **THEN** o preço mostrado é 45,86 Exalted Orb e a fonte diz "poe.ninja (Exalted pair)"

#### Scenario: Par Exalted sem volume

- **WHEN** o par Exalted Orb do item negociou menos que uma unidade, não tem taxa ou os detalhes falharam
- **THEN** o preço é o da visão geral em divine convertido pela taxa da divine e a fonte diz "poe.ninja (via Divine)"

### Requirement: Taxa e volume do par no poe.ninja

Divine Orb e Exalted Orb SHALL ser precificados pela própria taxa da divine, sem par: a cotação MUST NOT citar par (`ninja_pair` nulo) e a fonte diz só "poe.ninja". O volume por hora do par Exalted Orb SHALL contar unidades pelo preço do próprio par em divine (taxa do par ÷ taxa da divine), não pelo preço da visão geral.

Código: `crates/pricing/src/ninja.rs` (`Pair::parse`, `Loaded::quote`), `src/lib/PriceHero.svelte`

#### Scenario: Divine Orb

- **WHEN** o jogador precifica uma Divine Orb pelo poe.ninja
- **THEN** o preço é 1 Divine Orb e a fonte diz "poe.ninja", sem "via Divine"

#### Scenario: Volume do Omen pelo par

- **WHEN** o par Exalted Orb do Omen of Amelioration negociou 0,8773 div a 45,86 ex por unidade com a divine a 489,8 ex
- **THEN** o volume mostrado é 9 por hora (0,8773 ÷ (45,86 ÷ 489,8)), não 4

### Requirement: Stats locais só onde são do item

A busca padrão SHALL tentar primeiro a variante "(Local)" de um stat em armas e, em armaduras (menos aljavas), só para defesas (armadura, evasão, escudo de energia, bloqueio). Velocidade de ataque e precisão em luvas e elmos MUST ser buscadas pelo stat global.

Código: `crates/pricing/src/trade/query.rs` (`Local`)

#### Scenario: Luva com velocidade de ataque

- **WHEN** uma luva mágica tem "6% increased Attack Speed"
- **THEN** a busca usa o stat global "#% increased Attack Speed", nunca o "(Local)" das armas

### Requirement: Um resultado de busca por vez na tela do item

Preço, confiança e anúncios SHALL vir da mesma busca, a última feita, e "Listings" SHALL buscar com os filtros dela. Uma busca sem anúncios SHALL esconder o preço anterior e mostrar um único estado vazio com "Relax filters", que abre os filtros sem buscar.

Código: `src/lib/searchResult.ts`, `src/lib/itemHubStore.svelte.ts`, `src/lib/ItemHub.svelte`

#### Scenario: Anúncios vazios na busca padrão

- **WHEN** o jogador clica "Listings" na busca padrão do item e ela não acha nenhum anúncio
- **THEN** o preço some e a tela mostra o mesmo estado vazio, "No listings for this search." com "Relax filters"

#### Scenario: Resultado de outro item

- **WHEN** o jogador clica "Search again" no item A e aperta o atalho no item B antes da resposta
- **THEN** a resposta da busca de A é descartada e nada dela aparece na tela de B

#### Scenario: Busca de novo sem anúncios

- **WHEN** "Search again" achou 10 anúncios, o jogador muda um filtro e a nova busca não acha nenhum
- **THEN** o preço de 10 anúncios some e a tela mostra só "No listings for this search." com "Relax filters"

### Requirement: Busca editada só com filtros alterados

A cotação SHALL ser marcada "edited search" só quando os filtros buscados diferem da busca padrão do item; o app MUST NOT afrouxar filtros sozinho.

Código: `src/lib/searchResult.ts` (`changedFrom`, `isEdited`), `src/lib/TradeFilterEditor.svelte`

#### Scenario: Busca de novo sem editar

- **WHEN** o jogador clica "Search again" sem mudar os filtros
- **THEN** a cotação aparece sem o rótulo "edited search"

### Requirement: Lista de bases do trade sob demanda

A lista `data/items` do trade SHALL ser baixada só com o trade ligado, na primeira busca ou "Filters" de um item mágico de base não separada, no máximo uma vez por dia, com a política e o recuo da lista de stats; MUST NOT ser pedida por raro, por timer ou ao digitar. Sem ela, a busca SHALL seguir sem `type`. Com ela em memória, a tela SHALL mostrar a base do mágico de texto simples.

Código: `crates/pricing/src/trade/mod.rs` (`base_list`, `with_base`, `resolve_base`), `src-tauri/src/lib.rs`

#### Scenario: Primeira joia mágica

- **WHEN** o jogador checa uma joia mágica de texto simples e a lista ainda não foi baixada
- **THEN** a lista é baixada uma vez, a busca usa `type` "Ruby" e a próxima checagem não a pede de novo

#### Scenario: Lista indisponível

- **WHEN** o site de trade falha ao entregar a lista
- **THEN** a busca segue pelos mods, sem `type`

### Requirement: Tipo e raridade de itens normais e mágicos

Joias, frascos, charms e waystones normais ou mágicos SHALL ser buscados com `type` = base conhecida; equipamento, por categoria e mods, sem `type`. Mágico com até 2 mods SHALL usar raridade `magic`; raros, `nonunique`. O editor SHALL mostrar a raridade e deixar trocá-la (normal, mágico, qualquer não único), menos a de um único.

Código: `crates/pricing/src/trade/query.rs` (`typed_by_base`, `explicit_count`), `crates/pricing/src/filters.rs` (`TradeRarity`), `src/lib/TradeFilterEditor.svelte`

#### Scenario: Luva mágica

- **WHEN** o jogador checa "Glinting Gauze Wraps of Skill" com dois mods
- **THEN** a busca usa a categoria de luvas, os dois mods e raridade `magic`, sem `type`

#### Scenario: Waystone mágico

- **WHEN** o jogador checa um waystone mágico de tier 6
- **THEN** a busca usa `type` "Waystone (Tier 6)" e raridade `magic`

### Requirement: Compra instantânea e ida ao hideout pelo site oficial

Um anúncio com `hideout_token` no fetch SHALL ter a etiqueta "Compra instantânea" e "Ir ao hideout", que abre no navegador a busca no site oficial do trade, onde o jogador, logado, clica em "Travel to Hideout". O token MUST ser descartado na leitura. O overlay MUST NOT usar sessão ou credencial do jogador, nem fazer requisição além da busca e do fetch. "Copiar sussurro" SHALL continuar nos anúncios com sussurro.

Código: `crates/pricing/src/trade/listings.rs`, `src/lib/ListingsList.svelte`

#### Scenario: Anúncio de compra instantânea

- **WHEN** o fetch traz um anúncio com `hideout_token` e sem sussurro
- **THEN** a lista mostra a etiqueta "Compra instantânea" e "Ir ao hideout", sem "Copiar sussurro", e o token não aparece no que vai para a UI

#### Scenario: Ir ao hideout

- **WHEN** o jogador clica em "Ir ao hideout"
- **THEN** o navegador padrão abre a página da busca no site oficial do trade (o site não tem endereço que destaque um anúncio), e nenhuma requisição a mais é feita pelo overlay

#### Scenario: Viajar direto do overlay

- **WHEN** o jogador quer viajar ao hideout sem passar pelo site, ou filtrar o trade dentro do jogo
- **THEN** não há como ainda: viajar direto precisa do OAuth/API da GGG (planejado para depois da 1.0) e filtrar no jogo espera um recurso da GGG; o overlay nunca digita no jogo

#### Scenario: Anúncio só com sussurro

- **WHEN** o anúncio traz sussurro e não traz `hideout_token`
- **THEN** ele mostra só "Copiar sussurro", como antes
