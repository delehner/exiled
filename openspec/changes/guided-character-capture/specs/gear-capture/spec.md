## ADDED Requirements

### Requirement: Captura guiada com a hotkey de price check

O modo "Capturar equipamento" SHALL percorrer os slots do equipamento, pedindo para abrir o inventário (I), passar o mouse sobre o slot do equipamento e apertar a hotkey de price check. Enquanto a captura está ativa, o item lido SHALL ir ao slot esperado em vez de abrir a view do item.

Código: `crates/domain/src/capture.rs` (`CaptureSession`, `route_press`), `src-tauri/src/gear.rs` (`Gear::route`), `src-tauri/src/lib.rs` (`price_check`)

#### Scenario: Ordem dos slots

- **WHEN** o jogador inicia o percurso completo
- **THEN** os slots vêm na ordem Arma 1, Arma 2, elmo, armadura, luvas, botas, cinto, amuleto, anéis 1 e 2, frascos 1 e 2 e talismãs 1 a 3

#### Scenario: Aperto durante a captura

- **WHEN** a captura espera o elmo e o jogador aperta a hotkey sobre um elmo
- **THEN** a leitura acontece uma vez, o item fica no slot Elmo e o percurso avança, sem abrir a view do item

#### Scenario: Aperto sem captura

- **WHEN** nenhuma captura está ativa e o jogador aperta a hotkey
- **THEN** o item vai para a view do item como antes (e, sobre um slot do equipamento, também é salvo no personagem ativo: change `gear-equipped-only`)

#### Scenario: Aperto sem item

- **WHEN** o aperto não produz um item
- **THEN** o slot continua esperando e a interface pede para tentar de novo

### Requirement: Nenhuma entrada nova ao jogo

Cada aperto da captura MUST ser o mesmo Ctrl+C único e manual do price check (ADR 0007), com uma única leitura da área de transferência, e a leitura MUST acontecer exatamente uma vez por aperto, com ou sem captura. O modo MUST NOT enviar outra entrada ao jogo, ler memória ou tela, nem detectar a abertura do painel do personagem.

Código: `crates/domain/src/capture.rs` (`route_press`), `src-tauri/src/capture.rs` (`item_text`)

#### Scenario: Uma leitura por aperto

- **WHEN** o jogador aperta a hotkey durante a captura
- **THEN** há um único Ctrl+C e uma única leitura, e nenhuma outra ação (timer, mudança de arquivo, leitura de tela) dispara a captura

### Requirement: Classe compatível com o slot

O item lido SHALL ser aceito só se a classe servir ao slot (anéis em qualquer anel, armas e off-hands em Arma 2, só armas em Arma 1). Se não servir, a interface MUST pedir para o jogador usar assim mesmo ou tentar de novo. O jogador SHALL poder pular um slot (fica como está), marcá-lo como vazio, voltar e refazer.

Código: `crates/domain/src/capture.rs` (`slot_fits`, `CaptureSession::offer`, `skip`, `back`, `redo`)

#### Scenario: Item de outra classe

- **WHEN** o slot é Elmo e o item lido é uma bota
- **THEN** o item não é guardado e a interface oferece "Usar mesmo assim" e "Tentar de novo"

### Requirement: Equipamento por personagem

O equipamento capturado SHALL ser salvo em `profiles.json`, por personagem (nome e classe do log; sem nome no log, o jogador escolhe um salvo ou digita), com a data de cada slot, e ficar só na máquina: nunca enviado ao provedor de IA nem à telemetria. Um arquivo ausente ou inválido MUST valer como vazio.

Código: `crates/domain/src/capture.rs` (`GearStore`), `src-tauri/src/gear.rs` (`Gear::load`, `follow_log`)

#### Scenario: Dois personagens

- **WHEN** o jogador captura o equipamento de dois personagens
- **THEN** cada um mantém o seu, e o último capturado fica ativo

#### Scenario: Recaptura de um slot

- **WHEN** o jogador clica num slot capturado na view Build e captura de novo
- **THEN** só esse slot muda, com a data nova

