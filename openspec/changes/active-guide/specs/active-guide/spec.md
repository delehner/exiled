## ADDED Requirements

### Requirement: Avisos só do log já lido

O guia ativo SHALL usar só os eventos do `Client.txt` que o app já lê com "Ler o log do jogo" ligado. Ele MUST NOT copiar o arquivo, nem gravar, registrar ou enviar qualquer linha, chat ou nome de personagem, e MUST NOT enviar entrada ao jogo.

Código: `src-tauri/src/active_guide.rs` (`signal`, `on_events`)

#### Scenario: Nome do personagem

- **WHEN** chega `: Test_Char (Warrior) is now level 3`
- **THEN** o guia recebe só o nível e a classe; o nome não chega ao guia

### Requirement: Chat não gera avisos

Linhas de chat MUST NOT gerar avisos nem mudar o estado do guia.

Código: `crates/log_watcher/src/parse.rs`, `crates/guide/src/active/tests.rs`

#### Scenario: Chat imitando uma entrada de zona

- **WHEN** chega a linha `#Global: : You have entered Clearfell.`
- **THEN** nenhum aviso aparece e o estado do guia não muda

### Requirement: Passo da zona ao entrar

Ao entrar numa zona da campanha dos dados, o guia SHALL mostrar o primeiro objetivo da zona, se ela tem waypoint e a próxima zona da rota; numa cidade, a próxima zona ainda não feita.

Código: `crates/guide/src/active/mod.rs` (`enter`, `town_prompts`), `crates/guide/data/campaign.json`

#### Scenario: Clearfell

- **WHEN** o log mostra `: You have entered Clearfell.`
- **THEN** a pílula diz "Clearfell: Derrote Beira of the Rotten Pack · WP · → The Grelwood"

### Requirement: Nomes de área robustos

Nomes de área SHALL casar ignorando maiúsculas, espaços extras e um "The" inicial. Área que não está nos dados MUST NOT mostrar nada.

Código: `crates/guide/src/active/data.rs` (`normalize`)

#### Scenario: Área desconhecida

- **WHEN** o log mostra uma área que não está nos dados, ou um esconderijo
- **THEN** nada aparece

### Requirement: Subida de nível

Numa subida de nível lida ao vivo, o guia SHALL mostrar os pontos de passiva ganhos e as gemas que a build importada adiciona nesse nível (só com o guia já calculado). A primeira linha de nível depois de um login MUST NOT contar como subida.

Código: `crates/guide/src/active/mod.rs` (`observe`, `gems_at`)

#### Scenario: Nível 4 com build

- **WHEN** o personagem passa do nível 3 ao 4 e a build adiciona uma gema no nível 4
- **THEN** a pílula diz "Nível 4: 1 ponto de passiva para alocar · gemas da build: <gema>"

### Requirement: Prova de ascensão

