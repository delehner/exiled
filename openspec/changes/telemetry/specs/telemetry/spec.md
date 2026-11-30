## ADDED Requirements

### Requirement: Toggle visível, desligado por padrão

O overlay SHALL ter um toggle visível de telemetria, desligado por padrão. Ligar o toggle SHALL abrir o termo (o que é coletado, para quê, onde fica, como desligar e pedir exclusão) e MUST NOT ligar a telemetria sozinho.

Código: `src/lib/TelemetryToggle.svelte`, `src/lib/TelemetryTerms.svelte`, `crates/domain/src/telemetry.rs` (`TelemetryConsent::default`)

#### Scenario: Instalação nova

- **WHEN** o jogador abre o app pela primeira vez
- **THEN** a telemetria está desligada e nada é enviado

#### Scenario: Ligar

- **WHEN** o jogador liga o toggle
- **THEN** o termo aparece e o envio só começa depois do aceite

### Requirement: Aceite do termo vigente

Só o aceite do termo vigente SHALL ligar a telemetria, gravando nos settings a versão do termo, os tipos de dado e um id de instalação aleatório. Um aceite de outra versão MUST ser recusado.

Código: `src-tauri/src/telemetry.rs` (`accept_telemetry_terms`), `crates/telemetry/src/lib.rs` (`new_install_id`)

#### Scenario: Termo desatualizado na tela

- **WHEN** o aceite chega com uma versão de termo diferente da que o app traz
- **THEN** o aceite é recusado e a telemetria continua desligada

### Requirement: Termo novo exige novo aceite

Um tipo de dado novo ou termo novo SHALL exigir novo aceite antes de qualquer envio; o que estava na fila MUST ser descartado.

Código: `crates/domain/src/telemetry.rs` (`state_for`), `src-tauri/src/telemetry.rs` (`tick`)

#### Scenario: Termo novo

- **WHEN** o app sobe com um `TERMS_VERSION` maior que o aceito
- **THEN** o estado vira `NeedsConsent`, a fila é descartada e nada é enviado até o novo aceite

### Requirement: Desligar na hora

Desligar MUST parar o envio na hora, descartar o que não foi enviado e limpar o aceite, de modo que religar mostre o termo de novo. Salvar os settings MUST NOT alterar o consentimento.

Código: `src-tauri/src/telemetry.rs` (`turn_off_telemetry`), `src-tauri/src/lib.rs` (`set_settings`), `src-tauri/src/settings.rs` (`telemetry`)

#### Scenario: Desligar e religar

- **WHEN** o jogador desliga e religa a telemetria
- **THEN** o envio para na hora, a fila é descartada e o termo aparece de novo ao religar

### Requirement: Coleta sem input extra

A coleta SHALL usar só o item já parseado de cada price check. A telemetria MUST NOT acrescentar leitura de clipboard, input ao jogo nem busca de trade, e o mesmo item checado de novo sem mudança MUST NOT contar duas vezes.

Código: `src-tauri/src/lib.rs` (`price_check` → `Telemetry::on_check`), `crates/telemetry/src/lib.rs` (`Collector::on_check`)

#### Scenario: Mesmo item de novo

- **WHEN** o jogador checa duas vezes seguidas o mesmo item sem mudança
- **THEN** só um registro entra no lote

### Requirement: Craft deduzido de dois checks

Dois checks seguidos do mesmo item com diff compatível com uma currency SHALL virar observação de craft; ambíguos são ponderados e diffs sem explicação são descartados. A explicação SHALL ficar atrás da trait `Inference` (regras em `RuleInference`).

Código: `crates/telemetry/src/craft.rs` (`Detector`, `Inference`, `RuleInference`)

#### Scenario: Craft detectado

- **WHEN** o jogador checa o mesmo raro antes e depois de uma currency que acrescentou um mod
- **THEN** uma observação de craft com a currency deduzida (Exalted) entra no lote

#### Scenario: Diff sem explicação

- **WHEN** dois checks seguidos do mesmo raro têm dois mods a mais ou um mod mantido com outro valor
- **THEN** nenhuma observação de craft é criada

### Requirement: Motor de crafting explica os crafts

Com dados reais da liga carregados (publicados ou em cache, nunca a liga sintética), o app SHALL plugar no detector o motor (`Engine::from_parsed` nos dois itens + `Engine::infer`, métodos agrupados nas currencies do registro); itens que os dados não mapeiam e erros do motor SHALL cair nas regras. Os itens parseados MUST NOT entrar no registro.

Código: `src-tauri/src/crafting.rs` (`EngineInference`), `src-tauri/src/telemetry.rs` (`set_inference`)

#### Scenario: Motor explica com dados reais

- **WHEN** os dados publicados da liga estão carregados e o jogador checa o mesmo raro antes e depois de um Exalted Orb
- **THEN** o motor ranqueia os métodos que explicam o mod novo e o registro leva Exalted com o peso do motor

