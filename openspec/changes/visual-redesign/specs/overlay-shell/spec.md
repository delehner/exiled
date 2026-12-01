## ADDED Requirements

### Requirement: Números e estados à primeira vista

Os painéis SHALL mostrar o número que responde à pergunta do jogador em destaque e os estados como chips, barras ou ícones, com explicações longas atrás de um botão (i). Cor MUST NOT ser o único sinal, e todo gráfico SHALL ter alternativa em texto.

Código: `src/lib/BigNumber.svelte`, `src/lib/Chip.svelte`, `src/lib/InfoTip.svelte`, `src/lib/RangeBar.svelte`, `src/lib/StackedBar.svelte`

#### Scenario: Nota atrás do (i)

- **WHEN** o jogador aciona o (i) ao lado de um título
- **THEN** a nota abre logo abaixo, o botão passa a `aria-expanded="true"` e Escape a fecha

#### Scenario: Estado sem depender da cor

- **WHEN** um chip mostra risco, necessidade de melhoria ou aviso
- **THEN** ele traz uma palavra ou um glifo além da cor

### Requirement: Craft: comprar ou craftar

A visão Craft SHALL mostrar "comprar" e "craftar" como dois números grandes lado a lado, destacando o mais barato com uma etiqueta e a diferença percentual quando os dois preços são conhecidos e o craft é realista.

Código: `src/lib/CraftPanel.svelte`, `src/lib/BigNumber.svelte`

#### Scenario: Craftar compensa

- **WHEN** o custo esperado do melhor plano é menor que o menor preço de compra
- **THEN** o lado "Craftar" é destacado como o mais barato e aparece a porcentagem a menos em média

### Requirement: Craft: cartões de plano

Cada plano SHALL mostrar o custo grande, o risco em chip com palavra, os ícones dos passos, as chances em chips e uma barra de faixa p10–p90 com mediana, média e preço de compra, todas na mesma escala logarítmica entre os planos; "Ver passos" SHALL abrir o diagrama e os passos escritos.

Código: `src/lib/CraftPanel.svelte`, `src/lib/RangeBar.svelte`

#### Scenario: Planos na mesma escala

- **WHEN** a visão lista mais de um plano
- **THEN** as barras de faixa usam a mesma escala logarítmica e marcam o preço de compra

### Requirement: Craft: notas atrás do (i) e mods em chips

Notas de método, dados de teste, antigos ou parciais, estatísticas fora dos dados e preços ausentes SHALL ficar atrás de um (i), com um chip de aviso visível quando os dados não forem reais ou atuais. Os mods SHALL aparecer como chips: cheio e verde para o que já está na base, tracejado para o que o plano adiciona.

Código: `src/lib/CraftPanel.svelte`, `src/lib/CraftCompare.svelte`, `src/lib/CraftFlow.svelte`

#### Scenario: Dados de teste

- **WHEN** os dados de criação são os de teste embutidos
- **THEN** um chip de aviso aparece junto do (i), cuja nota explica que os números não são reais

### Requirement: Build: equipamento como boneco

A visão Build SHALL mostrar o equipamento numa grade de espaços, cada um com ícone ou glifo, nome, preço do nível escolhido e, com preço da build, borda colorida e de uma a três setas para a necessidade de melhoria; espaços vazios SHALL ser tracejados. Clicar num espaço SHALL abrir o detalhe dele.

Código: `src/lib/BuildCostPanel.svelte`, `src/lib/SlotGrid.svelte`

#### Scenario: Detalhe do espaço

- **WHEN** o jogador clica num espaço com item
- **THEN** abre o detalhe com o nome do item, a necessidade de melhoria em palavras, os três preços e os botões Melhorias e Craft

### Requirement: Build: total e custo por espaço

A visão Build SHALL mostrar o total em destaque, uma alternância Econômico/Recomendado/Ideal que reprecifica o boneco e uma barra empilhada com um trecho por espaço. A necessidade de melhoria SHALL vir das sugestões de melhoria já calculadas (nenhuma busca nova) e ser "desconhecida" sem preço da build.

