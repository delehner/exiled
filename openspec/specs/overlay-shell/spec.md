# overlay-shell Specification

## Purpose

Casca do overlay no Tauri 2: a janela sempre no topo, o ícone no tray e seu menu, mostrar/esconder, click-through, as configurações em `settings.json` e o painel de configurações, o aviso de não afiliação e a UI em Svelte 5 (sem SvelteKit).

## Requirements

### Requirement: Janela do overlay

O app SHALL ter uma única janela `overlay` de 380×560, sem decoração, transparente, sempre no topo, fora da barra de tarefas, sem redimensionar, oculta e sem foco ao iniciar. Ao ser mostrada, SHALL ficar perto da borda direita do monitor atual (24 px da borda, a um terço da altura). Esc ou × MUST escondê-la.

Código: `src-tauri/tauri.conf.json` (`app.windows`), `src-tauri/src/lib.rs` (`show_near_right_edge`, `hide_overlay`), `src/App.svelte` (`onKey`)

#### Scenario: Esc esconde

- **WHEN** o overlay está visível com foco e o jogador pressiona Esc
- **THEN** a janela fica oculta

### Requirement: Mostrar sem tirar o foco do jogo

O atalho de mostrar/esconder SHALL alternar a visibilidade do overlay; ao mostrar pelo atalho ou por um price check, o overlay MUST NOT tomar o foco do jogo. Só o tray SHALL mostrar o overlay com foco, porque o jogador está fora do jogo.

Código: `src-tauri/src/lib.rs` (`on_toggle_overlay`, `price_check`, `show_from_tray`)

#### Scenario: Atalho de mostrar com o jogo em primeiro plano

- **WHEN** o jogo está em primeiro plano e o jogador pressiona F3
- **THEN** o overlay aparece e o jogo continua com o foco

### Requirement: Click-through

O atalho de click-through SHALL alternar se a janela ignora o mouse (começa desligado), avisar a UI pelo evento `click-through` e a UI SHALL mostrar o selo `click-through` enquanto ligado. Mostrar o overlay pelo tray MUST desligar o click-through para o painel ficar clicável.

Código: `src-tauri/src/lib.rs` (`on_toggle_click_through`, `show_from_tray`), `src/App.svelte`

#### Scenario: Ligar e abrir pelo tray

- **WHEN** o jogador liga o click-through com F4 e depois escolhe **Show overlay** no tray
- **THEN** o click-through é desligado, o evento `click-through` traz `false` e o selo some

### Requirement: Ícone e menu do tray

O app SHALL criar um ícone no tray cujo clique esquerdo mostra o overlay e cujo menu tem, nesta ordem: **Show overlay**, **Settings** (mostra o overlay e abre as configurações), **Check for updates**, **Open log folder**, os atalhos indisponíveis (desativados) e **Quit**. Sem tray, o app MUST continuar funcionando pelos atalhos.

Código: `src-tauri/src/lib.rs` (`build_tray`, `tray_menu`, `on_tray_menu`, `refresh_tray`)

#### Scenario: Settings pelo tray

- **WHEN** o jogador escolhe **Settings** no menu do tray
- **THEN** o overlay aparece com foco e a UI recebe o evento `open-settings` e abre o painel

#### Scenario: Falha ao criar o tray

- **WHEN** a criação do ícone do tray falha
- **THEN** o erro vai para o log como aviso e o app segue rodando

### Requirement: Configurações em settings.json

As configurações SHALL ficar em `settings.json` no diretório de configuração do app, com os campos `trade_enabled` (false), `trade_range_pct` (10, limitado a 1..=50), `log_enabled` (false), `log_path` (null = automático), `league` (null = atual do poe2scout), `copy_item` (true), `copy_item_notice_seen` (false), `hotkeys` e `hotkey_defaults_version` (2).

Código: `src-tauri/src/settings.rs` (`Settings`, `Default`, teste `serialized_shape_and_defaults`)

#### Scenario: Arquivo parcial

- **WHEN** o arquivo tem só `{"trade_enabled":true}`
- **THEN** os demais campos recebem os padrões, por exemplo `trade_range_pct` 10

### Requirement: Carregar e salvar com segurança

Arquivo ausente, ilegível ou inválido SHALL resultar nos padrões (com aviso no log, exceto ausente). Salvar MUST ser atômico (arquivo temporário e rename) e serializado, e SHALL normalizar: faixa limitada, caminho do log e liga em branco = automático, atalhos verificados e canônicos. Depois de dispensado, o aviso de cópia MUST continuar dispensado.

Código: `src-tauri/src/settings.rs` (`load`, `save`, `validated`, `validated_from_ui`), `src-tauri/src/lib.rs` (`set_settings`)

#### Scenario: JSON inválido

- **WHEN** `settings.json` não é JSON válido
- **THEN** o app usa os padrões e registra `settings file is invalid, using defaults`

#### Scenario: Faixa fora do limite

- **WHEN** a UI salva `trade_range_pct` 80
- **THEN** o valor salvo é 50

### Requirement: Aplicar mudanças ao salvar

Ao salvar, o app SHALL aplicar só o que mudou: liga no pricer, reinício do leitor do log quando `log_enabled` ou `log_path` mudam, novo registro dos atalhos quando mudam, e o aquecimento da lista de stats do trade quando o trade é ligado. Com duas gravações rápidas, a última MUST prevalecer.

Código: `src-tauri/src/lib.rs` (`set_settings`, `warm_up_trade`), `src-tauri/src/league.rs`, `src-tauri/src/game_log.rs`

#### Scenario: Ligar o trade

- **WHEN** o jogador liga "Price rares with the trade site"
- **THEN** a lista de stats do trade é baixada em segundo plano, sem nenhuma busca de item

### Requirement: Painel de configurações

