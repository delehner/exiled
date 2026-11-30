## Context

O build do PoB é o alvo e, até o jogador poder registrar o equipamento (plano, Fase 3), também o único "atual" que conhecemos. As opções de compra vêm do último "Price this build" (três tiers por slot, ADR 0006) e as de craft do motor (#57/#67).

## Decisões

- **Comparar (`compare`) usa o item do PoB como atual; o plano parte do slot vazio.** Se o plano partisse do item do PoB, todo tier abaixo do ideal teria ganho negativo e a lista "invista primeiro aqui" ficaria vazia. Partindo do vazio (ou do item registrado, quando houver: `Inputs::equipped`), a lista diz em que slot investir primeiro para chegar ao build.
- **Ganho por razão com o alvo** (`peso × min(tem/quer, teto)`): normaliza stats de escalas diferentes (vida 80 × resistência 30) sem tabela de valores; pesos v1 no código, documentados em `stats.rs`, viram dados se crescerem (`docs/architecture.md`, "Open questions").
- **Restrições que não somam como teto agregado.** Resistências e atributos contam no build inteiro até o total do equipamento do PoB (o cap e os requisitos para os quais o build foi montado); sobra num slot cobre falta em outro. Requisito de atributo do item não entra como restrição dura: os itens do PoB e os tiers do build cost não trazem requisitos, e a árvore não é lida aqui.
- **DP exata com prova, tabu como fallback.** A DP otimiza uma relaxação (cada opção com os stats agregados contados sozinhos) com custos arredondados para baixo; se a resposta cabe com custos exatos e o valor real iguala o relaxado, é ótima. Senão, tabu determinística a partir da DP com custos arredondados para cima. Com ~12 slots × ~5 opções × 1001 baldes a DP é instantânea.
- **Chance de caber por amostragem com semente fixa** (log-normal pelo p50/p90 do motor): determinística, sem dependência nova (gerador SplitMix64 próprio).
- **`ToolOutput::SuggestUpgrades` passa a levar o `UpgradeReport`**, para o agente ver o mesmo plano que o painel (comentário da issue). A #66 ainda não está na `main`; o ajuste lá é trocar o tipo do valor.
- **Último item checado guardado em `upgrades.rs`** até a #63 trazer o `last_check` compartilhado; aí `remember_check` sai e o módulo lê o `last_check`.
