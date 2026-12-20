## MODIFIED Requirements

### Requirement: Rotas da UI

A UI SHALL ser Svelte 5 sem SvelteKit, com rotas em `src/lib/routes.ts`: abas `character`, `price`, `guide`, `wealth`, `settings` e sub-telas `craft`, `agent`, `filter` com "Voltar" (aba acesa: a de origem). As rotas antigas `build` e `upgrades` SHALL cair em `character`. Navegar MUST NOT disparar ação de servidor. Um novo `check` SHALL abrir Preço e limpar o histórico.

Código: `src/lib/routes.ts`, `src/lib/nav.svelte.ts`, `src/App.svelte`

#### Scenario: Novo price check com a visão Build aberta

- **WHEN** a aba Personagem (sub-aba Build) está aberta e chega um evento `check`
- **THEN** a aba Preço abre com o resultado do price check e o histórico fica vazio

#### Scenario: Rota antiga do Rust

- **WHEN** chega o evento `open-build` (clique num ícone de slot do inventário)
- **THEN** a aba Personagem abre na sub-aba Build

#### Scenario: Craft vindo do Preço

- **WHEN** o jogador clica em "Craftar" no resultado do preço
- **THEN** a sub-tela de craft abre com "Voltar", a aba Preço continua acesa, e "Voltar" retorna ao resultado

#### Scenario: Aba Craft sem alvo

- **WHEN** o jogador clica na aba Craft sem estar num plano
- **THEN** a tela mostra as origens (último item checado, espaço da build, item personalizado) e nenhum plano roda até ele escolher

## ADDED Requirements

### Requirement: Cinco abas

O overlay SHALL ter exatamente cinco abas, nesta ordem e com ícone e rótulo: Personagem, Preço, Guia, Riqueza e Ajustes. O Craft MUST NOT ser aba: SHALL ser uma ação "Craftar" de Equip., de Melhorias e do resultado do Preço. O botão de engrenagem do cabeçalho MUST NOT existir (Ajustes é aba). O evento `open-settings` do tray SHALL abrir Ajustes.

Código: `src/App.svelte`, `src/lib/tabs/`

#### Scenario: Barra de abas

- **WHEN** o overlay abre
- **THEN** a barra mostra Personagem, Preço, Guia, Riqueza e Ajustes, e nenhuma aba Craft, Melhorias ou Assistente

#### Scenario: Craftar a partir de Equip.

- **WHEN** o jogador está em Personagem › Equip. e clica em "Craftar"
- **THEN** a sub-tela de craft abre com "Voltar"

### Requirement: Assistente no cabeçalho

O cabeçalho SHALL ter um botão "IA" que abre o assistente (`AgentPanel`) como sub-tela; um segundo clique ou "Voltar" SHALL voltar à tela anterior. Abrir o assistente MUST NOT enviar nada ao provedor: a pergunta pré-preenchida só é enviada no clique do jogador.

Código: `src/App.svelte`

#### Scenario: Abrir e fechar

- **WHEN** o jogador está em Riqueza e clica em "IA" duas vezes
- **THEN** o assistente abre e depois fecha, voltando a Riqueza

### Requirement: Faixa do personagem

Sob o cabeçalho, em toda tela, o overlay SHALL mostrar a faixa do perfil ativo: emblema com anel de nível, nome, ascendência, liga e "Trocar". Sem perfil ativo, SHALL mostrar "Sem personagem" em brasa e, fora da aba Personagem, "Escolher". Problemas do log SHALL ser avisados logo abaixo. A faixa MUST NOT mostrar dados de outro personagem.

Código: `src/lib/shell/CharacterStrip.svelte`, `src/lib/shell/Emblem.svelte`

#### Scenario: Personagem ativo

- **WHEN** o perfil ativo é Fenrir, Deadeye nível 87, em Dawn of the Hunt
- **THEN** a faixa mostra o emblema "DE" com o anel a 87% e o badge 87, "Fenrir", os chips "Deadeye" e "Dawn of the Hunt" e "Trocar"

#### Scenario: Sem personagem

- **WHEN** não há perfil ativo e o jogador está na aba Guia
- **THEN** a faixa mostra "Sem personagem" em brasa e "Escolher", que abre o seletor

