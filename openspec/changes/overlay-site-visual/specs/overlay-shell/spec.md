## ADDED Requirements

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
