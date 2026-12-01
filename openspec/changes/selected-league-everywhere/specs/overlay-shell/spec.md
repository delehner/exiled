## ADDED Requirements

### Requirement: Todo preço vem da liga selecionada

Todo preço, busca de trade, cache e download SHALL usar a liga selecionada em Settings, listada ou digitada como está. Em branco, o app SHALL usar a única liga softcore atual (nas `economyLeagues` do poe.ninja ou atual no poe2scout; Standard e Hardcore nunca); com mais de uma, MUST NOT escolher. Liga sem dados SHALL ser erro, nunca dados de outra liga.

Código: `crates/pricing/src/leagues.rs`, `crates/pricing/src/lib.rs` (`blank_league`, `refresh`), `src-tauri/src/league.rs`, `src/App.svelte`

#### Scenario: Duas ligas atuais e campo em branco

- **WHEN** o poe.ninja lista Forbidden Rites e Runes of Aldur (mesmo que o poe2scout só cite uma) e o campo League está em branco
- **THEN** o app não precifica e mostra `no_league`

#### Scenario: Segunda liga começa com o app aberto

- **WHEN** o campo League está em branco, o app precifica a única liga atual e o poe.ninja passa a listar uma segunda
- **THEN** na próxima checagem da lista o app para de precificar e mostra `no_league`

#### Scenario: Trocar de liga

- **WHEN** o jogador troca a liga em Settings
- **THEN** o preço mostrado some, o preço do último check é descartado e o próximo check usa só a nova liga

### Requirement: Lista de ligas do poe.ninja e do poe2scout

As sugestões do campo **League** SHALL juntar as `economyLeagues` do poe.ninja (`index-state`) com a lista do poe2scout, sem repetir nomes, ligas atuais primeiro. A do poe.ninja SHALL ficar em cache por 30 minutos e MUST NOT ser pedida de novo por 1 minuto após falha; sem ela, vale só a do poe2scout.

Código: `crates/pricing/src/leagues.rs`, `crates/pricing/src/ninja.rs` (`Client::leagues`)

#### Scenario: poe2scout cita só uma liga

- **WHEN** o poe2scout lista só Runes of Aldur como atual e o poe.ninja lista Forbidden Rites e Runes of Aldur
- **THEN** o campo League sugere as duas, mais as HC, Standard e Hardcore

#### Scenario: poe.ninja fora do ar

- **WHEN** o poe.ninja não responde
- **THEN** as sugestões vêm só do poe2scout e o poe.ninja só é consultado de novo depois de 1 minuto

## MODIFIED Requirements

### Requirement: Painel de configurações

O painel SHALL oferecer: preço de raros pelo trade (com nota de API não oficial), faixa ±%, liga (sugestões do poe.ninja e do poe2scout, campo livre), ler o log do jogo (com nota do que é lido), caminho do `Client.txt`, os atalhos e "Copy the item for me" (com nota do Ctrl+C único). Uma falha ao salvar MUST restaurar os valores anteriores e mostrar o erro.

Código: `src/lib/SettingsPanel.svelte`, `src/lib/HotkeyField.svelte`, `src/lib/types.ts`

#### Scenario: Salvamento recusado

- **WHEN** o backend recusa a gravação
- **THEN** o painel volta aos valores anteriores e mostra `Could not save settings: <motivo>`
