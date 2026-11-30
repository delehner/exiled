## Why

Na issue #72 (mais estratégias de craft e otimizador), o Denilson decidiu (comentário de 2026-11-30) que as estratégias do jogador ficam num **perfil totalmente local**, sem servidor e sem custo: salvas no diretório de configuração do app, e compartilhar é exportar/importar um texto copiável, como o código do PoB. O pedido de sessão que originou esta change classifica a feature como pós-1.0. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- O jogador salva estratégias de craft próprias num perfil local, no diretório de configuração do app.
- Exportar uma estratégia gera um código de texto copiável; importar um código colado a valida e salva no perfil.
- O otimizador de #72 passa a considerar as estratégias do perfil junto com as da biblioteca embutida.
- Nada vai a servidor; nenhum backend novo.

## Capabilities

### New Capabilities

- `user-strategies`: perfil local de estratégias de craft do jogador, com exportação e importação por texto.

### Modified Capabilities

(nenhuma)

## Impact

- Issue #72 (comentário de 2026-11-30); pós-1.0. Depende da biblioteca de estratégias e do otimizador (#72, branch local `agent/72-crafting-strategies`, ainda sem PR) e do motor (#57, PR #70).
- `crates/crafting` (formato de estratégia, validação) e `src-tauri` (arquivo do perfil, comandos de exportar/importar), UI do crafting. Caminhos exatos ainda não definidos.
