## ADDED Requirements

### Requirement: Total em destaque com troca Ex ⇄ Div

A aba Wealth SHALL mostrar no topo, em destaque, o total do último registro da liga selecionada (moedas + equipamento), com uma troca compacta entre Exalted Orb e Divine Orb: dois botões com o ícone de cada moeda, `aria-pressed` e acessíveis por teclado. A escolha SHALL ser a preferência de unidade da view `wealth` (`set_view_unit`); uma unidade salva que não seja Exalted ou Divine SHALL ser lida como Exalted.

Código: `src/lib/WealthPanel.svelte`, `src/lib/moneyStore.svelte.ts` (`setUnit`)

#### Scenario: Trocar para divines

- **WHEN** o último registro de Forbidden Rites vale 2.188 ex, com o divine a 260 ex nesse registro, e o jogador clica no botão do Divine Orb
- **THEN** o total aparece como 8,42 div, o botão do Divine fica pressionado e a escolha continua ao reabrir o app

### Requirement: Conversão só pela taxa da liga selecionada

A conversão do Wealth MUST usar só taxas da liga selecionada (o preço do divine de cada registro, ou as taxas atuais quando forem dessa liga), nunca as de outra liga. Sem taxa, os valores SHALL ficar na unidade em que foram avaliados e a troca SHALL ficar desabilitada com uma dica; convertidos, uma dica SHALL dizer de que liga é a taxa.

Código: `src/lib/WealthPanel.svelte` (`inUnit`, `rateOk`, `shownUnit`)

#### Scenario: Sem taxa da liga

- **WHEN** os registros da liga selecionada não têm preço do divine e as taxas carregadas são de outra liga
- **THEN** o total aparece em exalteds, os dois botões ficam desabilitados e uma dica diz que falta a taxa dessa liga

### Requirement: Mesma unidade em toda a aba

Gráfico, blocos, variações e histórico do Wealth SHALL seguir a unidade do total. Em divines, os valores SHALL ter 1 a 2 casas decimais; em exalteds, nenhuma acima de 100.

Código: `src/lib/WealthPanel.svelte`, `src/lib/Money.svelte` (`fineDivines`)

#### Scenario: Gráfico em divines

- **WHEN** o jogador escolhe Divine Orb
- **THEN** as três linhas do gráfico, os blocos de moedas e equipamento e o histórico passam a divines, com 1 a 2 casas
