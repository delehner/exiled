## Why

Fase 5 do `docs/plan.md`, no escopo do 1.0 decidido pelo Denilson (2026-11-30, issue #66): um assistente LLM com a chave do próprio jogador (BYOK) que responde perguntas sobre build, preços, upgrades, guia e crafting usando só as ferramentas tipadas de `crates/domain/src/tools.rs` (ADR 0009). Decisão dele no mesmo dia: a IA é só BYOK, sem IA hospedada na conta dele e sem cobrança. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Novo `crates/agent` (puro, sem Tauri): trait `LlmProvider`, provedor Anthropic primeiro (Messages API com tools e streaming), modelos em arquivo de configuração, loop de ferramentas limitado por `TurnBudget`.
- `src-tauri/src/agent.rs`: `impl domain::ToolBackend` sobre o estado do app; comandos `agent_send`, `agent_cancel`, `set_api_key`, `clear_api_key`, `has_api_key`; eventos `agent-message` e `agent-tool`.
- Chave no cofre do sistema (crate `keyring`, dependência nova justificada em `docs/dependencies.md`, ADR 0004).
- Configurações: provedor, modelo por nível, "Let the assistant search trade" e "Share level and zone with the AI provider", ambas desligadas por padrão.
- `src/lib/AgentPanel.svelte`: chat com streaming, origem de cada número e aviso do que vai ao provedor.

## Capabilities

### New Capabilities

- `ai-agent`: assistente BYOK, provedores, loop de ferramentas, chave no cofre e painel de chat.

### Modified Capabilities

(nenhuma; os contratos de `TurnBudget`, `TradePermit` e `ProgressPermit` já estão na `main` e são só consumidos)

## Impact

- Issue #66; branch `agent/66-ai-agent` (worktree local com `crates/agent/` ainda não versionado, sem commit nem PR no momento desta change).
- `crates/agent/**` (novo), `src-tauri/src/agent.rs` (novo), `src-tauri/src/settings.rs`, `src/lib/SettingsPanel.svelte`, `src/lib/types.ts`, `src/lib/AgentPanel.svelte` (novo), `docs/dependencies.md`, `docs/install.md`.
- Ferramentas de guia, upgrades e crafting respondem "not available yet" até #64, #65 e #67 entrarem.
