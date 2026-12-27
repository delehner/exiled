# usage-telemetry Specification

## Purpose

Telemetria opcional de uso e de jogatina (issue #68, `docs/telemetry.md`): consentimento separado por tipo de dado, todos desligados por padrão, e termos novos perguntam de novo. Os eventos só têm enums e números, a jogatina identifica o personagem só por um id local aleatório, os lotes são limitados, amostrados e auditáveis no app, e tudo pode ser excluído pelo ID pseudônimo da instalação.

## Requirements

### Requirement: Consentimento separado por tipo de dado

A telemetria SHALL ter um toggle por tipo de dado (Craft, Uso do app, Jogatina do `Client.txt`), nenhum pré-marcado; "Aceitar tudo" SHALL ligar todos num clique do jogador. Um evento MUST ser enviado só com os termos vigentes aceitos **e** o tipo dele ligado; um tipo MUST NOT liberar outro, e aceitar sem nenhum MUST ser recusado. Cada tipo SHALL ser revogável em Ajustes › Privacidade.

Código: `crates/domain/src/telemetry.rs` (`allows`, `accept`), `crates/telemetry/src/lib.rs` (`track`)

#### Scenario: Só Uso do app

- **WHEN** o jogador escolhe por tipo e aceita os termos com só "Uso do app" ligado
- **THEN** eventos de uso são enfileirados e os de jogatina e os registros de craft não

#### Scenario: Aceitar tudo

- **WHEN** o jogador aperta "Aceitar tudo" na tela de consentimento
- **THEN** o aceite é gravado com a versão vigente dos termos e todos os tipos oferecidos, e o envio só começa a partir daí

#### Scenario: Nada sem consentimento

- **WHEN** a telemetria está desligada, ou ligada sem aceite dos termos vigentes
- **THEN** nada é enfileirado, nem na lista de auditoria, e nenhum relógio de tela ou sessão de jogo é mantido

### Requirement: Termos novos perguntam de novo

Os termos da versão 2 SHALL exigir novo aceite de quem aceitou a versão 1: o estado vira `needs_consent`, o que estava na fila MUST ser descartado e nada é enviado, de nenhum tipo, até o novo aceite. Em `needs_consent` o overlay SHALL mostrar a tela de consentimento; "Agora não" SHALL limpar o aceite antigo e deixar tudo desligado.

Código: `crates/domain/src/telemetry.rs` (`state_for`), `src-tauri/src/telemetry.rs` (`tick`, `turn_off_telemetry`), `src/lib/ConsentScreen.svelte`

#### Scenario: Quem aceitou a versão 1

- **WHEN** o app com `TERMS_VERSION` 2 abre com um consentimento salvo na versão 1
- **THEN** a tela de consentimento aparece e nenhum envio acontece até o novo aceite

#### Scenario: Agora não depois de termos novos

- **WHEN** o jogador aperta "Agora não" com o estado em `needs_consent`
- **THEN** o aceite antigo é limpo, a telemetria fica desligada e a tela não volta até outros termos novos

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

### Requirement: Consentimento de um clique

Na primeira execução e em `needs_consent`, o overlay SHALL mostrar uma tela curta com um primário, "Aceitar tudo", e dois secundários visíveis, "Escolher" e "Agora não". Antes do clique ela SHALL dizer numa linha o que vai, que vai para um servidor nos EUA e que é revogável, com links aos Termos e à Privacidade. Nada MUST ser enviado antes do clique; instalar MUST NOT valer como aceite.

Código: `src/lib/ConsentScreen.svelte`, `src/lib/consent.ts`

#### Scenario: Primeira execução

- **WHEN** o jogador abre o app pela primeira vez
- **THEN** a tela de consentimento aparece com a telemetria desligada e a linha "só contagens e categorias, nunca nomes ou chat, para um servidor nos Estados Unidos, revogável em Ajustes › Privacidade", e nada é enviado até ele apertar "Aceitar tudo" ou "Salvar escolhas"

#### Scenario: Escolher e salvar escolhas

- **WHEN** o jogador aperta "Escolher", liga só "Jogatina" e aperta "Salvar escolhas"
- **THEN** a mesma tela mostra um toggle por tipo oferecido, todos desligados, e o aceite é gravado com a versão vigente dos termos e só o tipo "Jogatina"; sem nenhum tipo ligado, "Salvar escolhas" fica desabilitado

#### Scenario: Agora não visível

- **WHEN** a tela aparece
- **THEN** "Agora não" é um botão com borda, no tamanho do texto do corpo e com o contraste de texto do DESIGN.md, ao lado de "Escolher", logo abaixo do primário

#### Scenario: Agora não

- **WHEN** o jogador aperta "Agora não" na primeira execução
- **THEN** tudo fica desligado e a tela não volta nesta máquina, a não ser com termos novos sobre um aceite

#### Scenario: Ligar depois do Agora não

- **WHEN** depois do "Agora não" o jogador liga a telemetria em Ajustes › Privacidade e aceita os termos com só "Uso do app"
- **THEN** o aceite é gravado com a versão vigente dos termos e só eventos de uso são enviados

#### Scenario: Telemetria ligada

- **WHEN** o app abre com a telemetria ligada nos termos vigentes
- **THEN** a tela não aparece

#### Scenario: Versão e idiomas

- **WHEN** a tela aparece em qualquer um dos 7 idiomas
- **THEN** os textos estão traduzidos e a versão vigente dos termos aparece embaixo

#### Scenario: Política de privacidade

- **WHEN** o jogador aperta "Política de privacidade" com o app em pt-BR
- **THEN** o navegador abre a URL fixa no app `https://exiledoverlay.com/pt-br/privacy/` (em outro idioma, `https://exiledoverlay.com/privacy/`), só nesse clique
