## ADDED Requirements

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

## MODIFIED Requirements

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
