## ADDED Requirements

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
