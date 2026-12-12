## MODIFIED Requirements

### Requirement: Totais por tier

Cada tier SHALL ter, na moeda base do poe2scout, o total próprio (seus slots com preço; os outros em `missing`) e o comparado (só slots com preço nos três tiers). A view SHALL comparar os tiers só pelo comparado, com "≥" e "+N" quando algum slot fica de fora, e mostrar o próprio à parte. Sem poe2scout, sem total. A captura não lê a área de transferência nem envia nada ao jogo.

Código: `crates/pricing/src/build_cost.rs` (`TierTotal`, `BuildCost::settle`), `src/lib/BuildCostPanel.svelte`

#### Scenario: Slot sem preço

- **WHEN** um slot de 11 fica sem preço no tier ideal
- **THEN** os três totais comparados somam os 10 outros, mostram "≥" e "+1 slots without a price", e o total próprio do ideal aparece à parte

#### Scenario: Budget com mais slots precificados

- **WHEN** a arma e as luvas têm preço só no budget (as buscas recommended e ideal não acham anúncios) e os únicos têm preço nos três
- **THEN** os três totais comparados somam só os únicos, budget ≤ recommended ≤ ideal, e o budget não aparece mais caro que os outros

## ADDED Requirements

### Requirement: Ordem dos tiers por slot

Em cada slot, o preço mostrado e somado de um tier MUST NOT passar o de um tier mais exigente: passando, SHALL valer o do mais exigente, com "≤" e o preço da própria busca na dica. Vale no fim de cada execução e em cada resultado salvo lido.

Código: `crates/pricing/src/build_cost.rs` (`BuildCost::settle`, `SlotCost::capped`), `build_cost/saved.rs`, `src/lib/BuildCostPanel.svelte`

#### Scenario: Recommended com poucos anúncios

- **WHEN** o budget das luvas dá 22,5 div (10 anúncios) e o recommended 9 div (3 anúncios)
- **THEN** o budget das luvas aparece como "≤ 9 div", soma 9 div no total, e a dica mostra os 22,5 div da busca

### Requirement: Execuções misturadas marcadas

Um resultado com preços de execuções diferentes (tiers mantidos de uma execução anterior por "Price missing only", ou preços com 30 minutos ou mais de diferença) SHALL ser marcado com "Mixed runs" e o intervalo do preço mais antigo ao mais novo; cada tier SHALL mostrar na dica a idade do próprio preço.

Código: `crates/pricing/src/build_cost.rs` (`BuildCost::settle`, `BuildCost::mixed_runs`, `BuildCost::newest_price_at`), `src/lib/BuildCostPanel.svelte`

#### Scenario: Retomada depois do limite

- **WHEN** "Price missing only" mantém 7 tiers de uma execução anterior e reprecifica os únicos
- **THEN** a view mostra "Mixed runs" com "de 3 h atrás a 3 h atrás" e os 7 tiers kept, e cada slot mostra a idade do seu preço na dica