O painel SHALL oferecer: trade, faixa ±%, liga, log do jogo, os atalhos, "Copy the item for me", "Vendor search hotkey" (desligada por padrão, com a tecla e a nota do que envia), "F2 abre" e "Ícones no inventário". Uma falha ao salvar MUST restaurar os valores anteriores e mostrar o erro.

Código: `src/lib/SettingsPanel.svelte`, `src-tauri/src/hud.rs` (`toast`), `src-tauri/src/lib.rs` (`set_settings`)

#### Scenario: Salvamento recusado

- **WHEN** o backend recusa a gravação
- **THEN** o painel volta aos valores anteriores e mostra `Could not save settings: <motivo>`

#### Scenario: Ligar o atalho do vendedor

- **WHEN** o jogador marca "Vendor search hotkey"
- **THEN** `vendor_hotkey` é salvo como verdadeiro e os atalhos são registrados de novo, com F6

#### Scenario: Toast do aperto

- **WHEN** o jogador aperta F6 e a busca é enviada, ou não há build, ou não há termos ligados, ou o envio falha
- **THEN** o mini HUD mostra por 2–3 s, perto do cursor e sem tirar o foco do jogo, o toast que diz qual desses casos foi, e o overlay não abre

### Requirement: Aviso único do Copy the item for me

Com `copy_item` ligado e `copy_item_notice_seen` falso, o overlay SHALL mostrar uma vez o aviso de que o atalho de price check pressiona Ctrl+C uma vez no jogo, até o jogador dispensá-lo; ao dispensar, `copy_item_notice_seen` MUST ser salvo como verdadeiro.

Código: `src/App.svelte` (`dismissCopyNotice`), `src-tauri/src/settings.rs` (`copy_item_notice_seen`)

#### Scenario: Primeira abertura depois da atualização

- **WHEN** um arquivo antigo sem `copy_item_notice_seen` é carregado e o overlay aparece
- **THEN** o aviso é mostrado até o jogador clicar em ×

### Requirement: Aviso de não afiliação

A UI do overlay MUST mostrar sempre o rodapé "Not affiliated with or endorsed by Grinding Gear Games." e o README MUST manter o aviso de não afiliação.

Código: `src/App.svelte` (`<footer>`), `README.md`

#### Scenario: Qualquer visão

- **WHEN** o overlay mostra qualquer visão (price check, build ou configurações)
- **THEN** o rodapé de não afiliação está visível

### Requirement: Rotas da UI

A UI SHALL ser Svelte 5 sem SvelteKit. As rotas entre features SHALL ser definidas em `src/lib/nav.svelte.ts` (`price`, `build`, `guide`, `upgrades`, `craft`, `wealth`, `agent`, `settings`), e navegar MUST NOT disparar ação de servidor. A rota `craft` SHALL ter aba própria na barra de abas e alvo opcional: sem alvo mostra a tela para escolher o que craftar, com alvo abre o plano.

Código: `src/lib/nav.svelte.ts`, `src/App.svelte`

#### Scenario: Novo price check com a visão Build aberta

- **WHEN** a visão Build está aberta e chega um evento `check`
- **THEN** a visão Build fecha e o resultado do price check aparece

#### Scenario: Aba Craft sem alvo

- **WHEN** o jogador clica na aba Craft sem estar num plano
- **THEN** a tela mostra as origens (último item checado, espaço da build, item personalizado) e nenhum plano roda até ele escolher

### Requirement: Identidade visual do site

O overlay e o launcher SHALL usar a identidade visual do site (`delehner/exiled-site`): paleta "gold & stone", títulos em Cinzel, moldura com cantos em ouro e botões "bronze plate", com cores, tipos e raios vindos dos tokens de `src/theme.css`. Nenhuma arte, logotipo ou fonte da Grinding Gear Games MUST ser usada.

Código: `src/theme.css`, `src/App.svelte`, `src/Launcher.svelte`, `src/lib/Icon.svelte`

#### Scenario: Price check

- **WHEN** um price check termina com preço
- **THEN** o preço aparece primeiro, em destaque, num cartão com a moldura do site e o nome do item na cor da raridade

### Requirement: Fonte dos títulos empacotada

A Cinzel SHALL ser empacotada no app com o texto da licença (SIL OFL 1.1) e MUST NOT ser baixada da rede.

Código: `src/theme.css` (`@font-face`), `public/fonts/cinzel-latin.woff2`, `public/fonts/Cinzel-OFL.txt`

#### Scenario: Sem rede para a fonte

- **WHEN** o overlay abre sem internet
- **THEN** os títulos aparecem em Cinzel, carregada dos arquivos do app

### Requirement: Legibilidade e acessibilidade do overlay

Todo texto do overlay SHALL ter contraste de pelo menos 4,5:1 sobre o fundo do painel, todo controle SHALL ter foco visível, e animações e transições SHALL ser desligadas com `prefers-reduced-motion`.

Código: `src/theme.css`, `src/App.svelte`

#### Scenario: Movimento reduzido

- **WHEN** o Windows pede movimento reduzido
- **THEN** o overlay não anima nem faz transições

#### Scenario: Navegação por teclado

- **WHEN** o jogador navega com Tab
- **THEN** o controle com foco tem um contorno visível em ouro claro

### Requirement: Tamanho do texto legível no jogo

O texto SHALL ser legível a olho nu dentro do jogo: o corpo mede 15 px, o texto secundário e as legendas medem no mínimo 13 px, e todos os tamanhos vêm de tokens em `rem` de `src/theme.css` (nenhum `px` solto em componente), para que a configuração "Tamanho do texto" os escale.

Código: `src/theme.css`, `src/App.svelte`

#### Scenario: Tamanho mínimo do texto

- **WHEN** o overlay abre com o tamanho de texto padrão (100%)
- **THEN** o texto do corpo mede 15 px e nenhum texto, nem o secundário, mede menos de 13 px

