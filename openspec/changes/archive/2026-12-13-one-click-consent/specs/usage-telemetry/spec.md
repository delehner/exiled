## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: Consentimento de um clique

Na primeira execução e em `needs_consent`, o overlay SHALL mostrar uma tela curta com um primário, "Aceitar tudo", e dois secundários visíveis, "Escolher" e "Agora não". Antes do clique ela SHALL dizer numa linha o que vai, que vai para um servidor nos EUA e que é revogável, com links aos Termos e à Privacidade. Nada MUST ser enviado antes do clique; instalar MUST NOT valer como aceite.

Código: `src/lib/ConsentScreen.svelte`, `src/lib/consent.ts`

#### Scenario: Primeira execução

- **WHEN** o jogador abre o app pela primeira vez
- **THEN** a tela de consentimento aparece com a telemetria desligada e o texto "dados pseudônimos, ligados a um ID aleatório da instalação (Jogatina também a um ID aleatório por personagem), nunca aos seus nomes; cada tipo envia só o que “Escolher” lista; nunca nomes de conta ou de personagem, chat ou o que você digita; para um servidor nos Estados Unidos, revogável em Ajustes › Privacidade", e em “Escolher” cada tipo diz exatamente o que envia (B6 do QA 1.0.2), e nada é enviado até ele apertar "Aceitar tudo" ou "Salvar escolhas"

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
