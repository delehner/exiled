## ADDED Requirements

### Requirement: Só BYOK, chave no cofre do sistema

O assistente SHALL usar só a chave de API do próprio jogador, guardada no Windows Credential Manager (`anthropic-api-key.exiled`, persistência local). A chave MUST NOT aparecer em `settings.json`, log, mensagem de erro ou binário, e SHALL sair da máquina só para o endpoint do provedor. O app MUST NOT oferecer IA hospedada nem cobrança.

Código: `src-tauri/src/agent.rs` (`set_api_key`, `clear_api_key`, `has_api_key`, `key_store`), `crates/agent/src/anthropic.rs` (`ApiKey`, `AnthropicProvider`)

#### Scenario: Guardar e apagar a chave

- **WHEN** o jogador cola a chave e depois clica em **Remove key**
- **THEN** a chave fica só no cofre e, depois de apagada, `has_api_key` devolve falso

#### Scenario: Chave só no cabeçalho

- **WHEN** o assistente faz uma requisição com a chave
- **THEN** a chave vai só no cabeçalho `x-api-key`, não no corpo, e `Debug` da chave imprime `ApiKey(***)`

#### Scenario: Chave recusada pelo provedor

- **WHEN** o provedor responde 401
- **THEN** o jogador vê "the API key was refused: check it in the settings", sem a chave no texto

### Requirement: Roda só com mensagem do jogador

O assistente SHALL rodar só quando o jogador envia uma mensagem (`agent_send`); nenhum timer, evento, linha de log, hotkey ou mudança de arquivo MUST disparar uma chamada ao provedor, e um prompt pré-preenchido pela navegação MUST NOT ser enviado sem clique. As ferramentas SHALL ser só leitura e MUST NOT enviar input ao jogo nem ler o clipboard ou a tela.

Código: `crates/agent/src/lib.rs` (`run_turn`), `src-tauri/src/agent.rs` (`agent_send`, `agent_cancel`), `src/lib/AgentPanel.svelte`

#### Scenario: Level up com o painel aberto

- **WHEN** o log registra um level up com o painel do assistente aberto
- **THEN** nenhuma chamada ao provedor acontece

#### Scenario: Cancelar

- **WHEN** o jogador clica em **Stop** durante uma resposta
- **THEN** o turno para antes do próximo trecho ou ferramenta e a conversa volta ao estado de antes da mensagem

### Requirement: Loop de ferramentas limitado por TurnBudget

Cada mensagem do jogador SHALL abrir um `TurnBudget` novo, e toda `ToolCall` SHALL passar por `TurnBudget::admit` antes de `ToolBackend::call`. Esgotadas as chamadas, a próxima requisição SHALL proibir ferramentas. Ferramenta desconhecida SHALL ser recusada sem chegar ao backend, e erro de ferramenta SHALL voltar ao modelo.

Código: `crates/agent/src/lib.rs` (`run_turn`, `run_tool`), `crates/domain/src/tools.rs`

#### Scenario: Limite de chamadas

- **WHEN** o modelo pede 9 chamadas numa mensagem
- **THEN** 8 chegam ao backend, a nona volta como `too_many_calls` e a requisição seguinte proíbe ferramentas

#### Scenario: Ferramenta desconhecida

- **WHEN** o modelo pede `read_clipboard` (fora de `ToolName::ALL`)
- **THEN** a chamada é recusada com `unknown_tool`, o backend não é chamado e o erro volta ao modelo

#### Scenario: Todo tool_use tem resultado

- **WHEN** o modelo pede várias ferramentas e algumas são recusadas
- **THEN** cada `tool_use` recebe um `tool_result`, com `is_error` nas recusadas

#### Scenario: Teto de requisições

- **WHEN** o modelo continua pedindo ferramentas desconhecidas
- **THEN** o turno para depois de `MAX_TOOL_CALLS + 2` requisições com erro e a conversa volta ao estado anterior

#### Scenario: Erro de ferramenta

- **WHEN** o modelo chama `build_summary` sem build importado
- **THEN** o modelo recebe `{"error": "no_build", "message": "no build imported"}` como resultado de erro

### Requirement: No máximo uma busca de trade por mensagem

O assistente SHALL buscar no trade só com "Let the assistant search trade" (desligada por padrão) e o trade ligados: no máximo uma busca + um fetch por mensagem, no primeiro `price_item`, gastando o `TradePermit` por valor, pelo rate limiter e sem retry. `build_cost` MUST NOT iniciar o preço do build.

Código: `src-tauri/src/agent.rs` (`price_rare_for_agent`, `Backend::price_item`), `crates/domain/src/tools.rs` (`TradePermit`, `TurnLimits::from_settings`)

#### Scenario: Segunda busca na mesma mensagem

- **WHEN** o modelo chama `price_item` para dois itens raros na mesma mensagem
- **THEN** só o primeiro recebe a permissão e o segundo volta como `trade_not_allowed`

#### Scenario: Rate limit do trade

- **WHEN** o rate limiter recusa a busca do assistente
- **THEN** a ferramenta responde `rate_limited` com a espera e nada é repetido

#### Scenario: Configuração desligada

- **WHEN** "Let the assistant search trade" está desligada e o modelo pede o preço de um item raro
- **THEN** nenhuma busca de trade acontece e a ferramenta responde `trade_not_allowed`

