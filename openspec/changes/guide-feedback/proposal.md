## Why

O Denilson testou o guia do build no jogo (2026-11-30) e pediu três correções: marcar um passo como feito não tinha volta (o passo sumia da lista e não dava para desmarcar); a ordem das passivas não fazia sentido para quem está upando (só o mais perto primeiro, sem olhar vida, defesa ou o dano da skill principal); e os passos de equipamento pediam os itens do build final, quase sempre impossíveis no meio da campanha. Pediu também que o guia avise que o PoE 2 importa a árvore no jogo. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook). Complementa a change `build-guide` (ainda aberta).

## What Changes

- **Marcas de feito reversíveis:** o painel lista os passos marcados ("Show N steps marked done") com a caixa marcada, para desmarcar; "Reset progress" (dois cliques) apaga todas as marcas do build. Continua só na máquina (localStorage).
- **Ordem das passivas:** dentro de cada estágio do PoB, caminhos conectados a partir do que já está alocado (o início da classe primeiro); o próximo destino é o que vale mais por ponto gasto: notables de vida/defesa e de dano da skill principal valem mais, keystones quando ficam perto, jewel sockets pouco; caminho longo é dividido em cada destino do caminho; empate pelo caminho mais curto e pelo menor id (determinístico). O "dano da skill principal" vem do nome da skill, da arma principal e dos tipos de dano que os notables do próprio build mais repetem.
- **Tags dos nós nos dados da árvore:** o gerador passa a derivar de cada nó, do texto dos stats do export da GGG, tags (`life`, `defence`, `damage` e tipos de dano); o texto dos stats não é guardado. `SCHEMA_VERSION` 2, novo `data/passive-tree/manifest.json` (mesmo commit fixado do export). O arquivo novo precisa ser publicado (**App: Data** na `main` ou a próxima release); apps antigos seguem com o arquivo que o manifest deles aponta.
- **Árvore no jogo:** o painel diz, em destaque, que o PoE 2 tem um *Build Planner* no jogo que carrega arquivos `.build` de `Documents\My Games\Path of Exile 2\BuildPlanner`, e que o Path of Building 2 gera esse arquivo (*Import/Export Build* → *Export to in-game build planner*). É arquivo, não código: não há botão de copiar (o jogo não aceita código colado); salvar o arquivo pelo exiled é a change `build-planner-save`. Fonte: o exportador do PoB 2 (`src/Modules/BuildExportPoE2.lua`, que cita `pathofexile.com/developer/docs/game#buildplanner`); a página da GGG não pôde ser aberta para conferir os passos no jogo, e o painel avisa que eles podem mudar.
- **Progressão de equipamento:** o último item set do PoB é o build final: seus itens viram "Goal:" (sem nível no título nem requisito, no nível do build). A seção "Gear for level N" mostra, por slot, um alvo para agora: item raro ou mágico da mesma classe que o personagem pode equipar (requisito de nível ≤ N), com os stats do tier budget do build cost (pseudo totais como vida e resistências primeiro, no máximo 3) numa fração dos valores do item final que cresce com o nível (de 20% a 70%, o budget); e o item final como objetivo de longo prazo, com o preço do tier budget do último "Price this build". O nível é o da posição do guia (digitado, do log local com a opção ligada, ou do build). "Price it" faz uma busca de trade por clique (`price_guide_gear`), pelo mesmo rate limiter e cache.
- **Revisão (2026-11-30):** linhas que enfraquecem o inimigo (penetração, resistência/armadura de inimigos, exposure, curse, armour break) não contam como defesa; ids dos passos de passivas pelo nó de destino (marcas antigas, por posição, não migram: vai nas notas da release); preços somem quando o nível muda pelo log; "Price it" busca exatamente os stats do texto "Now:" (a seleção do `upgrades::progression` é passada à busca).
- **Filtro de nível requerido na busca de trade:** `TradeFilters.required_level` (desligado por padrão, `req_filters.lvl` no corpo da busca); só a progressão o usa; filtros sem o campo continuam válidos.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `build-guide`: marcas reversíveis, ordem das passivas por valor, tags dos nós, aviso do Build Planner, progressão de equipamento.
- `build-cost`: busca da progressão de equipamento e filtro de nível requerido.

## Impact

- `crates/guide/src/{passives,gear,tree}.rs`, `crates/guide/tests/`, `data/passive-tree/manifest.json`; `crates/domain/src/guide.rs` (`GearProgression`, `GearStat`), `src/lib/domain.ts`; `crates/upgrades/src/progression.rs`, `crates/upgrades/src/options.rs` (`budget_keys`); `crates/pricing/src/build_cost.rs` (`progression_fraction`, `progression_filters`, `Pricer::price_progression`), `crates/pricing/src/filters.rs`, `crates/pricing/src/trade/query.rs`, `src/lib/types.ts`; `src-tauri/src/guide.rs` (`GuideView.gear`), `src-tauri/src/lib.rs` (`price_guide_gear`); `src/lib/GuidePanel.svelte`; docs.
- Inegociáveis: nada novo é lido do jogo nem enviado a ele; nenhuma escrita no clipboard; busca de trade só no clique (uma por clique); o log continua local.
- Sem dependência nova.
