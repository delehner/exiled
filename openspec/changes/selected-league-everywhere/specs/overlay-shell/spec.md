## ADDED Requirements

### Requirement: Todo preço vem da liga selecionada

Todo preço, busca, cache e download SHALL usar a liga selecionada em Settings enquanto o site de trade a listar. O padrão SHALL ser "Liga atual (automática)", sem nome salvo: a primeira liga de desafio softcore no ar do site de trade, seguindo sozinho a próxima temporada. Liga sem dados SHALL ser erro, nunca dados de outra liga.

Código: `crates/pricing/src/leagues.rs`, `crates/pricing/src/lib.rs` (`blank_league`, `refresh`), `src-tauri/src/league.rs`, `src/App.svelte`

#### Scenario: Duas ligas atuais e campo em branco

- **WHEN** o site de trade lista Conquerors of Wraeclast antes de outra liga de desafio, o poe2scout marca só a outra como atual e o campo League está em branco
- **THEN** o app usa Conquerors of Wraeclast e, sem dados do poe2scout para ela, diz que ainda não há preços para essa liga

#### Scenario: Segunda liga começa com o app aberto

- **WHEN** o campo League está em branco, o app precifica a única liga atual e o site de trade passa a listar uma segunda, mais nova, antes dela
- **THEN** na próxima checagem da lista o app usa a mais nova, nunca preços da outra

#### Scenario: Trocar de liga

- **WHEN** o jogador troca a liga em Settings
- **THEN** o preço mostrado some, o preço do último check é descartado e o próximo check usa só a nova liga

### Requirement: Lista de ligas do site de trade, do poe.ninja e do poe2scout

A lista de ligas SHALL vir primeiro do site de trade (`trade2/data/leagues`, realm `poe2`), só com o trade ligado e pelo cliente e limitador do trade; poe.ninja (`economyLeagues`) e poe2scout (ligas atuais) SHALL ser reserva, sem repetir nomes. Ordem: desafio softcore, desafio HC, Standard, Hardcore. Ligas passadas, SSF e privadas MUST NOT entrar.

Código: `crates/pricing/src/leagues.rs`, `crates/pricing/src/trade/mod.rs` (`download_leagues`)

#### Scenario: Duas ligas no ar

- **WHEN** o site de trade lista Conquerors of Wraeclast, HC Conquerors of Wraeclast, Standard e Hardcore, e o poe2scout marca também outra liga de desafio e a HC dela como atuais
- **THEN** o seletor mostra as seis, nesta ordem: Conquerors of Wraeclast, a outra, HC Conquerors of Wraeclast, a HC da outra, Standard, Hardcore

#### Scenario: Trade desligado

- **WHEN** o jogador está com o trade desligado
- **THEN** o site de trade não é consultado e a lista vem do poe.ninja e do poe2scout

### Requirement: Falha da lista do trade não atrasa o price check

O pedido da lista de ligas ao site de trade SHALL ter o seu próprio bloqueio após falha no limitador do trade (`Policy::Leagues`); uma falha MUST NOT atrasar a lista de stats de que o price check de um raro precisa.

Código: `crates/pricing/src/trade/mod.rs` (`download_leagues`), `crates/pricing/src/trade/rate_limit.rs` (`Policy::Leagues`)

#### Scenario: Lista do trade falha

- **WHEN** o pedido da lista de ligas ao site de trade falha e o jogador checa um raro logo em seguida
- **THEN** a lista de stats é baixada na hora, sem esperar o bloqueio da lista de ligas

### Requirement: Lista de ligas sempre atualizada

A lista SHALL ser pedida ao abrir o jogo (salvo busca nos últimos 5 min), a cada 30 min com ele aberto e ao abrir Settings com mais de 5 min; com o jogo fechado, o timer MUST NOT pedi-la. A última lista boa SHALL ir para `leagues.json` e valer quando nenhuma fonte responde. O poe.ninja MUST NOT ser pedido de novo por 1 min após falha. Cada busca SHALL logar uma linha por fonte (contagem ou falha).

Código: `src-tauri/src/league.rs`, `crates/pricing/src/lib.rs` (`refresh_leagues`)

#### Scenario: Início sem internet

