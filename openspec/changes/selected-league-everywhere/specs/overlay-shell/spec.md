## ADDED Requirements

### Requirement: Todo preço vem da liga selecionada

Todo preço, busca de trade, cache e download de dados SHALL usar a liga selecionada em Settings. Com o campo em branco, o app SHALL usar a liga atual do poe2scout só quando única; havendo mais de uma, MUST NOT escolher. Liga sem dados SHALL ser erro, nunca dados de outra liga.

Código: `crates/pricing/src/scout.rs`, `src-tauri/src/league.rs`, `src/App.svelte`

#### Scenario: Duas ligas atuais e campo em branco

- **WHEN** o poe2scout marca Forbidden Rites e Runes of Aldur como atuais e o campo League está em branco
- **THEN** o app não precifica e mostra `no_league`

#### Scenario: Trocar de liga

- **WHEN** o jogador troca a liga em Settings
- **THEN** o preço mostrado some, o preço do último check é descartado e o próximo check usa só a nova liga