### Requirement: Personagem ativo segue o log

Quando o log nomeia um personagem com captura salva, ela SHALL ficar ativa; quando nomeia um sem captura, o equipamento do anterior MUST sair da build. Se o nome bate e a classe mudou (ascensão), o mesmo registro SHALL valer.

Código: `src-tauri/src/gear.rs` (`Gear::follow_log`), `crates/domain/src/capture.rs` (`GearStore::for_log`)

#### Scenario: Outro personagem sem captura

- **WHEN** o log nomeia um personagem que não tem equipamento salvo
- **THEN** o equipamento do personagem anterior deixa de aparecer na build

### Requirement: Equipamento capturado como build quando não há build importada

Sem código do PoB importado, o equipamento capturado do personagem ativo SHALL formar a build (`Build::from_character`), lida por Build, Upgrades e Craft, com o preço guardado por equipamento.

Código: `crates/build/src/overlay.rs` (`Build::from_character`, `Build::with_equipment`), `src-tauri/src/builds.rs` (`Builds::active`, `price_key`)

#### Scenario: Sem código do PoB

- **WHEN** só há equipamento capturado
- **THEN** a view Build mostra o personagem e o equipamento, e oferece importar a árvore

### Requirement: Idade dos slots e aviso de que não há atualização automática

A view Build SHALL mostrar a idade de cada slot capturado ("há 3 dias") e MUST dizer que o app não vê quando o equipamento muda: ele só se atualiza com uma captura ou com um aperto do F2 sobre o slot do equipamento (change `gear-equipped-only`).

Código: `src/lib/CapturePanel.svelte`, `src/lib/BuildCostPanel.svelte`

#### Scenario: Slot antigo

- **WHEN** um slot foi capturado há 10 dias
- **THEN** a grade mostra "há 10 dias" nele e o painel mostra o slot mais antigo

### Requirement: Árvore de passivas pela importação existente

O fluxo SHALL oferecer a importação do código do Path of Building como etapa da árvore de passivas, sem leitura nova do jogo nem busca de links.

Código: `src/lib/CapturePanel.svelte`, `src/lib/BuildPanel.svelte`

#### Scenario: Fim do percurso sem build importada

- **WHEN** o percurso termina e não há código do PoB
- **THEN** a interface oferece "Importar a árvore", que abre a caixa de colagem do código

### Requirement: Pular mantém o slot; vazio é uma escolha

Pular um slot MUST deixá-lo como está: o item da build importada continua. Só a escolha explícita "Slot vazio" SHALL esvaziar o slot, e "Restaurar do PoB" SHALL devolver um slot capturado ou marcado vazio ao item da build importada.

Código: `crates/domain/src/capture.rs` (`CaptureSession::skip`, `mark_empty`, `GearStore::restore`), `src-tauri/src/gear.rs` (`gear_restore`)

#### Scenario: Percurso só com "Pular"

- **WHEN** o jogador pula todos os slots de um personagem com build importada
- **THEN** nada muda no equipamento salvo e os itens do PoB continuam

#### Scenario: Slot vazio e restauração

- **WHEN** o jogador marca o elmo como vazio e depois escolhe "Restaurar do PoB"
- **THEN** o elmo deixa de estar vazio e volta a ser o da build importada

### Requirement: Captura esquecida é cancelada

Uma captura ativa SHALL ser cancelada quando o overlay é escondido, quando a view deixa de ser Build e após 5 minutos sem aperto, clique ou comando.

Código: `src-tauri/src/gear.rs` (`cancel`, `watch_idle`), `src-tauri/src/overlay.rs` (`hide`), `src/App.svelte`, `crates/domain/src/capture.rs` (`idle_expired`)

#### Scenario: Captura parada

- **WHEN** passam 5 minutos sem nenhum aperto da hotkey nem comando
- **THEN** a captura é cancelada e a hotkey volta à view do item

#### Scenario: Overlay escondido

- **WHEN** o jogador esconde o overlay durante a captura
- **THEN** a captura é cancelada

