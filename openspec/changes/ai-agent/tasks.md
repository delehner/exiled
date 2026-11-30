## 1. crates/agent

- [ ] 1.1 Trait `LlmProvider` (mensagens + `ToolSpec` → streaming de texto e tool use)
- [ ] 1.2 Provedor Anthropic (Messages API com tools e streaming); modelos em arquivo de configuração, ids conferidos na documentação oficial
- [ ] 1.3 Loop: modelo → `ToolCall` → `TurnBudget::admit` → `ToolBackend::call` → resultado; para em `TurnLimits::MAX_TOOL_CALLS`
- [ ] 1.4 Prompt de sistema (todo número vem de ferramenta, com origem; nunca estima preço nem probabilidade)
- [ ] 1.5 Testes com provedor falso, sem rede: limite de chamadas, segunda busca de trade recusada, ferramenta desconhecida recusada, erro de ferramenta repassado

## 2. Shell

- [ ] 2.1 `src-tauri/src/agent.rs`: `impl ToolBackend`; um `TurnBudget` por mensagem; `TradePermit` por valor; progresso só como `SharedProgress`
- [ ] 2.2 Comandos `agent_send`, `agent_cancel`, `set_api_key`, `clear_api_key`, `has_api_key`; eventos `agent-message` e `agent-tool`
- [ ] 2.3 Chave no cofre (`keyring`); `docs/dependencies.md` atualizado

## 3. Configurações e UI

- [ ] 3.1 Campos do assistente em `settings.rs` e na seção do `SettingsPanel.svelte`, com onboarding da chave
- [ ] 3.2 `AgentPanel.svelte` com streaming, origem dos números, ferramentas usadas e aviso do que é enviado
- [ ] 3.3 `docs/install.md`: seção do assistente

## 4. Verificação

- [ ] 4.1 fmt/clippy/test, `npm run check && npm run build`, CI verde
