## ADDED Requirements

### Requirement: Toggle visível com termo, desligado por padrão

O overlay SHALL ter um toggle visível de telemetria, desligado por padrão, que abre um termo dizendo o que é coletado, para quê, onde fica, como desligar e como pedir exclusão. Nenhum dado MUST ser enviado sem o aceite do termo vigente.

Código: `crates/domain/src/telemetry.rs` (`TelemetryConsent`, `TERMS_VERSION`), UI do toggle (planejado)

#### Scenario: Instalação nova

- **WHEN** o jogador abre o app pela primeira vez
- **THEN** a telemetria está desligada e nada é enviado

#### Scenario: Ligar

- **WHEN** o jogador liga o toggle
- **THEN** o termo aparece e o envio só começa depois do aceite

### Requirement: Consentimento versionado

O aceite SHALL gravar nos settings a versão do termo e os tipos de dado aceitos; um tipo de dado novo ou termo novo SHALL exigir novo aceite antes de qualquer envio. Desligar MUST parar o envio na hora e limpar o aceite, de modo que religar mostre o termo de novo.

Código: `crates/domain/src/telemetry.rs` (`state_for`, `turn_off`), `src-tauri/src/settings.rs` (planejado)

#### Scenario: Termo novo

- **WHEN** o app sobe com um `TERMS_VERSION` maior que o aceito
- **THEN** o estado vira `NeedsConsent` e nada é enviado até o novo aceite

#### Scenario: Desligar e religar

- **WHEN** o jogador desliga e religa a telemetria
- **THEN** o envio para na hora e o termo aparece de novo ao religar

### Requirement: Coleta automática sem input extra

A coleta SHALL aproveitar só o price check que o jogador já faz: cada item checado vira observação de mods, e checks seguidos do mesmo item com diff compatível com uma currency viram observação de craft (ambíguos descartados ou ponderados). A telemetria MUST NOT acrescentar leitura de clipboard, input ao jogo nem busca de trade.

Código: `src-tauri/src/lib.rs` (planejado), `crates/crafting/` (planejado)

#### Scenario: Craft detectado

- **WHEN** o jogador checa o mesmo item antes e depois de usar uma currency
- **THEN** uma observação de craft com a currency deduzida pelo diff entra no lote

### Requirement: Só campos parseados, nunca dado pessoal

Os registros SHALL conter só campos parseados (base, item level, raridade, ids e tiers dos mods, currency deduzida) e um id de instalação aleatório e revogável. Nome do item, conta, personagem, texto do clipboard e dados do `Client.txt` MUST NOT ser enviados; o backend MUST NOT guardar IP.

Código: `crates/domain/src/telemetry.rs`, backend no `exiled-site` (planejado)

#### Scenario: Item com nome

- **WHEN** o item checado é um raro com nome
- **THEN** o registro enviado não contém o nome nem o texto do item

### Requirement: Server-side, em lote e sem bloquear

Os dados SHALL ir ao nosso backend, em lote, com retry, sem bloquear o overlay; o backend SHALL validar (resultado possível para base/ilvl/currency, limite por instalação), agregar com correção de viés e publicar `weights.json` por liga, que o app baixa. O jogador SHALL poder pedir a exclusão dos dados da instalação.

Código: backend no `exiled-site` (planejado), `src-tauri/` (planejado)

#### Scenario: Backend fora do ar

- **WHEN** o envio falha
- **THEN** o lote fica para nova tentativa e o overlay segue respondendo

#### Scenario: Pedido de exclusão

- **WHEN** o jogador clica para pedir a exclusão
- **THEN** o app envia o pedido com o id da instalação e esquece o id

### Requirement: Sem telemetria, só dados locais

Sem consentimento, o motor SHALL usar só dados locais: pesos uniformes ou aprendidos na máquina a partir dos próprios checks e crafts (`WeightsOrigin::Uniform`, `Data` ou `Local`). Toda estimativa de craft SHALL mostrar a `WeightsOrigin`.

Código: `crates/domain/src/telemetry.rs` (`WeightsOrigin`), `crates/crafting/` (planejado: `WeightSource`)

#### Scenario: Jogador sem telemetria

- **WHEN** a telemetria está desligada
- **THEN** o plano de craft usa pesos locais e mostra a origem `uniform` ou `local`
