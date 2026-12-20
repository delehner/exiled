## ADDED Requirements

### Requirement: O atalho só seleciona o item por padrão

Num aperto manual do atalho de preço com as ações automáticas desligadas (padrão), o app SHALL só copiar o item (um Ctrl+C pelo guarda de entrada, ADR 0007), lê-lo e mostrar a tela do item. Nenhuma busca, consulta de preço, mudança de tela ou escrita na Riqueza MUST acontecer por causa do aperto.

Código: `src-tauri/src/lib.rs` (`price_check`), `src-tauri/src/capture.rs` (`INPUT`), `src/App.svelte` (`onCheck`)

#### Scenario: Aperto com tudo desligado

- **WHEN** o jogador aperta F2 sobre um anel raro com as quatro ações desligadas
- **THEN** a tela do item mostra o anel e os botões, nenhuma requisição vai ao trade ou ao poe2scout e o evento `check` é só `parsed` com `pricing` falso

#### Scenario: Uma só tecla

- **WHEN** o jogador aperta F2 uma vez
- **THEN** exatamente um Ctrl+C é enviado ao jogo e nada mais

### Requirement: Cada ação automática é opt-in

As configurações SHALL ter "Quando eu aperto o atalho de preço" com quatro opções: ver o preço, mostrar os anúncios, abrir o guia de craft e atualizar a Riqueza. Todas MUST ser `false` por padrão, inclusive num `settings.json` antigo. Cada uma SHALL rodar só a sua ação no aperto e nenhuma MUST enviar entrada ao jogo.

Código: `src-tauri/src/settings.rs` (`hotkey_*`), `src/lib/SettingsPanel.svelte`, `src/App.svelte` (`onCheck`)

#### Scenario: Instalação existente

- **WHEN** o `settings.json` não tem os campos novos
- **THEN** as quatro opções carregam desligadas

#### Scenario: Só o preço

- **WHEN** só "Ver o preço automaticamente" está ligada e o jogador aperta F2 sobre um raro
- **THEN** o app faz uma busca e um fetch e não abre anúncios, craft nem altera a Riqueza

#### Scenario: Anúncios e preço

- **WHEN** "Ver o preço" e "Mostrar os anúncios" estão ligadas
- **THEN** os anúncios aparecem depois do preço, reaproveitando a página já buscada, sem segunda busca

### Requirement: Tela do item com as ações

A tela do item SHALL mostrar o item lido (nome, base, nível, mods com tier) e as ações Filtros, Ver preço, Anúncios, Guia de craft e Comprar. Cada uma MUST agir só no clique (ou, se ligada, no aperto). Guia de craft SHALL abrir a aba Craft com o item como origem.

Código: `src/lib/ItemHub.svelte`, `src/lib/itemHub.svelte.ts`

#### Scenario: Ver preço no clique

- **WHEN** o jogador clica em "Ver preço" com o item só selecionado
- **THEN** uma consulta é feita (uma busca e um fetch para um raro) e o preço aparece

#### Scenario: Guia de craft

- **WHEN** o jogador clica em "Guia de craft" sobre um item raro
- **THEN** a aba Craft abre com o item checado como origem, sem busca no trade

### Requirement: Preço no estilo aprovado

O preço SHALL aparecer no estilo aprovado pelo Denilson: preço grande, faixa dos anúncios, barra de confiança, chip "Para a sua build" e (i) com a explicação, cada parte em seu componente.

Código: `src/lib/PriceHero.svelte`, `ListingStrip.svelte`, `ConfidenceBar.svelte`, `BuildChip.svelte`, `InfoTip.svelte`

#### Scenario: Preço de trade

- **WHEN** a consulta devolve a mediana de 10 anúncios
- **THEN** o preço aparece grande, com a faixa do mais barato ao mais caro e a barra de confiança cheia

### Requirement: Filtros reutilizam o editor de busca

"Filtros" SHALL abrir o editor de busca existente com a busca padrão do item (mods ligáveis, faixas editáveis). Abrir ou editar MUST NOT buscar: só "Buscar de novo" ou "Anúncios" buscam.

Código: `src/lib/ItemHub.svelte`, `src/lib/TradeFilterEditor.svelte`, `src-tauri/src/lib.rs` (`get_item_search`)