### Requirement: Idioma da interface

As configurações SHALL ter **Language** (`ui_language`) com inglês, português (Brasil), espanhol, russo, chinês simplificado, japonês e coreano. Vazio SHALL seguir o idioma do sistema, com inglês como reserva. A troca MUST valer na hora, sem reiniciar. Um valor desconhecido no arquivo MUST ser lido como vazio.

Código: `src/lib/i18n/index.svelte.ts`, `src-tauri/src/settings.rs` (`ui_language`), `src/lib/SettingsPanel.svelte`

#### Scenario: Troca de idioma

- **WHEN** o jogador escolhe "Português (Brasil)" em **Language**
- **THEN** abas, mensagens e o aviso de não afiliação com a GGG aparecem em português sem reiniciar o app

### Requirement: Catálogos completos

Todo idioma SHALL ter todas as chaves do catálogo em inglês, com os mesmos placeholders e as formas de plural que `Intl.PluralRules` pede para ele, e nenhum texto vazio. `npm test` MUST falhar se faltar algo. O aviso "Not affiliated with or endorsed by Grinding Gear Games" MUST existir em todos os idiomas.

Código: `src/lib/i18n/locales/`, `src/lib/i18n/i18n.test.mjs`

#### Scenario: Chave nova só em inglês

- **WHEN** uma chave é adicionada só ao `en.ts`
- **THEN** a verificação de tipos e o `npm test` falham

### Requirement: Mensagens do backend traduzidas

Vereditos de build, notas do vendedor e erros do pricing e da importação de build SHALL chegar à UI como código e parâmetros, além do texto em inglês, e a UI SHALL mostrá-los no idioma escolhido. Sem tradução para algum código, a UI MUST mostrar o texto em inglês; numa lista, toda em inglês. O agente MUST receber só o inglês.

Código: `crates/domain/src/text.rs`, `crates/pricing/src/lib.rs` (`ErrorCode`), `src/lib/i18n/text.ts`, `src/lib/i18n/errors.ts`

#### Scenario: Limite do trade em russo

- **WHEN** a UI está em russo e o trade responde com limite de requisições de 30 s
- **THEN** a mensagem aparece em russo com "30"

### Requirement: Guias e planos traduzidos

O guia da build, a parada do custo da build, os planos de crafting (nome, passos, notas, motivos de estratégia ignorada, notas do alvo) e os guias das melhorias SHALL seguir a mesma regra. Todo código MUST dizer, no catálogo em inglês, exatamente o texto em inglês que o acompanha.

Código: `crates/domain/src/catalog.rs`, `crates/crafting/src/texts.rs`

#### Scenario: Guia de crafting em japonês

- **WHEN** a UI está em japonês e o plano de crafting mostra os passos de uma estratégia
- **THEN** o nome da estratégia, os passos e as notas aparecem em japonês, com a numeração dos passos igual à do inglês

### Requirement: Números e nomes do jogo nas mensagens do backend

Custos e preços nas mensagens do backend SHALL chegar como números crus e ser formatados pela UI no idioma escolhido. Nomes de moedas, bases, únicos e gemas SHALL aparecer no idioma da UI quando o dicionário de texto de item desse idioma estiver carregado, e em inglês (o nome do jogo) quando não estiver.

Código: `crates/domain/src/catalog.rs` (`DECIMALS`), `src/lib/i18n/text.ts`, `src/lib/i18n/gameNames.svelte.ts`, `src-tauri/src/item_text.rs`

#### Scenario: Custo em português

- **WHEN** a UI está em português e um passo custa 4.2 div
- **THEN** o passo mostra "4,20 div"

### Requirement: Bandeja no idioma da interface

O menu e a dica da bandeja SHALL usar os rótulos que a UI envia no idioma dela, ao iniciar e a cada troca. Rótulo vazio, com mais de 120 caracteres ou sem `{keys}` onde ele é exigido MUST ser trocado pelo inglês.

Código: `src-tauri/src/hotkeys.rs` (`TrayLabels`), `src-tauri/src/lib.rs` (`set_tray_labels`), `src/App.svelte`

#### Scenario: Atalho indisponível em português

- **WHEN** a UI está em português e F2 não pôde ser registrado
- **THEN** o menu da bandeja mostra "F2 indisponível (usado por outro app)"

### Requirement: Escritas sem fonte embutida

Em russo, chinês, japonês e coreano o texto SHALL usar fontes do Windows que cobrem a escrita (Microsoft YaHei UI, Yu Gothic UI ou Meiryo UI, Malgun Gothic, Palatino Linotype para cirílico). Títulos MUST NOT misturar a Cinzel com glifos de outra fonte na mesma palavra.

Código: `src/theme.css`

#### Scenario: Título em japonês

- **WHEN** a UI está em japonês
- **THEN** o título "設定" usa a Yu Gothic UI, sem espaçamento de letras

### Requirement: Link de apoio só no clique

As configurações SHALL mostrar um link discreto "Support exiled ☕" que abre `https://buymeacoffee.com/delehner` no navegador padrão. O app MUST abrir a página somente em resposta ao clique do jogador, com URL fixa no Rust (nunca uma URL vinda da webview), e MUST NOT abrir a página sozinho, mostrar pop-up nem lembrete de apoio.

Código: `src/lib/SettingsPanel.svelte` (`openSupportPage`), `src-tauri/src/agent.rs` (`open_support_page`)

#### Scenario: Clique

- **WHEN** o jogador clica em "Support exiled ☕" nas configurações
- **THEN** a página abre no navegador padrão

#### Scenario: Sem clique

- **WHEN** o app inicia, atualiza ou fica aberto por qualquer tempo
- **THEN** nenhuma página de apoio é aberta e nenhum aviso de apoio aparece