### Requirement: Desfazer

Toda remoção ou edição do jogador SHALL mostrar "<o que aconteceu> [Desfazer]" por 8 segundos no rodapé do painel; "Desfazer" SHALL reverter a ação sem perda (o que o backend não sabe reverter é adiado até o aviso fechar). SHALL haver um aviso por vez, pausado com o ponteiro ou o foco nele. Confirmação em dois passos MUST NOT ser usada para o que pode ser desfeito.

Código: `src/lib/undo.svelte.ts` (`offerUndo`, `runUndo`, `dismissUndo`, `holdUndo`), `src/lib/ui/UndoToast.svelte`

#### Scenario: Desfazer uma remoção

- **WHEN** o jogador remove a gema Pierce da build e clica em "Desfazer" no aviso "Pierce removida"
- **THEN** a gema volta e o aviso fecha

#### Scenario: Aviso expira

- **WHEN** o jogador arquiva um personagem e não clica em nada por 8 segundos
- **THEN** o aviso fecha e o personagem continua arquivado

### Requirement: Escala tipográfica e controles

As telas redesenhadas SHALL usar os tokens de `src/theme.css`, em rem: corpo ≥ 16 px, secundário ≥ 14 px (raro) e números-chave de 28 a 56 px. Cada tela SHALL ter no máximo um botão principal (`.x-btn`), com ≥ 44 px de altura. O estado SHALL aparecer por ícone, cor e badge, com pouco texto, na linguagem escura e dourada.

Código: `src/theme.css` (tokens e primitivas `.x-*`)

#### Scenario: Texto ampliado

- **WHEN** o jogador põe "Tamanho do texto" em 130%
- **THEN** o corpo passa a 20,8 px e os números-chave crescem na mesma proporção

### Requirement: Ícones de interface

Os ícones de interface SHALL ser os do Lucide copiados para `src/lib/ui/lucide.ts` e desenhados por `src/lib/ui/LucideIcon.svelte`, sem pacote npm; o `NOTICE` MUST trazer a licença ISC do Lucide e a MIT do Feather. A interface MUST NOT usar arte da GGG além dos ícones de item e moeda que o backend já serve.

Código: `src/lib/ui/lucide.ts`, `src/lib/ui/LucideIcon.svelte`, `NOTICE`

#### Scenario: Ícone da aba

- **WHEN** a barra de abas é desenhada
- **THEN** cada aba tem o seu ícone Lucide (user-round, coins, map, chart-pie, settings) e o rótulo

### Requirement: Isolamento por personagem

Build, equipamento, melhorias, guia e riqueza por personagem SHALL aparecer só com um personagem ativo. Sem ele, a aba Personagem SHALL mostrar só a escolha do personagem ("Quem é você?") e as outras abas por personagem SHALL apontar para ela; MUST NOT aparecer build, custo ou equipamento de outro personagem.

Código: `src/lib/tabs/CharacterTab.svelte`, `src/lib/BuildPanel.svelte`, `src/lib/tabs/GuideTab.svelte`, `src/lib/tabs/WealthTab.svelte`

#### Scenario: Sem personagem na aba Personagem

- **WHEN** não há perfil ativo e o jogador abre Personagem
- **THEN** só a escolha do personagem aparece, sem sub-abas e sem build

### Requirement: Tela Personagem

A aba Personagem SHALL ter as sub-abas Resumo, Build, Equip. e Melhorias. Resumo SHALL mostrar a próxima melhoria com o botão principal "Ver anúncios" e a grade dos 10 slots com preço e estado. Melhorias SHALL listar as melhorias por ganho por div no orçamento. "Trocar" SHALL marcar o ativo e arquivar com desfazer.

Código: `src/lib/tabs/CharacterTab.svelte` e os painéis do bloco A

#### Scenario: Próxima melhoria

- **WHEN** a build tem melhorias e o jogador abre Personagem › Resumo
- **THEN** o primeiro cartão é a próxima melhoria com "Ver anúncios"

### Requirement: Tela Preço

