## Why

Depois de testar o build 1.0, o Denilson avaliou que a tela de craft "tem pouco texto e é difícil de entender sem um diagrama" e pediu algo mais interativo. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Cada plano de craft aberto passa a ter um **diagrama de passos** vertical: base, cada passo (currency, essência, presságio, ossos de profanação) e o item alvo, com o caminho feliz em destaque e os ramos de "se errar" tracejados. Cada nó mostra o nome, a chance de acertar um mod do alvo, os usos por tentativa e o custo do passo.
- Clicar (ou Enter, ou Tab/setas) num nó abre um cartão com o **porquê** do passo em palavras simples, as chances do passo, os mods que ele pode adicionar (com a chance de cada um, os mods do alvo marcados) e o que um erro significa.
- **Distribuição de custo**: histograma do custo total simulado, com a cauda barata (p10), a mediana, a média (valor esperado) e a cauda cara (p90), na unidade escolhida no `UnitSelect`.
- **Item vs alvo**: cada mod do alvo marcado como já presente na base (fraturado) ou adicionado pelo plano, com o passo que o adiciona.
- O `domain::CraftPlanSummary` ganha `flow` (passos do diagrama) e `cost_quantiles` (19 percentis), e `p10` passa a vir preenchido; o crate `crafting` gera o fluxo da mesma árvore de estratégia que foi precificada, com as figuras por passo da simulação já existente (sem simulação extra). A política ótima (tabela de estados) não tem fluxo: a tela diz isso e mostra só o gráfico de custo e os mods.
- Textos novos nos 7 catálogos de idioma; só tokens de `src/theme.css`; sem dependência nova (SVG e Svelte).

## Capabilities

### Modified Capabilities

- `crafting-ui-integration`: diagrama, detalhe por passo, gráfico de custo e comparação de mods (requisitos adicionados abaixo).

## Impact

- `crates/domain/src/craft.rs`, `crates/crafting/src/{flow,evaluate,strategy,guide,engine,domain}.rs`, `crates/crafting/src/strategies/optimize.rs`, `src/lib/{CraftPanel,CraftPlanView,CraftFlow,CraftCostChart,CraftCompare,CraftIcon}.svelte`, `src/lib/craftFlow.ts`, `src/lib/domain.ts`, 7 catálogos de i18n, mock do `design/preview`.
- Inegociáveis: nada é lido do jogo nem enviado a ele; nenhuma requisição nova (os números vêm do plano já calculado, sem trade). Sem dependência nova. A semântica dos planos não muda (mesmos custos, mesmas chances): `Spec: crafting-ui-integration/Estratégias ranqueadas` segue valendo.
