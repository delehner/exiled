## ADDED Requirements

### Requirement: Captura guiada com a hotkey de price check

O modo "Capturar equipamento" SHALL percorrer os slots do equipamento, pedindo para abrir o painel do personagem (C), passar o mouse sobre o slot e apertar a hotkey de price check. Enquanto a captura está ativa, o item lido SHALL ir ao slot esperado em vez de abrir a view do item.

Código: `crates/domain/src/capture.rs` (`CaptureSession`, `route_press`), `src-tauri/src/gear.rs` (`Gear::route`), `src-tauri/src/lib.rs` (`price_check`)

#### Scenario: Ordem dos slots

- **WHEN** o jogador inicia o percurso completo
- **THEN** os slots vêm na ordem Arma 1, Arma 2, elmo, armadura, luvas, botas, cinto, amuleto, anéis 1 e 2, frascos 1 e 2 e talismãs 1 a 3

#### Scenario: Aperto durante a captura

- **WHEN** a captura espera o elmo e o jogador aperta a hotkey sobre um elmo
- **THEN** a leitura acontece uma vez, o item fica no slot Elmo e o percurso avança, sem abrir a view do item

#### Scenario: Aperto sem captura

- **WHEN** nenhuma captura está ativa e o jogador aperta a hotkey
- **THEN** o item vai para a view do item como antes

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

O item lido SHALL ser aceito só se a classe servir ao slot (anéis em qualquer anel, armas e off-hands em Arma 2, só armas em Arma 1). Se não servir, a interface MUST pedir para o jogador usar assim mesmo ou tentar de novo. O jogador SHALL poder pular um slot (fica vazio), voltar e refazer.

Código: `crates/domain/src/capture.rs` (`slot_fits`, `CaptureSession::offer`, `skip`, `back`, `redo`)

#### Scenario: Item de outra classe

- **WHEN** o slot é Elmo e o item lido é uma bota
- **THEN** o item não é guardado e a interface oferece "Usar mesmo assim" e "Tentar de novo"

### Requirement: Equipamento por personagem

O equipamento capturado SHALL ser salvo em `gear.json`, por personagem (nome e classe do log; sem nome no log, o jogador escolhe um salvo ou digita), com a data de cada slot, e ficar só na máquina: nunca enviado ao provedor de IA nem à telemetria. Um arquivo ausente ou inválido MUST valer como vazio.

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

### Requirement: Equipamento atual nas views Build, Upgrades e Craft

Os itens capturados do personagem ativo SHALL substituir os da build importada nos mesmos slots, e os slots pulados num percurso completo SHALL ficar vazios; sem equipamento capturado a build MUST ficar como estava. O preço da build MUST ser guardado por equipamento, nunca mostrado para outro.

Código: `crates/build/src/overlay.rs` (`Build::with_equipment`), `src-tauri/src/builds.rs` (`Builds::active`, `price_key`)

#### Scenario: Elmo capturado sobre a build

- **WHEN** há uma build importada e o elmo capturado difere do dela
- **THEN** Build, Upgrades e Craft mostram o elmo capturado e os demais slots da build

#### Scenario: Sem código do PoB

- **WHEN** só há equipamento capturado
- **THEN** a view Build mostra o personagem e o equipamento, e oferece importar a árvore

### Requirement: Idade dos slots e aviso de que não há atualização automática

A view Build SHALL mostrar a idade de cada slot capturado ("há 3 dias") e MUST dizer que o app não vê quando o painel do personagem é aberto ou mudado, então o equipamento só muda com uma nova captura.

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
