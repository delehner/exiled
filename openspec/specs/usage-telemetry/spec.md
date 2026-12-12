# usage-telemetry Specification

## Purpose

Telemetria opcional de uso e de jogatina (issue #68, `docs/telemetry.md`): consentimento separado por tipo de dado, todos desligados por padrão, e termos novos perguntam de novo. Os eventos só têm enums e números, a jogatina identifica o personagem só por um id local aleatório, os lotes são limitados, amostrados e auditáveis no app, e tudo pode ser excluído pelo ID pseudônimo da instalação.

## Requirements

### Requirement: Consentimento separado por tipo de dado

A telemetria SHALL ter um toggle por tipo de dado nos termos (Craft, Uso do app, Jogatina do `Client.txt`), todos desligados por padrão. Um evento ou registro MUST ser enfileirado e enviado só quando o jogador aceitou os termos vigentes **e** ligou o toggle do tipo dele; ligar um tipo MUST NOT liberar outro. Aceitar sem nenhum tipo ligado MUST ser recusado.

Código: `crates/domain/src/telemetry.rs` (`TelemetryConsent::allows`, `accept`), `crates/telemetry/src/lib.rs` (`Collector::track`)

#### Scenario: Só Uso do app

- **WHEN** o jogador aceita os termos com só "Uso do app" ligado
- **THEN** eventos de uso são enfileirados e os de jogatina e os registros de craft não

#### Scenario: Nada sem consentimento

- **WHEN** a telemetria está desligada, ou ligada sem aceite dos termos vigentes
- **THEN** nada é enfileirado, nem na lista de auditoria, e nenhum relógio de tela ou sessão de jogo é mantido

### Requirement: Termos novos perguntam de novo

Os termos da versão 2 SHALL exigir novo aceite de quem aceitou a versão 1: o estado vira `needs_consent`, o que estava na fila MUST ser descartado e nada é enviado, de nenhum tipo, até o novo aceite.

Código: `crates/domain/src/telemetry.rs` (`state_for`), `src-tauri/src/telemetry.rs` (`tick`)

#### Scenario: Quem aceitou a versão 1

- **WHEN** o app com `TERMS_VERSION` 2 abre com um consentimento salvo na versão 1
- **THEN** o toggle pede para ler os novos termos e nenhum envio acontece até o aceite

### Requirement: Termos completos e ID pseudônimo da instalação

Os termos SHALL dizer o que é coletado por tipo, para quê, onde fica, por quanto tempo (craft 180 dias; uso e jogatina 13 meses), como desligar e como pedir exclusão, e SHALL mostrar o ID pseudônimo da instalação com um botão para copiá-lo e o pedido de exclusão. O aviso de privacidade MUST ficar visível ao lado dos toggles. Os textos MUST existir nos 7 idiomas.

Código: `src/lib/TelemetryTerms.svelte`, `src/lib/TelemetryToggle.svelte`, `src/lib/i18n/locales/`

#### Scenario: Copiar o id

- **WHEN** o jogador aperta "Copiar ID" nos termos
- **THEN** o ID pseudônimo da instalação vai para a área de transferência, sem ser enviado a lugar nenhum

### Requirement: Eventos só com enums e números

Todo evento SHALL ser um valor do enum tipado `TelemetryEvent`, em que cada campo é um enum, um booleano ou um número dentro de uma faixa; MUST NOT existir campo de texto livre. Texto que precise virar dado (classe do item, id do plano de craft, classe do personagem) MUST ser mapeado para um enum e descartado. O backend SHALL validar a mesma allowlist e recusar o lote inteiro diante de qualquer valor fora dela.

Código: `crates/domain/src/telemetry/events.rs`, `exiled-site/api/validate.js`

#### Scenario: Texto não passa

- **WHEN** um evento com texto onde se espera um enum (um caminho, uma mensagem, um nome de zona) é desserializado
- **THEN** ele é recusado e nada é enfileirado

#### Scenario: Configuração alterada

- **WHEN** o jogador muda uma configuração
- **THEN** o evento leva o nome da chave e um valor booleano, percentual ou de idioma, nunca um caminho

### Requirement: Jogatina sem nomes

Os eventos de jogatina (subida de nível, zona, tempo por ato, mortes, passivas por id de nó, duração da sessão) SHALL só existir com o consentimento de jogatina. O personagem MUST ser identificado só por um UUID aleatório guardado localmente; o nome do personagem, o nome da zona, o chat e nomes de jogadores MUST NOT estar em nenhum evento, lote ou log.

Código: `crates/telemetry/src/gameplay.rs`, `crates/telemetry/src/events.rs` (`Characters`)

#### Scenario: Subida de nível

- **WHEN** o log mostra que o personagem subiu de nível e a jogatina está ligada
- **THEN** o evento leva o nível, a classe como enum e o UUID do personagem, sem o nome

#### Scenario: Interface não envia jogatina

- **WHEN** a interface tenta enviar um evento de jogatina pelo comando de eventos
- **THEN** o comando recusa

### Requirement: Lote limitado, amostrado e auditável

Os eventos SHALL ir em lote (no máximo 100 por envio, fila de no máximo 1000) com a mesma espera crescente em falha, e os de alta frequência SHALL ser amostrados com um peso. Desligar SHALL descartar a fila na hora. "Ver dados enviados" SHALL listar o que aguarda envio como sai, o envelope do lote uma vez e o título "últimos N de M" se a fila for maior que a lista.

Código: `crates/telemetry/src/events.rs`, `src-tauri/src/telemetry.rs` (`send_events_due`, `get_telemetry_events`)

#### Scenario: Auditar

- **WHEN** o jogador abre "Ver dados enviados"
- **THEN** vê o envelope do lote uma vez e os itens que aguardam envio em JSON, o mais novo primeiro, com o título "últimos N de M" quando a fila é maior que a lista

### Requirement: Exclusão por id de instalação

O pedido de exclusão SHALL apagar no servidor tudo que foi guardado para o id da instalação (registros de craft, eventos de uso e de jogatina), e o app SHALL esquecer o id e os UUIDs de personagem guardados localmente.

Código: `src-tauri/src/telemetry.rs` (`request_telemetry_deletion`), `exiled-site/api/index.js` (`postDeletion`)

#### Scenario: Excluir

- **WHEN** o jogador pede a exclusão
- **THEN** o servidor apaga os dados do id, e o app desliga a telemetria e esquece o id e os UUIDs

### Requirement: Mortes só do personagem em jogo

O parser do `Client.txt` SHALL reportar `<nome> has been slain.` (linha de sistema, nunca chat) como evento de morte, e o app MUST contar para a telemetria só a morte do personagem em jogo, nunca a de outro jogador, e nenhuma enquanto o log não tiver nomeado o personagem. A contagem sai como `deaths` junto com a sessão, só com o consentimento de jogatina.

Código: `crates/log_watcher/src/parse.rs` (`slain`), `src-tauri/src/telemetry.rs` (`on_log_events`)

#### Scenario: Morte de outro jogador

- **WHEN** o log mostra que outro jogador foi morto
- **THEN** nada é contado

#### Scenario: Ato vem dos dados

- **WHEN** a zona está na exportação RePoE `world_areas` com um ato
- **THEN** o evento leva esse ato; zona fora dos dados fica sem ato
