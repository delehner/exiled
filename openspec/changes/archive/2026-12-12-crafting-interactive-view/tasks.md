## 1. Dados do plano

- [x] 1.1 `domain::FlowStep`/`FlowMod` e `CraftPlanSummary::{flow, cost_quantiles}`; `p10` preenchido
- [x] 1.2 `crafting::flow`: fluxo da árvore de estratégia com as figuras por passo da simulação (`Trace`), pool de mods do primeiro passo aleatório
- [x] 1.3 Teste de `crafting` (ids, profundidade, alcance, fim das tentativas somando 1)

## 2. Tela

- [x] 2.1 Diagrama com nós focáveis, detalhe por passo, cartão de "porquê"
- [x] 2.2 Gráfico de distribuição de custo na unidade escolhida
- [x] 2.3 Comparação item vs alvo
- [x] 2.4 Textos nos 7 catálogos; só tokens do tema; abas Diagrama / Passos escritos

## 3. Verificação

- [x] 3.1 Teste dos helpers puros (`craftFlow`), `npm run check && npm run build && npm test`
- [x] 3.2 Capturas no preview em tamanho normal e pequeno, en e pt-BR
