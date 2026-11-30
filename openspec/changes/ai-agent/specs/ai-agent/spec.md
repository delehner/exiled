## ADDED Requirements

### Requirement: Só BYOK, chave no cofre do sistema

O assistente SHALL usar só a chave de API do próprio jogador, guardada no cofre do sistema operacional (Windows Credential Manager via `keyring`). A chave MUST NOT aparecer em `settings.json`, em log nem no binário, e SHALL sair da máquina só para o endpoint do provedor escolhido. O app MUST NOT oferecer IA hospedada nem cobrança.

Código: `src-tauri/src/agent.rs` (planejado: `set_api_key`, `clear_api_key`, `has_api_key`)

#### Scenario: Guardar e apagar a chave

- **WHEN** o jogador cola a chave e depois clica para apagá-la
- **THEN** a chave fica só no cofre e, depois de apagada, `has_api_key` devolve falso

#### Scenario: Chave fora do log

- **WHEN** o assistente faz uma requisição com a chave
- **THEN** a chave não aparece em `settings.json` nem no `exiled.log`

### Requirement: Roda só com mensagem do jogador

O assistente SHALL rodar só quando o jogador envia uma mensagem; nenhum timer, evento, linha de log ou mudança de arquivo MUST disparar uma chamada ao provedor. As ferramentas SHALL ser só leitura e MUST NOT enviar input ao jogo nem ler o clipboard.

Código: `crates/agent/` (planejado), `src-tauri/src/agent.rs` (planejado: `agent_send`, `agent_cancel`)

#### Scenario: Level up com o painel aberto

- **WHEN** o log registra um level up com o painel do assistente aberto
- **THEN** nenhuma chamada ao provedor acontece

### Requirement: Loop de ferramentas limitado por TurnBudget

Cada mensagem do jogador SHALL abrir um `TurnBudget` novo; toda `ToolCall` do modelo SHALL passar por `TurnBudget::admit` antes de `ToolBackend::call`, e o loop SHALL parar em `TurnLimits::MAX_TOOL_CALLS`. Ferramenta desconhecida SHALL ser recusada e erro de ferramenta SHALL ser repassado ao modelo.

Código: `crates/agent/` (planejado), `crates/domain/src/tools.rs`

#### Scenario: Limite de chamadas

- **WHEN** o modelo pede mais chamadas do que `MAX_TOOL_CALLS` numa mensagem
- **THEN** as chamadas além do limite são recusadas e o loop termina com uma resposta

#### Scenario: Ferramenta desconhecida

- **WHEN** o modelo pede uma ferramenta fora de `ToolName::ALL`
- **THEN** a chamada é recusada e o erro volta ao modelo

### Requirement: No máximo uma busca de trade por mensagem

O assistente SHALL buscar no trade só com "Let the assistant search trade" ligada (desligada por padrão) e com o trade ligado, no máximo uma busca + um fetch por mensagem, gastando o `TradePermit` por valor, pelo rate limiter e sem retry. `build_cost` MUST NOT iniciar o preço do build.

Código: `src-tauri/src/agent.rs` (planejado), `crates/domain/src/tools.rs` (`TradePermit`, `TurnLimits::from_settings`)

#### Scenario: Segunda busca na mesma mensagem

- **WHEN** o modelo chama `price_item` com busca de trade duas vezes na mesma mensagem
- **THEN** a segunda é recusada pelo `TurnBudget`

#### Scenario: Preço do build pelo agente

- **WHEN** o modelo chama `build_cost` sem preço calculado
- **THEN** a ferramenta devolve o último resultado ou nenhum, e a UI oferece o botão "Price this build"

### Requirement: Progresso do log só com opt-in próprio

Do `Client.txt`, o assistente SHALL enviar ao provedor só nível, classe/ascendência e zona/nível da área, e só com o log ligado e a configuração "Share level and zone with the AI provider" ligada (desligada por padrão, com texto dizendo que vai ao provedor escolhido), via `ProgressPermit::share`. Nome do personagem e outras linhas MUST NOT sair da máquina.

Código: `crates/domain/src/tools.rs` (`ProgressPermit`, `SharedProgress`), `src-tauri/src/agent.rs` (planejado)

#### Scenario: Opt-in desligado

- **WHEN** o log está ligado mas o compartilhamento com o provedor está desligado
- **THEN** nenhuma ferramenta envia nível nem zona ao provedor

### Requirement: Números com origem

O prompt de sistema SHALL exigir que todo número da resposta venha de uma ferramenta e cite a origem; o modelo MUST NOT estimar preço nem probabilidade. O painel SHALL mostrar a origem de cada número, as ferramentas usadas (evento `agent-tool`) e o aviso do que é enviado ao provedor.

Código: `crates/agent/` (planejado), `src/lib/AgentPanel.svelte` (planejado)

#### Scenario: Pergunta sobre upgrade

- **WHEN** o jogador pergunta qual o upgrade mais barato para o peitoral
- **THEN** a resposta traz preços vindos de ferramentas, cada um com a origem, e o painel lista as ferramentas usadas

### Requirement: Provedores atrás de uma trait, modelos em configuração

O assistente SHALL falar com provedores pela trait `LlmProvider`, com a Anthropic primeiro; os ids de modelo SHALL vir de arquivo de configuração, MUST NOT ser fixos no código. Login OAuth em assinatura de consumidor MUST NOT ser usado. Outros provedores (OpenAI, Google, Ollama) são opcionais e não bloqueiam o 1.0.

Código: `crates/agent/` (planejado)

#### Scenario: Troca de modelo

- **WHEN** o jogador escolhe outro modelo para o nível "raciocínio" nas configurações
- **THEN** a próxima mensagem usa esse modelo sem mudança de código