### Requirement: Tamanho do texto

As configurações SHALL oferecer "Tamanho do texto" com os passos 90%, 100% (padrão), 115% e 130%. O overlay MUST aplicar a escolha na hora, escalando o `font-size` da raiz, e o app MUST salvá-la em `text_size_pct` no `settings.json`. Um arquivo sem o campo MUST carregar com 100%, e um valor que não é um dos passos MUST virar o passo mais próximo.

Código: `src/lib/SettingsPanel.svelte` (`onTextSize`), `src/lib/textSize.ts`, `src-tauri/src/settings.rs` (`text_size_pct`, `TEXT_SIZES`)

#### Scenario: Mudança na hora

- **WHEN** o jogador escolhe 130%
- **THEN** o texto do overlay cresce sem reiniciar e a escolha fica salva

#### Scenario: Arquivo antigo

- **WHEN** o `settings.json` não tem `text_size_pct`
- **THEN** o tamanho do texto é 100%

### Requirement: Números e estados à primeira vista

Os painéis SHALL mostrar o número que responde à pergunta do jogador em destaque e os estados como chips, barras ou ícones, com explicações longas atrás de um botão (i). Cor MUST NOT ser o único sinal, e todo gráfico SHALL ter alternativa em texto (a barra empilhada diz o total e as maiores partes e sempre preenche a largura toda).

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

A visão Build SHALL mostrar o total em destaque, uma alternância Econômico/Recomendado/Ideal e uma barra empilhada por espaço. A necessidade de melhoria SHALL vir do último relatório de melhorias em memória (`get_upgrade_needs`), sem nunca calcular, planejar, baixar ou buscar; sem relatório ou sugestão, SHALL ser "desconhecida", nunca "ok".

Código: `src/lib/BuildCostPanel.svelte`, `src/lib/StackedBar.svelte`, `src-tauri/src/upgrades.rs`

#### Scenario: Sem relatório de melhorias

- **WHEN** a visão Build abre e nenhum relatório de melhorias foi calculado
- **THEN** os espaços mostram necessidade "desconhecida" e nada é calculado nem buscado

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

A visão Assistant SHALL manter visível o texto do que é enviado ao provedor de IA, mostrar chips de status (chave, busca no trade, compartilhamento de nível e zona), perguntas sugeridas quando o chat está vazio e as ferramentas usadas como chips pela origem. Uma pergunta sugerida SHALL só preencher a caixa de mensagem, nunca enviar.

Código: `src/lib/AgentPanel.svelte`

#### Scenario: Pergunta sugerida

- **WHEN** o jogador aciona uma pergunta sugerida
- **THEN** o texto vai para a caixa de mensagem e nada é enviado até ele acionar Enviar

### Requirement: Settings: ajuda sob demanda e marcas de privacidade

A visão Settings SHALL manter visível, junto do controle e ligado por `aria-describedby`, o texto de toda opção que lê ou envia dados (log do jogo, assistente, busca no trade, nível e zona, lançador), marcada "envia dados" ou "somente local"; só a ajuda das demais SHALL ficar atrás de um (i). Uma barra SHALL saltar entre as seções.

Código: `src/lib/SettingsPanel.svelte`, `src/lib/AssistantSettings.svelte`, `src/lib/Setting.svelte`

#### Scenario: Ajuda de uma opção

- **WHEN** o jogador aciona o (i) de uma opção que não lê nem envia dados
- **THEN** o texto de ajuda dela abre logo abaixo do controle

#### Scenario: Opção que lê ou envia dados

- **WHEN** a visão Settings abre
- **THEN** o texto que diz o que a opção lê ou envia já está visível junto do controle

### Requirement: Cabe de 340 a 520 px e respeita movimento reduzido

Todos os painéis redesenhados SHALL caber em qualquer largura de 340 a 520 px sem rolagem horizontal, e as animações novas SHALL parar com `prefers-reduced-motion`.

Código: `src/lib/*.svelte`, `src/theme.css`

#### Scenario: Largura mínima

- **WHEN** a janela do overlay mede 340 px
- **THEN** nenhum painel redesenhado tem rolagem horizontal

### Requirement: Explicações em dicas, privacidade visível

O overlay SHALL mostrar como texto visível só rótulos curtos, números e chips; frases explicativas SHALL ficar numa dica acessível (botão ou rótulo focável ligado por `aria-describedby`, aberta por toque, foco ou mouse e fechada por Esc). O aviso do que uma configuração lê ou envia MUST continuar visível, em uma linha, com os detalhes na dica.

Código: `src/lib/Hint.svelte`, `src/lib/Setting.svelte`, `src/lib/SettingsPanel.svelte`, `src/lib/AssistantSettings.svelte`

#### Scenario: Configuração que envia dados

- **WHEN** o usuário abre as configurações
- **THEN** "Precificar raros pelo site de trade" mostra a linha "Envia: busca do item ao site de trade · só no seu clique" e a explicação completa só na dica

#### Scenario: Dica pelo teclado

- **WHEN** o foco chega ao botão (i) e o usuário aperta Esc com a dica aberta
- **THEN** a dica fecha e o foco continua no botão

### Requirement: Todo preço vem da liga selecionada

Todo preço, busca, cache e download SHALL usar a liga selecionada em Settings enquanto o site de trade a listar. O padrão SHALL ser "Liga atual (automática)", sem nome salvo: a primeira liga de desafio softcore no ar do site de trade, seguindo sozinho a próxima temporada. Liga sem dados SHALL ser erro, nunca dados de outra liga.

Código: `crates/pricing/src/leagues.rs`, `crates/pricing/src/lib.rs` (`blank_league`, `refresh`), `src-tauri/src/league.rs`, `src/App.svelte`

#### Scenario: Duas ligas atuais e campo em branco

