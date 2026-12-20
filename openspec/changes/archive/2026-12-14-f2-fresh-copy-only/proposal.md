## Why

Na auditoria do pacote 1.0.2 (R-INV-001): com **Copy the item for me** ligado, um aperto cujo Ctrl+C não mudou a área de transferência (slot vazio, o jogo ignorou a cópia, a espera de 500 ms acabou, ou o jogo fora de foco) ainda lia o texto que estava lá. O item copiado antes era então precificado, salvo como equipamento no slot sob o cursor e desenhado ali como se estivesse naquele lugar. A regra do Denilson: só vale a cópia fresca deste aperto, exatamente um Ctrl+C por aperto, e nunca o conteúdo antigo da área de transferência. A ordem foi explícita; a change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Com a cópia automática ligada, o aperto só usa o texto que o próprio Ctrl+C dele pôs na área de transferência (`domain::capture::press_text`). Sem cópia fresca o aperto fica vazio: "Nenhum item encontrado" com o jogo em foco, ou o aviso de jogo fora de foco. Nada é precificado, salvo como equipamento nem desenhado no inventário.
- Continua uma única leitura da área de transferência e no máximo um Ctrl+C por aperto.
- Com a cópia automática desligada (o fluxo de duas teclas), nada muda: o Ctrl+C do próprio jogador fez o texto, que é usado como está.

## Capabilities

### Modified Capabilities

- `price-check`: o texto antigo da área de transferência não vale com a cópia automática ligada.
