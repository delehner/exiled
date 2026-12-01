## ADDED Requirements

### Requirement: Unidade por view

As views Build cost, Craft e Upgrades SHALL ter um seletor de unidade com Chaos, Exalted e Divine primeiro e, depois, outras moedas que o poe2scout precifica; a Wealth troca só entre Exalted e Divine. A escolha de cada view SHALL ser lembrada em `settings.json` (`currency_units.views`); salvar as configurações MUST NOT apagá-la.

Código: `crates/pricing/src/units.rs` (`UnitView`, `MAIN_UNITS`, `OTHER_UNITS`), `src-tauri/src/money.rs` (`set_view_unit`), `src/lib/UnitSelect.svelte`

#### Scenario: Lembrar a unidade

- **WHEN** o jogador escolhe Chaos Orb no Craft e reabre o app
- **THEN** o Craft continua em chaos

### Requirement: Padrão global e migração

Sem escolha na view, ela SHALL usar o padrão global definido em Settings. Configurações sem `currency_units` SHALL receber o padrão (Divine Orb; o Craft em Exalted Orb, como era); views desconhecidas SHALL ser descartadas e nomes em branco SHALL voltar ao padrão.

Código: `crates/pricing/src/units.rs` (`UnitPrefs`), `src-tauri/src/settings.rs`, `src/lib/SettingsPanel.svelte`

#### Scenario: Configurações antigas

- **WHEN** o app lê um `settings.json` sem `currency_units`
- **THEN** o padrão global é Divine Orb e o Craft usa Exalted Orb

### Requirement: Orçamento convertido no backend

Um orçamento SHALL ser enviado com a unidade em que foi digitado e convertido uma única vez no backend, para a unidade do planner (moeda base no Craft, divines no Upgrades); no Craft, dentro da execução (Cancel e limite de tempo valem) e com as mesmas taxas do planner.

Código: `crates/pricing/src/units.rs` (`Snapshot::convert`, `Pricer::convert`, `Pricer::to_base`), `src-tauri/src/crafting.rs` (`craft_plan`), `src-tauri/src/upgrades.rs` (`suggest_upgrades`)

#### Scenario: Orçamento em chaos

- **WHEN** o divine vale 200 exalted, o chaos vale 8 exalted e o jogador digita 25 chaos no Upgrades
- **THEN** o planner recebe 1 divine

### Requirement: Sem conversão estimada

Unidade sem preço, valor negativo ou não finito MUST ser recusado com uma mensagem, nunca convertido por estimativa nem misturado com outra unidade.

Código: `crates/pricing/src/units.rs` (`convert_or_refuse`)

#### Scenario: Unidade sem preço

- **WHEN** a unidade escolhida não tem preço no poe2scout
- **THEN** o plano é recusado com "poe2scout has no price for ..." e nada é planejado

### Requirement: Valores na unidade da view

Os valores mostrados (build, craft, upgrades, riqueza) SHALL ser convertidos da moeda base para a unidade da view pelas taxas do poe2scout; sem taxas ou sem preço para a unidade, SHALL aparecer na moeda base (ou como antes), nunca com a unidade errada.

Código: `src/lib/money.svelte.ts` (`fmtIn`, `unitValue`), `src/lib/BuildCostPanel.svelte`, `src/lib/CraftPanel.svelte`, `src/lib/UpgradesPanel.svelte`, `src/lib/WealthPanel.svelte`

#### Scenario: Build cost em chaos

- **WHEN** o jogador escolhe Chaos Orb no Build cost
- **THEN** os preços e totais da tabela aparecem em chaos

### Requirement: Taxas atualizadas na UI

A UI SHALL ler as taxas de novo depois de 10 minutos, quando a liga muda e depois de uma falha (uma falha MUST NOT ficar guardada). Uma unidade que não pôde ser salva SHALL voltar à anterior, com um aviso.

Código: `src/lib/money.svelte.ts` (`loadMoney`, `RATES_TTL_MS`, `setUnit`), `src/lib/UnitSelect.svelte`

#### Scenario: Liga trocada

- **WHEN** o jogador muda a liga em Settings
- **THEN** as views passam a converter com as taxas da nova liga
