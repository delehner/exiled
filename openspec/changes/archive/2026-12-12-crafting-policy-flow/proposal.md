## Why

O Denilson testou o build 1.0 com a Gemini Crossbow (base fraturada). O melhor plano, a política ótima do MDP, não mostrava nada útil: "este plano é uma tabela de estados, não há diagrama", p50 e p90 vazios ("—"), "risco desconhecido", e logo abaixo planos simulados de 408 mil divines, absurdos ao lado de 299, mostrados com o mesmo peso. Havia ainda "contados como grátis (sem preço): ..." repetido embaixo de cada plano e "(index: HTTP 404)" em texto técnico cru. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- **Diagrama da política ótima.** O planejador simula tentativas da política a partir do estado inicial (cada tentativa vai de uma base nova até acertar ou recomeçar), dentro do orçamento de tempo que já existe, e monta o fluxo do caminho que mais leva ao alvo: a sequência de ações com a chance, os usos e o custo de cada passo. Em cada decisão mostra os ramos ("se ganhar um mod do alvo → X; se nada mudar → Y; se perder → Z") e junta os ramos raros (menos de 5%) em "outros casos". Os números ficam marcados como aproximados quando houve poucas tentativas ou poucos acertos.
- **p10, p50, p90 e o gráfico de custo da política.** Saem da mesma simulação, que amostra o custo total de um craft como um número geométrico de tentativas falhas mais uma que acerta (uma política que precisa de dezenas de milhares de tentativas não estoura o limite de ações por craft). "Comprar vs craftar" e o gráfico passam a mostrá-los. A chance por tentativa e o número esperado de tentativas também vêm dela.
- **Planos absurdos escondidos.** Planos que custam mais de 20 vezes o melhor saem da lista principal e ficam atrás de um botão "Mostrar N planos muito mais caros", com uma nota curta.
- **Preço da base.** "Contados como grátis (sem preço): X" vira "Preço não incluído (sem preço encontrado): X" e aparece uma vez, no alto, quando é igual para todos os planos.
- **Dados antigos.** "(index: HTTP 404)" vira "Usando dados de criação de <data>; ainda não há dados mais novos online." O detalhe técnico continua só no log (`DataOrigin::Stale` ganha `since`, a data do arquivo em cache).
- **Risco desconhecido** deixa de aparecer; os níveis conhecidos passam a ser traduzidos.
- Textos novos nos 7 catálogos de idioma; sem dependência nova; sem mudar a fonte base nem o `theme.css`.

## Capabilities

### Modified Capabilities

- `crafting-ui-integration`: fluxo da política, figuras da política, planos muito mais caros, preço não incluído, aviso de dados antigos e risco (requisitos adicionados abaixo; o texto "a política ótima não tem diagrama" da change `crafting-interactive-view` deixa de valer).

## Impact

- `crates/crafting/src/{mdp,flow,remote,lib}.rs`, `crates/crafting/src/strategies/{optimize,policy}.rs`, `crates/domain/src/craft.rs`, `src/lib/{CraftPanel,CraftFlow,CraftPlanView,CraftIcon}.svelte`, `src/lib/domain.ts`, 7 catálogos de i18n, mock do `design/preview`.
- Inegociáveis: nada é lido do jogo nem enviado a ele; nenhuma requisição nova. O tempo total do planejador continua limitado pelo orçamento (20 s no app); a simulação da política usa até 1 s depois de resolvida, dentro dele. Os custos e as chances dos planos de estratégia não mudam; para a política, p10, p50, p90, os percentis, a chance por tentativa e o número esperado de tentativas passam a vir da simulação por tentativas (antes ficavam vazios ou eram simulados por craft). `Spec: crafting-ui-integration/Estratégias ranqueadas` segue valendo.