### Requirement: Só campos parseados

Os registros SHALL conter só classe, base (exceto em itens mágicos), item level, raridade, chaves dos mods sem números, afixo, tier, fractured, currency deduzida, liga, versão do app e o id de instalação. Texto que não parece texto do jogo MUST descartar o registro.

Código: `crates/telemetry/src/record.rs` (`observe`, `valid_key`, `valid_name`)

#### Scenario: Item mágico

- **WHEN** o item checado é mágico
- **THEN** o registro não traz a linha de base (que é o nome mágico completo)

### Requirement: Nunca dado pessoal

Nome do item, valores dos mods, conta, personagem, texto do clipboard e dados do `Client.txt` MUST NOT ser enviados; o backend MUST NOT guardar IP.

Código: `crates/telemetry/src/record.rs`, backend no `exiled-site` (`api/`)

#### Scenario: Item com nome

- **WHEN** o item checado é um raro com nome
- **THEN** o registro enviado não contém o nome, os valores nem o texto do item

### Requirement: Envio em lote sem bloquear

Os dados SHALL ir ao nosso backend em lote, com retry e espera crescente, numa thread própria, sem bloquear o overlay. Um lote recusado como inválido MUST NOT ser reenviado.

Código: `crates/telemetry/src/queue.rs` (`Queue`, `Backoff`), `crates/telemetry/src/client.rs`, `src-tauri/src/telemetry.rs` (`start`, `send_due`)

#### Scenario: Backend fora do ar

- **WHEN** o envio falha por rede ou erro do servidor
- **THEN** o lote volta para a fila, a próxima tentativa espera mais (1 min dobrando até 1 h) e o overlay segue respondendo

#### Scenario: Lote recusado

- **WHEN** o backend recusa o lote como inválido (4xx que não seja 429)
- **THEN** o lote é descartado e não é reenviado

### Requirement: Agregação no servidor

O backend SHALL validar (formato, resultado possível para raridade e currency, limite por instalação), agregar com correção de viés e publicar `weights.json` por liga.

Código: backend no `exiled-site` (`api/`, `iac/`)

#### Scenario: Lote válido

- **WHEN** um lote válido chega dentro do limite da instalação
- **THEN** ele é guardado e entra na próxima agregação da liga

### Requirement: Pedido de exclusão

O jogador SHALL poder pedir a exclusão dos dados da instalação; o app MUST esquecer o id só depois que o backend confirmar.

Código: `src-tauri/src/telemetry.rs` (`request_telemetry_deletion`), `crates/telemetry/src/client.rs` (`delete`)

#### Scenario: Pedido de exclusão

- **WHEN** o jogador clica para pedir a exclusão
- **THEN** o app desliga a telemetria, envia o pedido com o id da instalação e, quando o backend confirma, esquece o id

### Requirement: Sem telemetria, só dados locais

Sem consentimento, os pesos de craft SHALL vir só de dados locais (`uniform` ou `local`, aprendidos dos próprios checks e crafts, que não saem da máquina); os agregados do servidor SHALL ser baixados e usados só com a telemetria ligada.

Código: `crates/telemetry/src/local.rs` (`LocalStore`), `crates/telemetry/src/weights.rs` (`origin_for`), `src-tauri/src/telemetry.rs` (`get_crafting_weights`)

#### Scenario: Jogador sem telemetria

- **WHEN** a telemetria está desligada
- **THEN** os pesos vêm dos dados locais, com origem `uniform` ou `local`, e nada é baixado do servidor

#### Scenario: Jogador com telemetria

- **WHEN** a telemetria está ligada e o backend publicou agregados da liga
- **THEN** os pesos vêm do servidor, com origem `server`

### Requirement: Pesos aprendidos no planner

O `EnginePlanner` do Craft view, dos upgrades e do agente SHALL usar os pesos de `get_crafting_weights` (por template de stat, `crafting::TemplateWeights`: fator sobre o peso dos dados, origem `local` ou `server`) e SHALL ser repesado quando eles mudam; sem pesos, fica o peso dos dados da liga.

Código: `crates/crafting/src/weights.rs` (`TemplateWeights`), `src-tauri/src/crafting.rs` (`reweigh`, `weighted`)

#### Scenario: Pesos locais no plano

- **WHEN** a telemetria está desligada e o jogador já checou itens da liga
- **THEN** os planos de craft usam os pesos locais e mostram a origem `local`

### Requirement: Origem dos pesos visível

Toda estimativa de craft SHALL mostrar a `WeightsOrigin`.

Código: `src/lib/TelemetryToggle.svelte` (origem no status), `src/lib/CraftPanel.svelte` (rótulo dos pesos em cada plano)

#### Scenario: Status da telemetria

- **WHEN** o jogador abre a seção de telemetria nas configurações
- **THEN** ela diz de onde vêm as chances de craft