- **WHEN** o site de trade lista Conquerors of Wraeclast antes de outra liga de desafio, o poe2scout marca só a outra como atual e o campo League está em branco
- **THEN** o app usa Conquerors of Wraeclast e, sem dados do poe2scout para ela, diz que ainda não há preços para essa liga

#### Scenario: Segunda liga começa com o app aberto

- **WHEN** o campo League está em branco, o app precifica a única liga atual e o site de trade passa a listar uma segunda, mais nova, antes dela
- **THEN** na próxima checagem da lista o app usa a mais nova, nunca preços da outra

#### Scenario: Trocar de liga

- **WHEN** o jogador troca a liga em Settings
- **THEN** o preço mostrado some, o preço do último check é descartado e o próximo check usa só a nova liga

### Requirement: Lista de ligas do site de trade, do poe.ninja e do poe2scout

A lista de ligas SHALL vir primeiro do site de trade (`trade2/data/leagues`, realm `poe2`), só com o trade ligado e pelo cliente e limitador do trade; poe.ninja (`economyLeagues`) e poe2scout (ligas atuais) SHALL ser reserva, sem repetir nomes. Ordem: desafio softcore, desafio HC, Standard, Hardcore. Ligas passadas, SSF e privadas MUST NOT entrar.

Código: `crates/pricing/src/leagues.rs`, `crates/pricing/src/trade/mod.rs` (`download_leagues`)

#### Scenario: Duas ligas no ar

- **WHEN** o site de trade lista Conquerors of Wraeclast, HC Conquerors of Wraeclast, Standard e Hardcore, e o poe2scout marca também outra liga de desafio e a HC dela como atuais
- **THEN** o seletor mostra as seis, nesta ordem: Conquerors of Wraeclast, a outra, HC Conquerors of Wraeclast, a HC da outra, Standard, Hardcore

#### Scenario: Trade desligado

- **WHEN** o jogador está com o trade desligado
- **THEN** o site de trade não é consultado e a lista vem do poe.ninja e do poe2scout

### Requirement: Falha da lista do trade não atrasa o price check

O pedido da lista de ligas ao site de trade SHALL ter o seu próprio bloqueio após falha no limitador do trade (`Policy::Leagues`); uma falha MUST NOT atrasar a lista de stats de que o price check de um raro precisa.

Código: `crates/pricing/src/trade/mod.rs` (`download_leagues`), `crates/pricing/src/trade/rate_limit.rs` (`Policy::Leagues`)

#### Scenario: Lista do trade falha

- **WHEN** o pedido da lista de ligas ao site de trade falha e o jogador checa um raro logo em seguida
- **THEN** a lista de stats é baixada na hora, sem esperar o bloqueio da lista de ligas

### Requirement: Lista de ligas sempre atualizada

A lista SHALL ser pedida ao abrir o jogo (salvo busca nos últimos 5 min), a cada 30 min com ele aberto e ao abrir Settings com mais de 5 min; com o jogo fechado, o timer MUST NOT pedi-la. A última lista boa SHALL ir para `leagues.json` e valer quando nenhuma fonte responde. O poe.ninja MUST NOT ser pedido de novo por 1 min após falha. Cada busca SHALL logar uma linha por fonte (contagem ou falha).

Código: `src-tauri/src/league.rs`, `crates/pricing/src/lib.rs` (`refresh_leagues`)

#### Scenario: Início sem internet

- **WHEN** o app inicia e nenhuma fonte responde
- **THEN** o seletor mostra a última lista salva

#### Scenario: Jogo fechado o dia todo

- **WHEN** o app fica no tray com o Path of Exile 2 fechado
- **THEN** a lista não é pedida pelo timer, só ao abrir Settings com a lista com mais de 5 min, e é pedida de novo quando o jogo abre

#### Scenario: poe.ninja fora do ar

- **WHEN** o poe.ninja não responde
- **THEN** a lista vem das outras fontes e o poe.ninja só é consultado de novo depois de 1 minuto

### Requirement: Seletor de liga com a lista inteira

O campo **League** em Settings SHALL ser um seletor com toda a lista de ligas, sem filtrar pelo valor atual, mais "Outra…" para digitar qualquer nome. A liga escolhida ou digitada SHALL ser sempre a usada.

Código: `src/lib/SettingsPanel.svelte`

#### Scenario: Seletor com todas as ligas

- **WHEN** a liga HC Conquerors of Wraeclast está selecionada e o jogador abre o seletor
- **THEN** o seletor mostra todas as ligas da lista, não só as que contêm "HC Conquerors of Wraeclast"

#### Scenario: Liga digitada

- **WHEN** o jogador escolhe "Outra…" e digita um nome que o poe.ninja e o poe2scout não listam (com o trade ligado, um nome que o site de trade lista)
- **THEN** a liga digitada é salva e usada como foi digitada

#### Scenario: Liga atual por padrão

- **WHEN** o jogador nunca escolheu uma liga
- **THEN** o seletor mostra "Liga atual (automática)" com o nome da liga em uso, e o `settings.json` não guarda nome de liga

### Requirement: Liga encerrada volta para a liga atual

Uma liga de Settings que o site de trade não lista mais SHALL voltar para "Liga atual (automática)", salva assim, com aviso em Settings; o app MUST NOT buscar nela. Uma liga no ar escolhida à mão SHALL valer. "Invalid query" para liga fora da lista SHALL ser dito como liga desconhecida.

Código: `crates/pricing/src/lib.rs` (`retire_ended_league`), `src-tauri/src/league.rs` (`save_ended`), `src/lib/SettingsPanel.svelte`

#### Scenario: Liga salva que terminou

- **WHEN** o `settings.json` tem a liga Forbidden Rites e o site de trade lista só Conquerors of Wraeclast, HC Conquerors of Wraeclast, Standard e Hardcore
- **THEN** a configuração volta para automática e é salva assim, os preços vêm de Conquerors of Wraeclast, nenhuma busca vai para Forbidden Rites e Settings mostra "A liga Forbidden Rites terminou; usando Conquerors of Wraeclast"

