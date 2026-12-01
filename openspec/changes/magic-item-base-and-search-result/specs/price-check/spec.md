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

#### Scenario: Busca de novo sem anúncios

- **WHEN** "Search again" achou 10 anúncios, o jogador muda um filtro e a nova busca não acha nenhum
- **THEN** o preço de 10 anúncios some e a tela mostra só "No listings for this search." com "Relax filters"

### Requirement: Busca editada só com filtros alterados

A cotação SHALL ser marcada "edited search" só quando os filtros buscados diferem da busca padrão do item; o app MUST NOT afrouxar filtros sozinho.

Código: `src/lib/searchResult.ts` (`changedFrom`, `isEdited`), `src/lib/TradeFilterEditor.svelte`

#### Scenario: Busca de novo sem editar

- **WHEN** o jogador clica "Search again" sem mudar os filtros
- **THEN** a cotação aparece sem o rótulo "edited search"
