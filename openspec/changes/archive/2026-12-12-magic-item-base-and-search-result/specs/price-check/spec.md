## ADDED Requirements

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
