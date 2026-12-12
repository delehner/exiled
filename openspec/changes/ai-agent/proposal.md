## Why

Fase 5 do `docs/plan.md`, no escopo do 1.0 decidido pelo Denilson (2026-11-30, issue #66): um assistente LLM com a chave do próprio jogador (BYOK) que responde perguntas sobre build, preços, upgrades, guia e crafting usando só as ferramentas tipadas de `crates/domain/src/tools.rs` (ADR 0009). Decisão dele no mesmo dia: a IA é só BYOK, sem IA hospedada na conta dele e sem cobrança. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Novo `crates/agent` (puro, sem Tauri, sem runtime async): trait `LlmProvider` (tool calling normalizado, texto em streaming), provedor Anthropic primeiro (Messages API com tools e streaming, `anthropic-version` 2026-10-21, prompt caching de tools + system e da conversa, blocos de thinking devolvidos intactos), parser SSE próprio, prompt de sistema e o loop `run_turn` limitado por `TurnBudget`. Nenhum id de modelo no crate.
- `src-tauri/src/agent.rs`: `impl domain::ToolBackend` sobre o estado do app; comandos `agent_send`, `agent_cancel`, `agent_reset`, `get_agent_history`, `set_api_key`, `clear_api_key`, `has_api_key`, `open_api_key_page`; eventos `agent-message` (texto em streaming) e `agent-tool` (ferramenta, uso de rede e origem dos preços).
- Chave no Windows Credential Manager via `keyring-core` + `windows-native-keyring-store` (a forma atual do crate `keyring`, v4), justificados em `docs/dependencies.md` (ADR 0004).
- Configurações: provedor (`anthropic`), modelo (`claude-sonnet-5-5` por padrão, sugestões Haiku 5.5 e Opus 5.5, qualquer id aceito), "Let the assistant search trade" e "Share level and zone with the AI provider", ambas desligadas por padrão. Um só campo de modelo em vez de um por nível: o loop usa um modelo por mensagem, e um segundo campo sem uso seria configuração morta.
- `src/lib/AgentPanel.svelte` (botão **Ask** no cabeçalho, rota `agent` do `nav`): chat com streaming, ferramentas usadas e origem dos números, aviso do que vai ao provedor; `src/lib/AssistantSettings.svelte` com a seção do assistente nas configurações.

## Capabilities

### New Capabilities

- `ai-agent`: assistente BYOK, provedores, loop de ferramentas, chave no cofre e painel de chat.

### Modified Capabilities

(nenhuma; os contratos de `TurnBudget`, `TradePermit` e `ProgressPermit` já estão na `main` e são só consumidos)

## Impact

- Issue #66; branch `agent/66-ai-agent`, PR em draft.
- `crates/agent/**` (novo), `src-tauri/src/agent.rs` (novo), `src-tauri/src/settings.rs`, `src-tauri/src/builds.rs` (dois acessores `pub(crate)`), `src-tauri/src/lib.rs` (ponto de contato), `src/lib/SettingsPanel.svelte`, `src/lib/AssistantSettings.svelte` (novo), `src/lib/types.ts` (`Settings`), `src/lib/AgentPanel.svelte` (novo), `src/App.svelte` (ponto de contato), `docs/dependencies.md`, `docs/install.md`, `CLAUDE.md`, `README.md`.
- Ferramentas de guia, upgrades e crafting respondem com as próprias features (`guide::agent::next_steps`, `upgrades::report`, `craft_plan_for_agent`); `price_item` de `last_checked` lê o `last_check` do app (integração do 1.0 com #63, #64, #65 e #67).
- Inegociáveis da GGG respeitados: nenhuma entrada ao jogo, nenhuma leitura de clipboard, no máximo uma busca de trade por mensagem com permissão, do `Client.txt` só nível, classe/ascendência e zona com opt-in próprio. Sem telemetria: nada vai ao nosso backend.
