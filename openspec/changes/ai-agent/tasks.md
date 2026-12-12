## 1. crates/agent

- [x] 1.1 Trait `LlmProvider` (mensagens + `ToolSpec` → streaming de texto e tool use)
- [x] 1.2 Provedor Anthropic (Messages API com tools e streaming, prompt caching, thinking devolvido intacto); ids de modelo conferidos na documentação oficial e vindos das configurações
- [x] 1.3 Loop: modelo → `ToolCall` → `TurnBudget::admit` → `ToolBackend::call` → resultado; para em `TurnLimits::MAX_TOOL_CALLS` e força resposta em texto
- [x] 1.4 Prompt de sistema (todo número vem de ferramenta, com origem; nunca estima preço nem probabilidade; a permissão de trade vai para o primeiro `price_item`)
- [x] 1.5 Testes com provedor falso, sem rede: limite de chamadas, segunda busca de trade recusada, ferramenta desconhecida recusada, erro de ferramenta repassado, progresso só com opt-in, rollback em erro e cancelamento; fixtures SSE e servidor HTTP local

## 2. Shell

- [x] 2.1 `src-tauri/src/agent.rs`: `impl ToolBackend`; um `TurnBudget` por mensagem; `TradePermit` por valor; progresso só como `SharedProgress`
- [x] 2.2 Comandos `agent_send`, `agent_cancel`, `agent_reset`, `get_agent_history`, `set_api_key`, `clear_api_key`, `has_api_key`, `open_api_key_page`; eventos `agent-message` e `agent-tool`
- [x] 2.3 Chave no cofre (`keyring-core` + `windows-native-keyring-store`); `docs/dependencies.md` atualizado

## 3. Configurações e UI

- [x] 3.1 Campos do assistente em `settings.rs` e a seção `AssistantSettings.svelte` no `SettingsPanel.svelte`, com onboarding da chave
- [x] 3.2 `AgentPanel.svelte` com streaming, origem dos números, ferramentas usadas e aviso do que é enviado
- [x] 3.3 `docs/install.md`: seção do assistente

## 4. Verificação

- [x] 4.1 fmt/clippy/test, `npm run check && npm run build` locais; clippy do app para Windows
- [ ] 4.2 CI verde (App: Build no Windows) e teste manual com uma chave real (pergunta do critério de aceite)
- [x] 4.3 Ligar `last_checked` (#63) e as ferramentas de guia, upgrades e crafting (#64, #65, #67) (PR de integração do 1.0)
