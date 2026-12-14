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