A aba Preço SHALL mostrar, com um item checado, o nome, a base e o iLvl, o preço em destaque com a faixa e a confiança, o veredito para a build ativa ("Melhor que <slot> +ganho") e o botão principal "Ver anúncios · N", com as ações rotuladas Filtros, Craftar e "Usar no <slot>". Sem item, SHALL mostrar "Mouse no item + F2" e os itens recentes, que reabrem o resultado guardado num clique sem nova busca.

Código: `src/lib/tabs/PriceTab.svelte` e os painéis do bloco B

#### Scenario: Preço vazio

- **WHEN** o overlay abre sem nenhum F2 nesta sessão
- **THEN** a aba Preço mostra "Mouse no item + F2" e os itens recentes, se houver

### Requirement: Tela Guia

A aba Guia SHALL abrir no cartão "Você está aqui" da zona atual, com linhas inteiras clicáveis (marcar e desmarcar), as próximas três zonas e as concluídas recolhidas, com o botão principal "Zona concluída"; SHALL ter Campanha e Níveis da build, abrindo sozinha em Níveis da build quando a campanha já terminou; "Recomeçar o guia" SHALL oferecer desfazer.

Código: `src/lib/tabs/GuideTab.svelte` e os painéis do bloco C

#### Scenario: Marcar um passo

- **WHEN** o jogador clica na linha "Waypoint" do cartão "Você está aqui"
- **THEN** o passo fica marcado; um novo clique desmarca

### Requirement: Guia por personagem

O desfazer de uma ação do guia SHALL valer só para o personagem da ação: com outro personagem ativo, "Desfazer" MUST NOT mexer nas marcas dele. Se o perfil da ação não existe mais, "Desfazer" não faz nada. Sem personagem ativo, Níveis da build SHALL mostrar só o botão de escolher o personagem.

Código: `src/lib/guide/undoBinding.ts`, `src/lib/guide/Campaign.svelte`, `src/lib/GuidePanel.svelte`, `src/lib/tabs/GuideTab.svelte`

#### Scenario: Desfazer depois de trocar de personagem

- **WHEN** o jogador clica em "Zona concluída" com Lyra, troca para Fenrir e clica em "Desfazer"
- **THEN** nenhuma marca de Fenrir muda e a zona de Lyra continua concluída

#### Scenario: Níveis da build sem personagem

- **WHEN** não há personagem ativo e o jogador abre Níveis da build
- **THEN** só aparece a escolha do personagem, sem passos de outra build

#### Scenario: Desfazer o recomeço de um perfil arquivado

- **WHEN** o jogador recomeça o guia de Lyra, arquiva Lyra e clica em "Desfazer"
- **THEN** nada volta: o recomeço vale e nenhuma marca de outro personagem muda

### Requirement: Tela Riqueza

A aba Riqueza SHALL mostrar o escopo rotulado ("Liga" ou "<personagem>"), o total em destaque com a variação de 7 dias, o gráfico, só as moedas que o jogador tem e o equipamento na mesma unidade, com o botão principal "Contar moedas"; sem personagem ativo, o escopo por personagem MUST NOT aparecer.

Código: `src/lib/tabs/WealthTab.svelte` e os painéis do bloco B

#### Scenario: Só as moedas que ele tem

- **WHEN** o jogador tem Divine e Exalted e nenhuma outra moeda contada
- **THEN** a lista mostra só Divine, Exalted e o equipamento

### Requirement: Tela Ajustes

A aba Ajustes SHALL ter, no topo, uma grade 3×2 de seções, cada uma com ícone e rótulo (Geral, Atalhos, No jogo, Privacidade, IA, Sobre), a seção aberta destacada e ligada à rota (`section`). Geral SHALL começar pela Liga. Atalhos SHALL listar cada atalho com o que ele faz e a tecla, e agrupar o que acontece "Com F2". Privacidade SHALL juntar a telemetria e os avisos de "envia dados". Tudo SHALL salvar na hora.

Código: `src/lib/tabs/SettingsTab.svelte` e os painéis do bloco C

#### Scenario: Liga primeiro

- **WHEN** o jogador abre Ajustes
- **THEN** a seção Geral abre e o primeiro campo é a Liga

#### Scenario: Grade de seções

- **WHEN** o jogador toca em "Atalhos" na grade de seções
- **THEN** a grade marca Atalhos e a tela lista cada atalho com a sua tecla, sem sair da aba
