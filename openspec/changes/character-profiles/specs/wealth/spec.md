## ADDED Requirements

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
