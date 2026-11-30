## ADDED Requirements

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