#### Scenario: Preço do build pelo agente

- **WHEN** o modelo chama `build_cost` sem preço calculado
- **THEN** a ferramenta devolve `null` e o modelo pede ao jogador que clique em "Price this build"

### Requirement: Progresso do log só com opt-in próprio

Do `Client.txt`, o assistente SHALL enviar ao provedor só nível, classe/ascendência e zona/nível da área, só com o log e "Share level and zone with the AI provider" (desligada por padrão) ligados, via `ProgressPermit::share`. Nome do personagem e outras linhas MUST NOT sair da máquina.

Código: `crates/domain/src/tools.rs` (`ProgressPermit`, `SharedProgress`), `src-tauri/src/agent.rs` (`Backend::log_progress`), `src/lib/AssistantSettings.svelte`

#### Scenario: Opt-in desligado

- **WHEN** o log está ligado mas o compartilhamento com o provedor está desligado
- **THEN** `build_summary` devolve `progress: null` e nenhuma ferramenta envia nível nem zona

#### Scenario: Opt-in ligado

- **WHEN** o log e o compartilhamento estão ligados e o modelo chama `build_summary`
- **THEN** o resultado traz nível, classe, zona e nível da área, sem o nome do personagem

### Requirement: Números com origem

O prompt de sistema SHALL exigir que todo número da resposta venha de uma ferramenta e cite a origem (`poe2scout`, `trade`, `craft_estimate`); o modelo MUST NOT estimar preço nem probabilidade. O painel SHALL mostrar as ferramentas usadas em cada resposta com a origem dos preços (evento `agent-tool`), o texto em texto puro (sem HTML) e o aviso do que é enviado ao provedor.

Código: `crates/agent/src/prompt.rs`, `crates/agent/src/lib.rs` (`ToolReport`), `src/lib/AgentPanel.svelte`

#### Scenario: Pergunta sobre upgrade

- **WHEN** o jogador pergunta qual o upgrade mais barato para o peitoral
- **THEN** a resposta traz preços vindos de ferramentas, cada um com a origem, e o painel lista as ferramentas usadas

### Requirement: Ferramentas respondem com as próprias features

As ferramentas SHALL responder como as views: `suggest_upgrades` é o `report` dos upgrades (sugestões cortadas em `limit`, 5 sem ele); `craft_plan` usa o planner do Craft view; `guide_next_steps` usa `guide::agent::next_steps`, com progresso do log só por `ProgressPermit::share`.

Código: `src-tauri/src/agent.rs`, `upgrades.rs` (`report`), `crafting.rs` (`craft_plan_for_agent`), `guide.rs` (`agent_next_steps`)

#### Scenario: Upgrades pelo agente

- **WHEN** o modelo chama `suggest_upgrades` com `budget_divines` 10 e `limit` 3
- **THEN** recebe o mesmo plano que o Upgrades view mostra para 10 divines, com as 3 melhores sugestões

### Requirement: Último item checado pelo agente

`price_item` com `last_checked` SHALL ler o `last_check` do app: com a cotação da checagem do jogador, SHALL devolvê-la sem nova busca; sem cotação, SHALL precificar o item pelas regras de `price_item` (busca no trade só com o `TradePermit` da mensagem); sem checagem, SHALL responder `no_item`.

Código: `src-tauri/src/agent.rs` (`Backend::price_item`), `src-tauri/src/lib.rs` (`last_check`)

#### Scenario: Último item já cotado

- **WHEN** o jogador checou um raro com preço e o modelo chama `price_item` com `last_checked`
- **THEN** recebe aquele preço sem gastar o `TradePermit` e sem nova busca no trade

#### Scenario: Nenhum item checado

- **WHEN** o modelo chama `price_item` com `last_checked` antes de qualquer checagem
- **THEN** recebe `{"error": "no_item"}`

### Requirement: Provedores atrás de uma trait, modelo nas configurações

O assistente SHALL falar com provedores pela trait `LlmProvider`, com a Anthropic primeiro (Messages API em streaming, prompt caching, thinking devolvido sem mudança). O id do modelo SHALL vir de `settings.json` (`assistant_model`, padrão `claude-sonnet-5-5`) e MUST NOT ser fixo no crate `agent`. Login OAuth em assinatura de consumidor MUST NOT ser usado.

Código: `crates/agent/src/provider.rs`, `crates/agent/src/anthropic.rs`, `src-tauri/src/settings.rs` (`assistant_model`, `AssistantProvider`)

#### Scenario: Troca de modelo

- **WHEN** o jogador escolhe `claude-opus-5-5` nas configurações
- **THEN** a próxima mensagem usa esse modelo sem mudança de código

#### Scenario: Modelo inválido

- **WHEN** o jogador digita um id com espaço ou maior que 100 caracteres
- **THEN** o salvamento é recusado; um id inválido lido do arquivo volta ao padrão

#### Scenario: Requisição à Anthropic

- **WHEN** o assistente envia uma mensagem
- **THEN** a requisição usa `anthropic-version` 2026-10-21, `stream: true`, `cache_control` no system e no topo, e não envia `temperature`, `top_p` nem `top_k`

#### Scenario: Provedor desconhecido no arquivo

- **WHEN** `settings.json` traz um `assistant_provider` que esta versão não conhece
- **THEN** o resto das configurações é mantido e o provedor volta a `anthropic`