#### Scenario: Liga no ar escolhida à mão

- **WHEN** o jogador escolhe HC Conquerors of Wraeclast ou Standard
- **THEN** essa liga continua sendo usada

#### Scenario: Liga nova depois da lista guardada

- **WHEN** a lista do trade guardada é de antes de uma liga começar e o jogador escolhe essa liga
- **THEN** o app busca a lista de novo antes de achar que a liga terminou, e a liga escolhida continua valendo

#### Scenario: Liga termina com o app aberto

- **WHEN** a liga escolhida sai da lista do site de trade e uma busca volta 400 "Invalid query"
- **THEN** o erro diz que o site de trade não conhece a liga, e a configuração volta para automática

### Requirement: Telas enxutas, dicas no lugar de frases

Cada tela do overlay SHALL mostrar o essencial num relance, com estado em chips e o secundário num ícone, bloco recolhido ou dica. Todo botão de ícone MUST ter `aria-label` e foco visível. O aviso de privacidade MUST ficar visível em uma linha.

Código: `src/App.svelte`, `src/lib/PriceHero.svelte`, `src/lib/KindActions.svelte`, `src/lib/WealthStack.svelte`, `src/lib/CapturePanel.svelte`

#### Scenario: Preço de uma moeda

- **WHEN** o usuário confere uma moeda empilhada
- **THEN** a tela mostra o preço, "por unidade · pilha de N" e a fonte num chip, com a faixa e a explicação na dica; "Seu preço" aparece só como um lápis, "O que faz" começa recolhido e a Riqueza ocupa uma linha com ações em ícone

#### Scenario: Personagem não identificado

- **WHEN** o log não diz o personagem
- **THEN** a linha de status mostra o chip "Personagem ?" que abre o seletor de classe e nível, sem frase extra

### Requirement: Ações e ajuda de bater o olho

Toda ação SHALL ser um ícone com no máximo uma palavra; ação de ícone inequívoco MAY ser só o ícone, com `aria-label`, `title` e foco visível. Frase com mais de cerca de 8 palavras SHALL ir para uma dica ou ser cortada; estado vazio SHALL ser uma linha curta e uma ação. Avisos de privacidade MUST ficar visíveis em uma linha cada.

Código: `src/lib/ItemHub.svelte`, `src/lib/UpgradesPanel.svelte`, `src/lib/CraftPanel.svelte`, `src/lib/FilterPanel.svelte`

#### Scenario: Melhorias sem build

- **WHEN** não há build importada
- **THEN** a tela mostra "Nenhuma build importada.", uma dica com a explicação e o botão "Abrir Build"

### Requirement: Barra de ações do item só com ícones

A barra de ações do item (Filtros, Preço, Anúncios, Guia de craft, Comprar e o (i) no fim) SHALL mostrar só ícones, sem palavra, do mesmo tamanho e igualmente espaçados. Cada botão MUST ter `aria-label` e `title` no idioma do overlay e foco visível pelo teclado.

Código: `src/lib/ItemHub.svelte`

#### Scenario: Barra de ações de um raro

- **WHEN** o jogador confere um anel raro
- **THEN** a barra mostra numa linha só ícones (funil de Filtros, Preço, Anúncios, bigorna do Guia de craft, Comprar e o (i)), do mesmo tamanho e igualmente espaçados, e cada um diz o nome no leitor de tela e no hover

### Requirement: Ajuda das Configurações em dica

A ajuda de um campo das Configurações MUST NOT aparecer como parágrafo abaixo dele: SHALL abrir numa dica flutuante. Só a linha curta de privacidade dos campos que leem ou enviam dados fica visível.

Código: `src/lib/Setting.svelte`, `src/lib/SettingsPanel.svelte`

#### Scenario: Ajuda da Liga

- **WHEN** o jogador toca ou foca o (i) do campo Liga
- **THEN** uma dica curta explica que vazio segue a liga atual, sem citar a fonte da lista, e nada aparece abaixo do campo

### Requirement: Uma linguagem visual no overlay e no HUD

O overlay e o mini HUD SHALL seguir a anatomia da pílula de mapa do guia: superfície escura, borda fina, cantos arredondados, ícone, título claro sobre detalhe apagado e ações de ícone à direita, com os tokens `--ui-*` de `src/theme.css` e os primitivos de `src/lib/ui/`.

Código: `src/theme.css`, `src/lib/ui/`, `src/Hud.svelte`

#### Scenario: Selo do item no HUD (tokens)

- **WHEN** o selo do item e a janela do guia aparecem no HUD
- **THEN** o selo é o `.x-badge` e a janela do guia é o `.x-panel` com a barra `.x-head` da janela principal, com os tokens de `src/theme.css`

#### Scenario: Chips do Custo da build

- **WHEN** o custo tem espaços sem preço e está desatualizado
- **THEN** os dois chips têm o mesmo formato (pílula, borda fina, glifo num selo redondo) no tom de atenção

#### Scenario: Aviso aberto da campanha

- **WHEN** a campanha do guia tem um aviso aberto
- **THEN** ele aparece como a pílula do HUD: ícone, título, detalhe apagado e ✓ ✕ à direita

### Requirement: Ações secundárias só com ícone, sem mudar comportamento

Ação secundária SHALL ser um `IconAction` com `aria-label` e dica no idioma do overlay; só a ação de fato principal MAY ter palavra. A mudança de aparência MUST NOT mudar comportamento: os mesmos cliques, comandos, ids e `aria-*`.

Código: `src/lib/ui/IconAction.svelte`, `src/lib/BuildPanel.svelte`, `src/lib/BuildCostPanel.svelte`, `src/lib/SettingsPanel.svelte`