#### Scenario: Editar sem buscar

- **WHEN** o jogador desliga um mod e muda uma faixa
- **THEN** nenhuma requisição ao trade é feita até ele clicar em "Buscar de novo" ou "Anúncios"

### Requirement: Lista de anúncios

A lista SHALL mostrar, do mais barato ao mais caro (ordem da busca), o preço com a moeda, a idade do anúncio, o estado do vendedor quando a API o informa e os mods, com destaque para os que a busca pediu. Campos que a API não devolve MUST NOT ser inventados.

Código: `crates/pricing/src/page.rs`, `crates/pricing/src/trade/listings.rs` (`to_listings`), `src/lib/ListingsList.svelte`

#### Scenario: Primeira página

- **WHEN** o jogador clica em "Anúncios"
- **THEN** a lista mostra até dez anúncios, com mods buscados em destaque

#### Scenario: Vendedor sem estado

- **WHEN** a API não informa o estado de um vendedor
- **THEN** a linha não mostra estado

### Requirement: Anúncios dez por vez

A busca SHALL trazer os dez primeiros anúncios e "Carregar mais" SHALL fazer um fetch dos dez seguintes da mesma busca, no clique, pelo mesmo limitador de taxa, sem nova busca.

Código: `crates/pricing/src/trade/mod.rs` (`listings_inner`, `more_inner`)

#### Scenario: Carregar mais

- **WHEN** o jogador clica em "Carregar mais"
- **THEN** um único fetch dos dez ids seguintes é feito e os anúncios entram no fim da lista

#### Scenario: Busca expirada

- **WHEN** a busca saiu do cache
- **THEN** o app pede para buscar de novo, sem requisição

### Requirement: Comprar não usa entrada no jogo

"Comprar" SHALL ser só duas ações, no clique: "Copiar sussurro" e "Abrir no site de trade". O exiled MUST NOT abrir o mercado do jogo, digitar, colar, clicar ou enviar tecla ao jogo para comprar. A interface e a documentação SHALL dizer isso.

Código: `src-tauri/src/lib.rs` (`copy_whisper`, `open_trade_page`), `src/lib/ListingsList.svelte`

#### Scenario: Sem entrada no jogo

- **WHEN** o jogador usa qualquer ação de comprar
- **THEN** nenhuma tecla, clique ou texto é enviado ao jogo

### Requirement: Copiar sussurro

"Copiar sussurro" SHALL pôr na área de transferência o sussurro que a API do trade devolveu para o anúncio, sem restaurar o conteúdo anterior (é a cópia deliberada do jogador). MUST NOT rodar durante um aperto de atalho que usa a área de transferência (guarda compartilhado); o texto vem da busca em memória, não do webview.

Código: `src-tauri/src/lib.rs` (`copy_whisper`), `src-tauri/src/capture.rs` (`INPUT`)

#### Scenario: Copiar

- **WHEN** o jogador clica em "Copiar sussurro"
- **THEN** o sussurro vai à área de transferência e nada é enviado ao jogo

#### Scenario: Sem sussurro

- **WHEN** a API não devolveu sussurro para um anúncio
- **THEN** o botão daquela linha fica desligado

### Requirement: Abrir no site de trade

"Abrir no site de trade" SHALL abrir no navegador a URL oficial da busca exata. A URL vem da busca guardada em memória, nunca do webview.

Código: `src-tauri/src/lib.rs` (`open_trade_page`), `crates/pricing/src/trade/mod.rs` (`page_url`)

#### Scenario: Abrir

- **WHEN** o jogador clica em "Abrir no site de trade"
- **THEN** o navegador abre a URL oficial da mesma busca

### Requirement: Buscas só por aperto automático ou clique

Uma busca no trade SHALL acontecer só num clique (Ver preço, Anúncios, Comprar, Buscar de novo, Carregar mais, Ver anúncios) ou no aperto com a opção ligada, uma de cada vez, pelo limitador de taxa, sem retentativa. A mesma busca já feita SHALL reaproveitar o cache.

Código: `src-tauri/src/lib.rs` (`check_price`, `get_listings`), `crates/pricing/src/trade/mod.rs`