### Requirement: Aviso de captura ativa

Enquanto uma captura roda, um aviso "Captura ativa" SHALL aparecer fora da view Build, com botão Cancelar; em click-through, onde o botão não recebe cliques, o aviso MUST dizer que esconder o overlay cancela.

Código: `src/App.svelte`

#### Scenario: Click-through

- **WHEN** a captura está ativa e o click-through está ligado
- **THEN** o aviso mostra a tecla de esconder o overlay em vez do botão

### Requirement: Aperto que perde para um clique é descartado

Se o estado da captura mudou durante o aperto (um clique em Pular, por exemplo), o item lido SHALL ser descartado e a interface SHALL pedir para apertar de novo. Um aperto sem nenhum texto copiado MUST ficar em silêncio, como fora da captura. Com o percurso terminado e não salvo, um aperto SHALL lembrar de salvar.

Código: `crates/domain/src/capture.rs` (`commit_press`, `route_press`, `Offer::Ignored`), `src-tauri/src/gear.rs` (`Gear::route`)

#### Scenario: Clique durante o aperto

- **WHEN** o jogador clica em Pular enquanto a hotkey espera a área de transferência
- **THEN** o item é descartado e aparece "pressione a hotkey de novo"

### Requirement: Dados da captura nunca vão ao provedor sem permissão

A classe, a ascendência e o nível de uma build feita só de equipamento capturado vêm do log ou da escolha do jogador e MUST NOT chegar ao provedor de IA sem o `ProgressPermit`; com a permissão, SHALL chegar como o progresso do log. O cabeçalho de uma build importada é do jogador e permanece.

Código: `crates/domain/src/build.rs` (`BuildProfile::for_provider`), `src-tauri/src/agent.rs` (`BuildSummary`), `src-tauri/src/builds.rs` (`header_from_log`)

#### Scenario: Assistente sem permissão

- **WHEN** a build é só equipamento capturado e o assistente pede o resumo da build sem permissão de progresso
- **THEN** o perfil não traz classe, ascendência nem nível

### Requirement: Salvamento robusto de `profiles.json`

Os salvamentos SHALL ser serializados, com um snapshot mais antigo nunca sobrescrevendo um mais novo e com nome de arquivo temporário próprio a cada escrita. Ao carregar, um arquivo acima de 4 MiB MUST ser ignorado, nomes de personagem e slots inválidos descartados e, havendo mais de 24 registros, os menos recentes saem primeiro.

Código: `src-tauri/src/gear.rs` (`Gear::save`, `Gear::load`), `src-tauri/src/builds.rs` (`write_atomic`), `crates/domain/src/capture.rs` (`GearStore::sanitized`)

#### Scenario: Arquivo corrompido

- **WHEN** `profiles.json` tem um personagem com nome inválido e um slot que não existe
- **THEN** o registro inválido e o slot são descartados e o resto é carregado

#### Scenario: Registros demais

- **WHEN** o arquivo tem mais de 24 personagens
- **THEN** ficam os 24 atualizados mais recentemente

### Requirement: A captura só toma o F2 enquanto o painel está na tela

O F2 SHALL ir à captura só enquanto o painel da captura estiver na tela (sinal de vida a cada segundo e meio); sem o sinal por mais de 4 segundos a captura MUST terminar e o aperto ir para a view do item. Enquanto a captura roda, o overlay SHALL ficar sem foco de teclado, para o Ctrl+C único de cada aperto ir ao jogo.

Código: `crates/domain/src/capture.rs` (`panel_alive`), `src-tauri/src/gear.rs` (`capture_heartbeat`, `drop_if_panel_gone`, `set_hud`)

#### Scenario: Painel fora da tela

- **WHEN** o jogador troca de view com uma captura ativa e aperta F2
- **THEN** a captura termina e o item abre na view do item

#### Scenario: Jogo sem foco

- **WHEN** o aperto não copia nada e a janela em primeiro plano não é o jogo
- **THEN** a interface diz que o jogo não está em foco, sem nenhuma entrada enviada
