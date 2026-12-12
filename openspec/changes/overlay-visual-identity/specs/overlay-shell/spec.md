## ADDED Requirements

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