- **WHEN** o app inicia e nenhuma fonte responde
- **THEN** o seletor mostra a última lista salva

#### Scenario: Jogo fechado o dia todo

- **WHEN** o app fica no tray com o Path of Exile 2 fechado
- **THEN** a lista não é pedida pelo timer, só ao abrir Settings com a lista com mais de 5 min, e é pedida de novo quando o jogo abre

#### Scenario: poe.ninja fora do ar

- **WHEN** o poe.ninja não responde
- **THEN** a lista vem das outras fontes e o poe.ninja só é consultado de novo depois de 1 minuto

### Requirement: Seletor de liga com a lista inteira

O campo **League** em Settings SHALL ser um seletor com toda a lista de ligas, sem filtrar pelo valor atual, mais "Outra…" para digitar qualquer nome. A liga escolhida ou digitada SHALL ser sempre a usada.

Código: `src/lib/SettingsPanel.svelte`

#### Scenario: Seletor com todas as ligas

- **WHEN** a liga HC Conquerors of Wraeclast está selecionada e o jogador abre o seletor
- **THEN** o seletor mostra todas as ligas da lista, não só as que contêm "HC Conquerors of Wraeclast"

#### Scenario: Liga digitada

- **WHEN** o jogador escolhe "Outra…" e digita um nome que o poe.ninja e o poe2scout não listam (com o trade ligado, um nome que o site de trade lista)
- **THEN** a liga digitada é salva e usada como foi digitada

#### Scenario: Liga atual por padrão

- **WHEN** o jogador nunca escolheu uma liga
- **THEN** o seletor mostra "Liga atual (automática)" com o nome da liga em uso, e o `settings.json` não guarda nome de liga

### Requirement: Liga encerrada volta para a liga atual

Uma liga de Settings que o site de trade não lista mais SHALL voltar para "Liga atual (automática)", salva assim, com aviso em Settings; o app MUST NOT buscar nela. Uma liga no ar escolhida à mão SHALL valer. "Invalid query" para liga fora da lista SHALL ser dito como liga desconhecida.

Código: `crates/pricing/src/lib.rs` (`retire_ended_league`), `src-tauri/src/league.rs` (`save_ended`), `src/lib/SettingsPanel.svelte`

#### Scenario: Liga salva que terminou

- **WHEN** o `settings.json` tem a liga Forbidden Rites e o site de trade lista só Conquerors of Wraeclast, HC Conquerors of Wraeclast, Standard e Hardcore
- **THEN** a configuração volta para automática e é salva assim, os preços vêm de Conquerors of Wraeclast, nenhuma busca vai para Forbidden Rites e Settings mostra "A liga Forbidden Rites terminou; usando Conquerors of Wraeclast"

#### Scenario: Liga no ar escolhida à mão

- **WHEN** o jogador escolhe HC Conquerors of Wraeclast ou Standard
- **THEN** essa liga continua sendo usada

#### Scenario: Liga nova depois da lista guardada

- **WHEN** a lista do trade guardada é de antes de uma liga começar e o jogador escolhe essa liga
- **THEN** o app busca a lista de novo antes de achar que a liga terminou, e a liga escolhida continua valendo

#### Scenario: Liga termina com o app aberto

- **WHEN** a liga escolhida sai da lista do site de trade e uma busca volta 400 "Invalid query"
- **THEN** o erro diz que o site de trade não conhece a liga, e a configuração volta para automática

## MODIFIED Requirements

### Requirement: Painel de configurações

O painel SHALL oferecer: preço de raros pelo trade (com nota de API não oficial), faixa ±%, liga (seletor com a lista de ligas e "Outra…"), ler o log do jogo (com nota do que é lido), caminho do `Client.txt`, os atalhos e "Copy the item for me" (com nota do Ctrl+C único). Uma falha ao salvar MUST restaurar os valores anteriores e mostrar o erro.

Código: `src/lib/SettingsPanel.svelte`, `src/lib/HotkeyField.svelte`, `src/lib/types.ts`

#### Scenario: Salvamento recusado

- **WHEN** o backend recusa a gravação
- **THEN** o painel volta aos valores anteriores e mostra `Could not save settings: <motivo>`

