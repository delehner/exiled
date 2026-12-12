## ADDED Requirements

### Requirement: Padrão visual documentado e verificado

O padrão visual do overlay SHALL estar em `DESIGN.md` e toda tela nova ou alterada SHALL segui-lo. O `npm run check` MUST rodar `scripts/design-lint.mjs`, que falha em escala tipográfica antiga, `Icon.svelte` antigo, cor fora do `theme.css` e glifo Unicode usado como ícone; cada exceção SHALL ter o seu motivo no script.

Código: `DESIGN.md`, `scripts/design-lint.mjs`, `package.json`

#### Scenario: Cor solta numa tela

- **WHEN** um componente em `src/` ganha `color: #c9a25a` em vez de `var(--primary)`
- **THEN** o `npm run check` falha apontando o arquivo, a linha e a regra `hard-coded-color`

#### Scenario: Exceção que sobrou

- **WHEN** uma tela da lista de exceções é corrigida e o achado some
- **THEN** o `npm run check` falha pedindo para tirar a entrada da lista
