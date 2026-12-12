# wealth Specification

## Purpose

Riqueza do jogador por liga: snapshots gravados e valorizados na liga selecionada, mostrados só para essa liga, em duas visões (Liga e Personagem, com o valor do equipamento de cada personagem), com migração dos dados antigos sem perda.

## Requirements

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

### Requirement: Riqueza em duas visões, Liga e Personagem

A aba Wealth SHALL ter uma troca entre duas visões, lembrada no computador. "Liga" SHALL mostrar a moeda do baú compartilhado mais o equipamento de todos os personagens da liga. "Personagem" SHALL mostrar só o equipamento do perfil ativo; sem perfil confirmado, SHALL mostrar o estado neutro com "Trocar personagem", nunca dados de outro perfil.

Código: `src/lib/WealthPanel.svelte`, `src/lib/wealthScope.ts`, `src-tauri/src/wealth.rs`

#### Scenario: Visão Liga

- **WHEN** a liga tem Fenrir (equipamento de 50 ex) e Lyra (20 ex) e o jogador digitou 200 ex de moeda
- **THEN** a visão Liga mostra moeda 200 ex, equipamento 70 ex e total 270 ex

#### Scenario: Visão Personagem

- **WHEN** Fenrir está ativo e o jogador escolhe "Personagem"
- **THEN** a aba mostra só o equipamento de Fenrir (50 ex), sem a moeda do baú e sem o equipamento de Lyra

#### Scenario: Estado neutro

- **WHEN** o jogador está em "Personagem" e o log viu um login sem prova de quem é
- **THEN** a aba mostra "Nenhum personagem confirmado" e o botão "Trocar personagem", sem gráfico nem valor

#### Scenario: Escolha lembrada

- **WHEN** o jogador escolhe "Personagem", fecha e abre o overlay
- **THEN** a aba Wealth abre em "Personagem"

### Requirement: Valor do equipamento por personagem no registro

Cada registro SHALL guardar o valor do equipamento de cada personagem da liga com preço, além da soma (o equipamento do registro). A visão Personagem SHALL ler só o valor do próprio perfil; um registro sem ele (tirado antes desta change, ou sem preço) MUST NOT aparecer nela. Valores inválidos no arquivo SHALL ser descartados na leitura.

Código: `crates/pricing/src/wealth.rs` (`league_gear`, `WealthSnapshot::characters`), `src-tauri/src/gear.rs` (`league_equipped`)

#### Scenario: Registro novo

- **WHEN** o jogador adiciona um registro com Fenrir (50 ex) e Lyra (20 ex) na liga
- **THEN** o registro tem equipamento 70 ex e os valores 50 ex de Fenrir e 20 ex de Lyra

#### Scenario: Registro antigo

- **WHEN** um registro foi tirado antes desta change
- **THEN** ele aparece na visão Liga como antes e não aparece na visão Personagem