Código: `src/lib/BuildCostPanel.svelte`, `src/lib/StackedBar.svelte`

#### Scenario: Trocar o nível

- **WHEN** o jogador escolhe "Ideal"
- **THEN** o total, o preço de cada espaço e a barra empilhada passam a mostrar o nível ideal

### Requirement: Upgrades: gasto e ganho em barras

A visão Upgrades SHALL mostrar o investimento do plano em destaque, com chips de ganho e de chance de caber no orçamento, uma barra empilhada com um trecho por melhoria e o ganho de cada sugestão como seta com barra proporcional; a explicação do cálculo SHALL ficar atrás de um (i).

Código: `src/lib/UpgradesPanel.svelte`

#### Scenario: Investimento do plano

- **WHEN** o plano de investimento tem passos
- **THEN** o gasto aparece em destaque e a barra empilhada tem um trecho por melhoria

### Requirement: Upgrades: estatísticas em barras

Cada estatística que uma sugestão muda SHALL aparecer como barra com o valor atual, o do candidato e a meta, sempre com os números ao lado.

Código: `src/lib/StatBullet.svelte`, `src/lib/UpgradesPanel.svelte`

#### Scenario: Meta atingida

- **WHEN** o valor do candidato alcança a meta da build para uma estatística
- **THEN** a barra fica verde e mostra o glifo de confirmado além dos números

### Requirement: Wealth: números-chave

A visão Wealth SHALL mostrar total, moedas e equipamento como números grandes com a variação desde o registro anterior (seta e sinal) e o histórico recolhido num disclosure.

Código: `src/lib/WealthPanel.svelte`

#### Scenario: Variação da riqueza

- **WHEN** há dois ou mais registros na liga
- **THEN** cada número-chave mostra a diferença para o registro anterior com seta e sinal

### Requirement: Guide: passos com ícone e progresso

A visão Guide SHALL mostrar cada passo com o nível num selo e o ícone do tipo (passiva, ascendência, gema, equipamento, nota), a barra de progresso dos passos e a dica do Build Planner atrás de um (i).

Código: `src/lib/GuidePanel.svelte`

#### Scenario: Passo de gema

- **WHEN** um passo troca uma gema
- **THEN** ele mostra o selo de nível e o ícone de gema, com o nome do tipo como texto alternativo

### Requirement: Assistant: status e perguntas sugeridas

A visão Assistant SHALL mostrar chips de status (chave, busca no trade, compartilhamento de nível e zona), perguntas sugeridas quando o chat está vazio e as ferramentas usadas como chips pela origem. Uma pergunta sugerida SHALL só preencher a caixa de mensagem, nunca enviar.

Código: `src/lib/AgentPanel.svelte`

#### Scenario: Pergunta sugerida

- **WHEN** o jogador aciona uma pergunta sugerida
- **THEN** o texto vai para a caixa de mensagem e nada é enviado até ele acionar Enviar

### Requirement: Settings: ajuda sob demanda e marcas de privacidade

A visão Settings SHALL deixar o texto de ajuda de cada opção atrás de um (i) ao lado do controle, marcar as opções que enviam dados com "envia dados" e as que só leem localmente com "somente local" (glifo e palavra) e oferecer uma barra para saltar entre as seções.

Código: `src/lib/SettingsPanel.svelte`, `src/lib/AssistantSettings.svelte`, `src/lib/Setting.svelte`

#### Scenario: Ajuda de uma opção

- **WHEN** o jogador aciona o (i) de uma opção
- **THEN** o texto de ajuda dela abre logo abaixo do controle

### Requirement: Cabe de 340 a 520 px e respeita movimento reduzido

Todos os painéis redesenhados SHALL caber em qualquer largura de 340 a 520 px sem rolagem horizontal, e as animações novas SHALL parar com `prefers-reduced-motion`.

Código: `src/lib/*.svelte`, `src/theme.css`

#### Scenario: Largura mínima

- **WHEN** a janela do overlay mede 340 px
- **THEN** nenhum painel redesenhado tem rolagem horizontal
