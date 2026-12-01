## ADDED Requirements

### Requirement: Todo preço vem da liga selecionada

Todo preço, taxa, busca de trade, link do trade, cache e download de dados SHALL usar a liga selecionada em Settings e nenhuma outra. Com o campo em branco, o app SHALL usar a liga atual do poe2scout só quando ela for única (uma liga softcore marcada como atual); havendo mais de uma, MUST NOT escolher uma, e SHALL pedir que o jogador selecione a liga. Trocar a liga SHALL descartar na hora o preço do último item checado e o resultado mostrado, e uma liga sem dados MUST aparecer como erro, nunca como dados de outra liga.

Código: `crates/pricing/src/scout.rs` (`default_league`), `crates/pricing/src/lib.rs` (`Pricer::matching`, `Pricer::set_league`), `src-tauri/src/league.rs`, `src-tauri/src/crafting.rs` (`league_id`), `src/App.svelte`

#### Scenario: Duas ligas atuais e campo em branco

- **WHEN** o poe2scout marca Forbidden Rites e Runes of Aldur como atuais e o campo League está em branco
- **THEN** o app não precifica e mostra `no_league`

#### Scenario: Trocar de liga

- **WHEN** o jogador troca a liga em Settings
- **THEN** o preço mostrado some, o preço do último check é descartado e o próximo check usa só a nova liga
