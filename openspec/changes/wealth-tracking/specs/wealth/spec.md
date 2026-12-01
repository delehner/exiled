## ADDED Requirements

### Requirement: Moeda digitada pelo jogador

A moeda SHALL vir só do que o jogador digita (contagens das moedas principais, números inteiros de 0 a 10 000 000), valorizada com as taxas do poe2scout no momento do snapshot. O app MUST NOT ler o stash, a memória do jogo, a tela ou o clipboard para isso; moedas sem preço SHALL ficar fora do valor e listadas como sem preço.

Código: `crates/pricing/src/wealth.rs` (`clean_counts`, `Snapshot::value_currency`, `Pricer::wealth_snapshot`), `src/lib/WealthPanel.svelte`

#### Scenario: Snapshot com moedas

- **WHEN** o jogador digita 2 Divine Orb e 10 Chaos Orb e clica "Add snapshot"
- **THEN** o snapshot guarda as contagens e o valor na moeda base do poe2scout, sem nenhuma busca no trade

### Requirement: Equipamento pelo último preço da build

O valor do equipamento de um snapshot SHALL ser o total recommended do último preço da build (com os slots sem preço contados), só quando ele é da mesma liga e moeda base; sem preço da build, o snapshot SHALL ficar sem valor de equipamento. Tirar um snapshot MUST NOT precificar a build.

Código: `crates/pricing/src/wealth.rs` (`Snapshot::wealth_snapshot`), `src-tauri/src/wealth.rs` (`add_wealth_snapshot`)

#### Scenario: Sem preço da build

- **WHEN** o jogador tira um snapshot sem ter precificado a build
- **THEN** o snapshot tem só a moeda e a tabela mostra "—" no equipamento

### Requirement: Snapshots locais e limitados

Os snapshots SHALL ficar em `wealth.json` na configuração do app, por liga, em ordem de tempo, no máximo 500 por liga (os mais antigos saem), criados só no clique do jogador, que SHALL poder apagar um da liga selecionada. Arquivo inválido ou mais novo SHALL ser ignorado (começa vazio); um snapshot inválido SHALL ser descartado sozinho. Nada MUST sair da máquina.

Código: `crates/pricing/src/wealth.rs` (`WealthLog`, `LeagueWealth`, `WEALTH_CAP`, `WEALTH_VERSION`), `src-tauri/src/wealth.rs`

#### Scenario: Limite

- **WHEN** há 500 snapshots numa liga e o jogador adiciona outro nela
- **THEN** o mais antigo dessa liga sai, ficam 500, e as outras ligas não mudam

### Requirement: Gráfico do valor

A aba Wealth SHALL mostrar um gráfico SVG (sem biblioteca) só da liga selecionada em Settings, com as linhas total, moeda e equipamento, na unidade escolhida: em divines pelo preço do divine de cada snapshot, nas outras unidades pelas taxas atuais; sem preço para a unidade em algum snapshot, o gráfico SHALL usar a moeda base e avisar.

Código: `src/lib/WealthPanel.svelte`

#### Scenario: Alternar ex/div

- **WHEN** o jogador troca a unidade de Exalted Orb para Divine Orb
- **THEN** as três linhas e a tabela passam a divines, cada snapshot pelo preço do divine do seu momento
