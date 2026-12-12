## Why

No teste 15 (liga Forbidden Rites) o Denilson checou uma luva mágica simples, "Glinting Gauze Wraps of Skill" (ilvl 5, "Adds 2 to 3 Physical Damage to Attacks" e "6% increased Attack Speed"), e o app parecia não usar a base certa e não achar itens simples. O card ainda mostrava "median of 10 listings · edited search" ao lado de "No listings for this search.", sem ele ter editado a busca.

Causas:

- O parser deixava a linha inteira do item mágico ("Glinting Gauze Wraps of Skill") como base: a tela não mostrava a base "Gauze Wraps".
- A busca preferia a variante "(Local)" de todo stat em armaduras. A lista de stats do trade só tem "(Local)" de ataque (velocidade de ataque, precisão) para armas; numa luva, "#% increased Attack Speed (Local)" não acha nenhuma luva, e a busca voltava vazia.
- "Search again" que não achava nada só ligava o aviso "No listings for this search.", sem apagar o preço da busca anterior; e toda busca de novo era marcada "edited search", mesmo com os filtros intactos. Não há afrouxamento automático: o rótulo vinha do clique em "Search again".

## What Changes

- Item mágico do texto avançado (Ctrl+Alt+C): o nome do prefixo e o do sufixo saem das pontas da linha; o resto é a base (`base_type`) e a linha inteira vira o `name`. Texto simples, que não nomeia afixos, continua com a linha inteira como base (nada é adivinhado).
- Em armaduras (menos aljavas), a variante "(Local)" só é tentada para defesas (armadura, evasão, escudo de energia, bloqueio); velocidade de ataque e precisão de luvas e elmos são buscadas pelo stat global. Armas continuam preferindo "(Local)".
- Texto simples de item mágico: a base é o trecho mais longo da linha (palavras inteiras) que está na lista de bases do site de trade (`/api/trade2/data/items`). A lista é baixada só com o trade ligado, sob demanda (na primeira busca ou "Filters" de um item mágico que precisa dela, nunca no aperto da tecla em si), no máximo uma vez por dia, com a mesma política de limite e o mesmo recuo da lista de stats. Sem a lista, tudo fica como antes. O texto avançado continua pelos nomes dos afixos, com a lista como reserva.
- Joias, frascos, amuletos de carga (charms) e waystones normais ou mágicos são buscados com `type` = base (quando conhecida); equipamento continua por categoria e mods, sem `type`.
- Item mágico com até 2 mods é buscado com raridade `magic` (antes `nonunique`, que trazia raros com os mesmos mods e mais, inflando o preço). O editor mostra a raridade e o jogador pode trocar (normal, mágico, qualquer não único).
- A tela do item mostra um resultado de busca por vez: preço, confiança e anúncios vêm da última busca; uma busca sem anúncios esconde o preço anterior e mostra um único estado vazio com a ação "Relax filters" (abre os filtros). "Listings" busca com os filtros da última busca feita (não com edições ainda não buscadas); um "Listings" vazio na busca padrão mostra o mesmo estado vazio. O resultado de um "Search again" que chega depois de outro item ser apertado é descartado. "edited search" só aparece quando os filtros buscados diferem da busca padrão do item.

## Impact

- `crates/item_parser/src/lib.rs` (`split_magic_name`), `model.rs`
- `crates/pricing/src/trade/query.rs` (`Local`)
- `src/lib/searchResult.ts`, `src/lib/itemHubStore.svelte.ts`, `src/lib/ItemHub.svelte`, `src/lib/TradeFilterEditor.svelte`, `src/App.svelte`, catálogos (`quote.relax`)
- `crates/pricing/src/trade/mod.rs` (`base_list`, `with_base`, `resolve_base`), `src-tauri/src/lib.rs` (base na tela a partir da lista em memória)
- Uma requisição nova, de dados e não de busca: `data/items`, no máximo uma vez por dia, sob demanda, só com o trade ligado. Continua uma busca e um fetch por clique, na liga selecionada; nada é enviado ao jogo.
