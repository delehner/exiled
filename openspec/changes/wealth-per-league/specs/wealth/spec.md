## ADDED Requirements

### Requirement: Wealth só da liga selecionada

Snapshots e contagens SHALL ficar separados por liga, e a aba Wealth SHALL mostrar só a liga selecionada em Settings. Outra liga MUST NOT entrar nos totais, no gráfico ou no histórico; sem liga, o Wealth SHALL pedir a liga (`no_league`).

Código: `crates/pricing/src/wealth.rs` (`WealthLog::view_of`), `src-tauri/src/wealth.rs` (`view`), `src/lib/WealthPanel.svelte`

#### Scenario: Duas ligas

- **WHEN** o jogador tem snapshots em Runes of Aldur e em Forbidden Rites e Settings está em Forbidden Rites
- **THEN** a aba Wealth mostra só os snapshots, as contagens e o gráfico de Forbidden Rites

#### Scenario: Trocar de liga

- **WHEN** o jogador troca a liga em Settings para Runes of Aldur e abre a aba Wealth
- **THEN** a aba mostra só Runes of Aldur, e um novo snapshot ou uma pilha copiada grava em Runes of Aldur

### Requirement: Gravação e valorização na liga selecionada

Adicionar ou apagar snapshot, atualizar a contagem pela pilha copiada (no clique ou no atalho) e o alvo mostrado na aba Price SHALL usar só a liga selecionada. O snapshot MUST ser valorizado com as taxas da mesma liga; se a liga mudar no meio, nada SHALL ser gravado.

Código: `crates/pricing/src/wealth.rs` (`WealthLog::league_mut`), `src-tauri/src/wealth.rs` (`add_wealth_snapshot`, `apply_stack`, `get_wealth_target`, `delete_wealth_snapshot`)

#### Scenario: Pilha copiada

- **WHEN** Settings está em Runes of Aldur e o jogador clica em atualizar o Wealth com uma pilha de Exalted Orb
- **THEN** a contagem de Exalted Orb muda só em Runes of Aldur

### Requirement: Migração sem perda

Um `wealth.json` da versão 1 (lista única) SHALL ser migrado sem perder nada: cada snapshot vai para a liga gravada nele; snapshots sem liga e as contagens (que nunca tiveram liga) SHALL ficar guardados à parte e passar para a liga selecionada na primeira vez que ela é conhecida, e até lá a liga selecionada os mostra como seus.

Código: `crates/pricing/src/wealth.rs` (`WealthLog::from_json`, `WealthLog::adopt_unassigned`), `src-tauri/src/wealth.rs` (`selected_league`)

#### Scenario: Arquivo antigo

- **WHEN** o arquivo da versão 1 tem snapshots de Runes of Aldur, de Forbidden Rites e sem liga, e Settings está em Forbidden Rites
- **THEN** os de Runes of Aldur ficam em Runes of Aldur, e os sem liga e as contagens passam para Forbidden Rites

## MODIFIED Requirements

### Requirement: Snapshots locais e limitados

Os snapshots SHALL ficar em `wealth.json` no diretório de configuração do app, separados por liga, em ordem de tempo, no máximo 500 por liga (os mais antigos saem), e só ser criados no clique do jogador; o jogador SHALL poder apagar um snapshot da liga selecionada. Arquivo inválido ou de versão mais nova SHALL ser ignorado (começa vazio) e um snapshot inválido SHALL ser descartado sozinho. Nada MUST sair da máquina.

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