#### Scenario: Remover a build

- **WHEN** o jogador olha a build importada na aba Build
- **THEN** trocar e remover a build são ícones à direita do nome da classe, com "Trocar build" e "Remover" na dica e no leitor de tela, e o clique faz o mesmo de antes

### Requirement: Visual do site no overlay

O overlay e o mini HUD SHALL seguir o visual do site (exiled-site, `site/src/style.css`): Cinzel dourado nos títulos, cantos quase retos, chips como a `.tag`, seções com filete e losango, botões como a `.btn`, cartões com moldura dupla. Só por tokens de `src/theme.css` e CSS de `src/lib/ui/`, sem mudar comportamento, `aria-*`, test ids nem os tamanhos do HUD que o `hud.rs` usa.

Código: `src/theme.css`, `src/lib/ui/`, `src/Hud.svelte`, `src/lib/GuidePill.svelte`

#### Scenario: Chip neutro

- **WHEN** um chip neutro aparece (por exemplo, o tipo do item)
- **THEN** ele é retangular, em Cinzel caixa alta, com borda tracejada em tom de pedra, como a `.tag` do site

#### Scenario: Chip com glifo

- **WHEN** a Privacidade mostra "envia dados" (▲) e "somente local" (●)
- **THEN** o glifo é pequeno e leve, na cor do tom, sem selo redondo preenchido

#### Scenario: Tamanho do selo do HUD

- **WHEN** o selo do item aparece no HUD com o novo visual
- **THEN** a altura, o padding e o line-height são os mesmos de antes, e o ajuste da janela (`hud_fit`) continua igual

### Requirement: Campos numéricos só com números

Todo campo numérico do overlay SHALL usar o `NumberField`: só dígitos, separador decimal onde há casas e menos só onde o mínimo é negativo, venha o texto de digitação, colar, arrastar ou IME. O valor MUST ser finito e dentro da faixa do campo, ou vazio (nulo, 0 ou o anterior, conforme o campo). NaN MUST NOT chegar ao Rust, e os comandos SHALL recusar número fora da faixa.

Código: `src/lib/ui/NumberField.svelte`, `src/lib/numberInput.ts`, comandos em `src-tauri/src/`

#### Scenario: Texto num campo de contagem

- **WHEN** o jogador digita ou cola "0dsadasd" na contagem de Chaos Orb da Riqueza
- **THEN** o campo fica com "0", e "Adicionar registro" envia só números inteiros de 0 a 1.000.000.000

#### Scenario: Número absurdo

- **WHEN** o jogador digita "1e309", "NaN" ou "-5" no orçamento do Craft
- **THEN** só os dígitos ficam, o valor é limitado de 0 a 10.000.000 e o Rust recusa qualquer orçamento não finito ou fora dessa faixa

#### Scenario: Campo esvaziado

- **WHEN** o jogador apaga a faixa do trade nas Configurações e sai do campo
- **THEN** o campo volta ao valor anterior e nada é salvo

#### Scenario: Separador do idioma ao digitar

- **WHEN** o idioma é pt-BR e o jogador digita "12.5" (ou "12,5") no orçamento do Craft, ou "1.500"
- **THEN** o valor é 12,5 (ou 1,5) e o campo mostra "12,5": ao digitar, o primeiro "." ou "," é a vírgula decimal em qualquer idioma, os seguintes são ignorados, casas além das permitidas são cortadas e nunca viram dígitos inteiros; num campo de inteiros, "1.500" é 1500

#### Scenario: Colar com separador

- **WHEN** o jogador cola "1.375", "1,375" ou "12.5" num campo com casas decimais, em qualquer idioma
- **THEN** o valor é 1,375 ou 12,5: um separador sozinho é sempre a vírgula decimal; agrupamento só quando não há ambiguidade ("1.000.000", ou os dois tipos como em "1.500,25" e "1,500.25", em que o último é decimal); o pior caso é 1000 → 1, visível, nunca 1000× em silêncio; colar ".25" depois de "1500" dá 1500,25

#### Scenario: Colar num campo de inteiros

- **WHEN** o jogador cola "1.500" ou "2,5" num campo de inteiros
- **THEN** o valor é 1500 ou 2 (a fração é cortada) e o campo avisa como leu o texto colado, também para leitores de tela

#### Scenario: Colar um sinal de menos no meio

- **WHEN** o jogador cola "-5" depois de "12"
- **THEN** o campo continua "12", a colagem é ignorada e o campo avisa

#### Scenario: Valor fora da faixa vindo de fora

- **WHEN** um valor carregado está fora da faixa do campo
- **THEN** o campo mostra o valor ajustado com uma dica ("Ajustado de X para Y", na dica e no `aria-describedby`), não em silêncio

### Requirement: Confirmação de ações destrutivas

As ações destrutivas (build, registro da Riqueza, memória do inventário, personagem, chave da API) SHALL pedir confirmação no botão: o primeiro clique o troca por "Remover?" com ✓ Confirmar e ✕ Cancelar. ✓ SHALL executar na hora, sem estado pendente. ✕, Esc, clique fora ou cerca de 5 s SHALL cancelar sem executar nada.

Código: `src/lib/ui/ConfirmAction.svelte` e os painéis que o usam

#### Scenario: Remover a build

- **WHEN** o jogador clica na lixeira da build e depois em ✓ Confirmar
- **THEN** o `clear_build` é chamado uma vez, na hora, e a build some

#### Scenario: Cancelar

- **WHEN** o jogador clica na lixeira de um registro da Riqueza e aperta Esc, clica em ✕ ou fora da linha
- **THEN** a lixeira volta e o `delete_wealth_snapshot` não é chamado

#### Scenario: Sem resposta