#### Scenario: Limite de taxa

- **WHEN** o limitador recusa a busca
- **THEN** a tela diz quanto esperar e nada é enviado

#### Scenario: Mesma busca

- **WHEN** o jogador vê o preço e clica em "Anúncios" com os mesmos filtros
- **THEN** nenhuma busca nova é feita

### Requirement: Ver anúncios na aba Craft

Em "Comprar ou craftar", o lado Comprar SHALL ter "Ver anúncios" (com o trade ligado), que monta a busca do trade a partir dos mods do item de origem e abre a mesma lista de anúncios, no clique.

Código: `src-tauri/src/crafting.rs` (`craft_listings`), `src/lib/CraftPanel.svelte`

#### Scenario: Ver anúncios

- **WHEN** o jogador clica em "Ver anúncios" no Craft
- **THEN** a lista de anúncios do item de origem aparece, com "Copiar sussurro" e "Abrir no site de trade"

### Requirement: Atualizar na Riqueza pela pilha

Se o item copiado é uma currency empilhável (`Stack Size: N/M`) com preço na Riqueza, a tela do item SHALL oferecer "Atualizar na Riqueza": define a quantidade para N (substituir, padrão) ou soma N a ela (somar), grava a hora e avisa com "Desfazer". O modo escolhido fica salvo. Nada vai ao jogo.

Código: `src-tauri/src/wealth.rs` (`stack_of`, `apply_stack`), `crates/pricing/src/wealth.rs`, `src/lib/WealthStack.svelte`

#### Scenario: Substituir

- **WHEN** o jogador copia 15 Greater Essence of Insulation e clica no modo substituir
- **THEN** a quantidade na Riqueza passa a 15 com a hora de agora

#### Scenario: Somar

- **WHEN** a Riqueza tem 40 Exalted Orb e ele copia uma pilha de 7 no modo somar
- **THEN** a quantidade passa a 47

#### Scenario: Desfazer

- **WHEN** o jogador clica em "Desfazer"
- **THEN** a quantidade e a hora anteriores voltam

#### Scenario: Item que não é pilha

- **WHEN** o item copiado é um anel
- **THEN** a tela do item não oferece "Atualizar na Riqueza"

### Requirement: Atualização automática da Riqueza é opt-in

Com "Atualizar Riqueza ao checar currency" ligada (padrão desligada), o aperto sobre uma pilha de currency SHALL atualizar a Riqueza no modo escolhido e avisar com "Desfazer". Desligada, o aperto MUST NOT mexer na Riqueza.

Código: `src-tauri/src/lib.rs` (`price_check`), `src-tauri/src/settings.rs` (`hotkey_update_wealth`)

#### Scenario: Automático ligado

- **WHEN** a opção está ligada e o jogador aperta F2 sobre uma pilha de 7 Exalted Orb
- **THEN** a Riqueza é atualizada e o aviso com "Desfazer" aparece

#### Scenario: Desligado

- **WHEN** a opção está desligada
- **THEN** a Riqueza não muda

### Requirement: Riqueza: idade por moeda e equipamento automático

A Riqueza SHALL mostrar, por currency, há quanto tempo a quantidade foi atualizada e o valor do equipamento como linha automática do último preço da build (camada recomendada), sem digitação nem busca.

Código: `src-tauri/src/wealth.rs` (`get_wealth`, `gear_line`), `src/lib/WealthPanel.svelte`

#### Scenario: Equipamento automático

- **WHEN** a build foi precificada
- **THEN** a linha "Automático" mostra o total recomendado e a data do preço

#### Scenario: Sem preço da build

- **WHEN** a build ainda não foi precificada
- **THEN** a linha diz que aparece sozinha depois de precificar a build

### Requirement: Textos nos sete idiomas

Todo texto novo desta capacidade SHALL existir nos sete catálogos (en, pt-BR, es, ru, zh-CN, ja, ko).

Código: `src/lib/i18n/locales/*.ts`, `src/lib/i18n/i18n.test.mjs`

#### Scenario: Catálogos completos

- **WHEN** o teste de i18n roda
- **THEN** todos os catálogos têm as mesmas chaves e placeholders
