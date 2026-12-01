## Why

No teste 15 (liga Forbidden Rites) o Denilson checou uma luva mágica simples, "Glinting Gauze Wraps of Skill" (ilvl 5, "Adds 2 to 3 Physical Damage to Attacks" e "6% increased Attack Speed"), e o app parecia não usar a base certa e não achar itens simples. O card ainda mostrava "median of 10 listings · edited search" ao lado de "No listings for this search.", sem ele ter editado a busca.

Causas:

- O parser deixava a linha inteira do item mágico ("Glinting Gauze Wraps of Skill") como base: a tela não mostrava a base "Gauze Wraps".
- A busca preferia a variante "(Local)" de todo stat em armaduras. A lista de stats do trade só tem "(Local)" de ataque (velocidade de ataque, precisão) para armas; numa luva, "#% increased Attack Speed (Local)" não acha nenhuma luva, e a busca voltava vazia.
- "Search again" que não achava nada só ligava o aviso "No listings for this search.", sem apagar o preço da busca anterior; e toda busca de novo era marcada "edited search", mesmo com os filtros intactos. Não há afrouxamento automático: o rótulo vinha do clique em "Search again".

## What Changes

- Item mágico do texto avançado (Ctrl+Alt+C): o nome do prefixo e o do sufixo saem das pontas da linha; o resto é a base (`base_type`) e a linha inteira vira o `name`. Texto simples, que não nomeia afixos, continua com a linha inteira como base (nada é adivinhado).
- Em armaduras (menos aljavas), a variante "(Local)" só é tentada para defesas (armadura, evasão, escudo de energia, bloqueio); velocidade de ataque e precisão de luvas e elmos são buscadas pelo stat global. Armas continuam preferindo "(Local)".
- A tela do item mostra um resultado de busca por vez: preço, confiança e anúncios vêm da última busca; uma busca sem anúncios esconde o preço anterior e mostra um único estado vazio com a ação "Relax filters" (abre os filtros). "Listings" busca com os filtros da última busca feita (não com edições ainda não buscadas). "edited search" só aparece quando os filtros buscados diferem da busca padrão do item.

## Impact

- `crates/item_parser/src/lib.rs` (`split_magic_name`), `model.rs`
- `crates/pricing/src/trade/query.rs` (`Local`)
- `src/lib/searchResult.ts`, `src/lib/itemHubStore.svelte.ts`, `src/lib/ItemHub.svelte`, `src/lib/TradeFilterEditor.svelte`, `src/App.svelte`, catálogos (`quote.relax`)
- Sem requisição nova: a mesma busca e o mesmo fetch por clique, na liga selecionada; nada é enviado ao jogo.