- **WHEN** o jogador clica na lixeira e não responde por cerca de 5 s
- **THEN** a pergunta some e nada é apagado

#### Scenario: Esquecer o personagem

- **WHEN** o jogador confirma "esquecer" o personagem e depois escolhe um personagem no log
- **THEN** o `forget_character` já rodou na hora e a escolha não desfaz nada

### Requirement: Monkey test da prévia

O repositório SHALL ter `npm run monkey`: cada tela da prévia (`design/preview`) em Chromium headless, com cliques, lixo digitado e colado, teclas e redimensionamento por N iterações com semente. Ele MUST falhar com erro de console, aviso do Svelte ou exceção; "NaN", "undefined" ou "[object Object]" visível; página mais larga que a janela; campo numérico inválido após o blur; confirmação que não cancela.

Código: `scripts/monkey.mjs`, `.github/workflows/monkey.yml`

#### Scenario: Lixo num campo numérico

- **WHEN** o monkey cola "NaN" num campo numérico e sai dele
- **THEN** o campo fica vazio ou com um número, senão o monkey falha

#### Scenario: Sair pelo tray

- **WHEN** o jogador escolhe Sair no tray
- **THEN** o app fecha na hora, sem esperar o overlay (não há ação pendente)

#### Scenario: CI

- **WHEN** um PR fora de draft muda o frontend, a prévia ou o script
- **THEN** o CI roda o monkey num job curto

#### Scenario: Falha reproduzível

- **WHEN** o monkey acha um problema com a semente 7
- **THEN** ele imprime a tela, os últimos passos e o comando `MONKEY_SEED=7 ... npm run monkey` que repete a mesma sequência

### Requirement: Padrão visual documentado e verificado

O padrão visual do overlay SHALL estar em `DESIGN.md` e toda tela nova ou alterada SHALL segui-lo. O `npm run check` MUST rodar `scripts/design-lint.mjs`, que falha em escala tipográfica antiga, `Icon.svelte` antigo, cor fora do `theme.css` e glifo Unicode usado como ícone; cada exceção SHALL ter o seu motivo no script.

Código: `DESIGN.md`, `scripts/design-lint.mjs`, `package.json`

#### Scenario: Cor solta numa tela

- **WHEN** um componente em `src/` ganha `color: #c9a25a` em vez de `var(--primary)`
- **THEN** o `npm run check` falha apontando o arquivo, a linha e a regra `hard-coded-color`

#### Scenario: Exceção que sobrou

- **WHEN** uma tela da lista de exceções é corrigida e o achado some
- **THEN** o `npm run check` falha pedindo para tirar a entrada da lista

### Requirement: Primeira execução pergunta a telemetria numa tela própria

Na primeira execução, o overlay SHALL mostrar a tela de consentimento de um clique (spec `usage-telemetry`, "Consentimento de um clique") sobre o conteúdo, no lugar da antiga pergunta no fim da tela, que MUST NOT existir mais. A resposta SHALL ser lembrada nesta máquina (uma resposta à pergunta antiga conta), e a telemetria SHALL continuar em Ajustes › Privacidade, com um toggle por tipo.

Código: `src/App.svelte`, `src/lib/ConsentScreen.svelte`, `src/lib/consent.ts`

#### Scenario: Ajustes depois do Agora não

- **WHEN** o jogador aperta "Agora não" e abre Ajustes › Privacidade
- **THEN** a telemetria aparece desligada, com o toggle que abre os termos com um toggle por tipo

#### Scenario: Já respondeu a pergunta antiga

- **WHEN** quem respondeu a pergunta antiga ("Agora não") atualiza para esta versão, com a telemetria desligada
- **THEN** a tela de consentimento não aparece

### Requirement: Padrões do 1.0.2 aplicados uma vez

Um `settings.json` sem `defaults_version`, ou abaixo da versão atual (1), SHALL ter "Ler o log do jogo", "Ver o preço automaticamente" e "Precificar raros pelo site de trade" ligados uma vez ao carregar. Ele SHALL ser regravado na hora com a versão atual. Nenhuma outra escolha do jogador MUST mudar. Depois disso, a escolha do jogador MUST valer.

Código: `src-tauri/src/settings.rs` (`migrate_defaults`)

#### Scenario: Atualização do 1.0.1

- **WHEN** o jogador atualiza do 1.0.1 com o log desligado, a tecla do inventário B e um atalho próprio
- **THEN** o log e a checagem de preço ficam ligados, e a tecla B e o atalho continuam iguais

#### Scenario: Desligar depois da atualização

- **WHEN** depois da atualização o jogador desliga o log e reinicia o app
- **THEN** o log continua desligado, também depois de reinstalar

### Requirement: HUD com o design da janela principal

As janelas do jogo SHALL usar as primitivas e os componentes da janela principal e os tokens de `src/theme.css`. Nenhum texto do HUD MUST medir menos de 14 px; o corpo da janela do guia SHALL usar `--fs-body`. O `npm test` MUST falhar quando isso deixar de valer (`scripts/hud-design.test.mjs`).

Código: `src/theme.css`, `src/Hud.svelte`, `src/lib/GuidePill.svelte`, `scripts/hud-design.test.mjs`

#### Scenario: Janela do guia

- **WHEN** a janela do guia aparece no jogo
- **THEN** ela tem a moldura com cantos em ouro, o olho no quadrado dourado e o título em Cinzel como a janela principal, e o texto em 16 px

#### Scenario: Ícones no inventário

- **WHEN** o inventário abre com os ícones de preço
- **THEN** cada ícone é o selo da janela principal, com o preço em 15 px, e num anel ou frasco o olho some antes de o texto diminuir

#### Scenario: Texto miúdo

- **WHEN** um componente do HUD ganha `font-size` abaixo de 14 px ou fora dos tokens
- **THEN** o `npm test` falha apontando o arquivo