O guia SHALL lembrar, ao entrar na cidade, a prova de ascensão disponível (Trial of the Sekhemas depois de Traitor's Passage, Trial of Chaos depois de Chimeral Wetlands) enquanto a classe do log for a base.

Código: `crates/guide/src/active/mod.rs` (`open_trial`), `crates/guide/data/campaign.json` (`trials`)

#### Scenario: Ascendeu

- **WHEN** o log passa a mostrar a ascendência na linha de nível
- **THEN** a prova deixa de ser lembrada

### Requirement: Recompensa, zona pulada e waypoint

O guia SHALL lembrar a recompensa de uma zona visitada ao vivo ao entrar na cidade; a zona opcional não visitada ao seguir em frente; e "pegou o waypoint?" ao sair de uma zona a que se volta depois, uma vez por zona.

Código: `crates/guide/src/active/mod.rs` (`leave_reminders`, `town_prompts`)

#### Scenario: Mud Burrow pulada

- **WHEN** o jogador vai de Clearfell para The Grelwood sem ter entrado em Mud Burrow
- **THEN** a pílula diz "Você pulou Mud Burrow (saída de Clearfell)", e só uma vez

### Requirement: Parado na cidade

Só parado na cidade por 2 minutos o guia SHALL lembrar o que falta (recompensa, prova ou pontos de passiva ganhos e não gastos segundo o log), com pelo menos 2 minutos entre esses lembretes.

Código: `crates/guide/src/active/mod.rs` (`tick`)

#### Scenario: Fora da cidade

- **WHEN** o jogador está numa zona que não é cidade
- **THEN** nenhum lembrete de cidade parada aparece

### Requirement: Sem repetição

O mesmo aviso MUST NOT voltar antes do intervalo configurado ("Não repetir por"), também depois de um novo login. O intervalo SHALL contar a partir de quando o aviso aparece no HUD, não de quando entra na fila.

Código: `crates/guide/src/active/mod.rs` (`allowed`, `shown`), `src-tauri/src/active_guide.rs` (`pump`)

#### Scenario: Volta à mesma zona

- **WHEN** o jogador volta a Clearfell 20 s depois de o aviso dela aparecer
- **THEN** nada aparece

#### Scenario: Aviso que não chegou a aparecer

- **WHEN** o aviso de uma zona foi descartado na fila sem aparecer e o jogador volta à zona
- **THEN** o aviso aparece

### Requirement: Notas dos mapas do endgame

Ao entrar num mapa dos dados, o guia SHALL mostrar até duas linhas: layout, chefe (com o chefe da campanha de mesmos golpes) e uma dica no idioma do overlay (inglês quando faltar).

Código: `crates/guide/src/active/mod.rs` (`enter`), `src/lib/activeGuide.ts` (`promptLines`)

#### Scenario: Crypt

- **WHEN** o log mostra `: You have entered Crypt.`
- **THEN** a pílula mostra "Crypt · corredores · Chefe: Meltwax (como Candlemass)" e "Interruptores nos pilares abrem as partes trancadas."

### Requirement: Áreas de conteúdo do endgame

Ao entrar numa área de conteúdo (Breach, Delirium, Expedition, Ritual, Abyss, provas, cidadelas, chefes-mor, Precursor Tower, mapas únicos), o guia SHALL mostrar uma linha com o objetivo ou o risco da mecânica.

Código: `crates/guide/data/maps.json` (`content`), `src/lib/activeGuide.ts` (`MECHANIC_KEYS`)

#### Scenario: Twisted Domain

- **WHEN** o jogador entra em Twisted Domain
- **THEN** a pílula lembra o objetivo do Breach em uma linha

### Requirement: Dados escritos por nós

Os dados do guia ativo (`campaign.json`, `maps.json`) MUST ser escritos por nós: só nomes de área, chefe, NPC e item vêm do jogo; nenhuma arte nem texto do jogo; o que não deu para conferir fica de fora.

Código: `crates/guide/data/campaign.json`, `crates/guide/data/maps.json`, `crates/guide/src/active/data.rs` (testes)

#### Scenario: Dica longa

- **WHEN** uma dica passa de 90 caracteres ou falta em en ou pt-BR
- **THEN** o teste dos dados falha

### Requirement: Pílula no mini HUD

O aviso SHALL aparecer como uma pílula com o olho do exiled, uma linha (duas para mapas), centrada a 20% da altura do jogo (abaixo do nome da zona e da barra de chefe), no mini HUD não focável, só com o jogo rodando, e SHALL sumir sozinho (5 s; mapas 9 s). Com "Ver no guia" ela recebe cliques e abre o overlay na aba Guia; sem ele, deixa os cliques passarem.

Código: `src-tauri/src/hud.rs` (`guide`, `top_center`, `hud_open_guide`, `hud_guide_fit`), `src/lib/GuidePill.svelte`

#### Scenario: Nome da zona na tela

- **WHEN** o jogador entra em Clearfell e o jogo mostra o nome da zona no topo
- **THEN** a pílula aparece abaixo do nome, sem cobri-lo

#### Scenario: Ver no guia

- **WHEN** o jogador clica em "Ver no guia"
- **THEN** o overlay abre na aba Guia e o jogo continua em primeiro plano

### Requirement: Janela sem redimensionar em loop

A janela da pílula SHALL ficar oculta até a página medir a pílula na largura inteira do texto e SHALL ser dimensionada uma única vez por aviso; mover ou redimensionar para o mesmo lugar MUST ser ignorado. Mais de 20 movimentos ou redimensionamentos do mini HUD por segundo MUST ser descartados, com um aviso no log do app.

Código: `src-tauri/src/hud.rs` (`guide`, `hud_guide_fit`, `move_window`, `OpBudget`), `src/lib/GuidePill.svelte`

#### Scenario: Texto longo

- **WHEN** o aviso tem 500 px de texto e a janela ainda tem o tamanho de uma vista anterior
- **THEN** a pílula aparece já com a largura do texto inteiro, sem cortar e sem mudar de tamanho na tela

#### Scenario: Laço de redimensionamento

- **WHEN** algo pede mais de 20 movimentos da janela em um segundo
- **THEN** os excedentes não são aplicados e o log do app registra um aviso

### Requirement: Fila de avisos

Só um aviso SHALL ficar visível; até 3 esperam, e um aviso sobre o lugar novo substitui os de lugares antigos. Um aviso MUST NOT cobrir o selo do F2, os ícones do inventário ou a calibração (o HUD recusa na mesma trava em que troca a vista): fica no início da fila, é tentado de novo e é descartado depois de 30 s.

Código: `crates/guide/src/active/queue.rs`, `src-tauri/src/active_guide.rs` (`pump`)

#### Scenario: Selo do F2 aberto

- **WHEN** um aviso chega enquanto o selo do F2 está visível
- **THEN** o aviso espera o selo sumir, ou é descartado depois de 30 s

#### Scenario: O jogo fecha

- **WHEN** o Path of Exile 2 fecha com avisos na fila
- **THEN** a fila é esvaziada e nada aparece até o jogo voltar

### Requirement: Leitura inicial e reinício

Linhas da leitura inicial (backfill) SHALL só atualizar o estado, MUST NOT gerar avisos, e um novo watcher (log ligado, caminho mudado) SHALL recomeçar o estado do guia.

Código: `src-tauri/src/active_guide.rs` (`on_log_restart`), `crates/guide/src/active/mod.rs` (`observe`)

#### Scenario: Ligar o log no meio do ato

- **WHEN** o jogador liga o log com o personagem em The Grelwood
- **THEN** nada aparece, e a aba Guia já mostra Clearfell como feita

### Requirement: Configuração do guia ativo

As configurações SHALL ter "Guia ativo" (ligado por padrão, também para arquivos antigos) com Zona, Nível, Lembretes e Mapas (ligados) e "Não repetir por" (30–900 s, padrão 90), nos 7 idiomas. Sem "Ler o log do jogo" ligado o guia MUST NOT mostrar nada.

Código: `src-tauri/src/settings.rs` (`ActiveGuideSettings`), `src/lib/SettingsPanel.svelte`

#### Scenario: Categoria desligada

- **WHEN** o jogador desliga Mapas
- **THEN** entrar num mapa não mostra nada, e os outros avisos continuam

### Requirement: Etapa da campanha na aba Guia

A aba Guia SHALL mostrar, mesmo sem build, o ato atual, a zona atual destacada e os objetivos de cada zona marcados pelo log (feita quando o jogador passou dela; nos atos de ordem livre, quando saiu dela para a seguinte), a prova disponível e os pontos de passiva pendentes.

Código: `src/lib/CampaignStep.svelte`, `crates/guide/src/active/mod.rs` (`view`)

#### Scenario: Em The Grim Tangle

- **WHEN** o jogador passou por Clearfell, The Grelwood e The Red Vale e está em The Grim Tangle
- **THEN** essas zonas aparecem com ✓ e objetivos riscados, e The Grim Tangle aparece destacada com "Você está aqui"
