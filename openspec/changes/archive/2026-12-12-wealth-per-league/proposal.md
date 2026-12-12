## Why

O Denilson joga duas ligas ao mesmo tempo (Runes of Aldur e Forbidden Rites) e relatou que a aba Wealth "fica mostrando wealth de outras ligas também". A regra dele vale para tudo: só a liga selecionada em Settings. Hoje `wealth.json` é uma lista única: os snapshots guardam a liga, mas as contagens que o jogador tem (`held`, digitadas ou vindas da pilha copiada) são globais, o preenchimento do formulário pega o último snapshot de qualquer liga, um snapshot no mesmo segundo de outra liga é substituído, o limite de 500 é dividido entre as ligas e a tela escolhe a liga pela taxa carregada no front (ou pelo último snapshot) e oferece um seletor com as outras. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- `wealth.json` versão 2: uma parte por liga (snapshots e contagens), nomes comparados sem diferença de maiúsculas; limite de 500 snapshots por liga.
- Migração da versão 1 sem perda: cada snapshot vai para a liga gravada nele; snapshots sem liga e as contagens (que nunca tiveram liga) ficam guardados à parte e passam para a liga selecionada na primeira vez que ela é conhecida (gravado na hora). Antes disso, a liga selecionada já os mostra como seus.
- Todo comando do Wealth (ver, adicionar snapshot, apagar, atualizar pela pilha copiada, inclusive pelo atalho, e o alvo mostrado na aba Price) lê e grava só a liga selecionada em Settings (ou a única liga atual do poe2scout com o campo em branco); sem liga, `no_league`.
- O snapshot é valorizado com as taxas da mesma liga; se a liga mudar no meio, nada é gravado. O equipamento só entra quando o preço da build é dessa liga.
- A tela mostra só a liga selecionada (vinda do backend); o seletor de outras ligas deixa de aparecer. Trocar a liga em Settings troca a aba Wealth.

## Capabilities

### Modified Capabilities

- `wealth`: armazenamento e exibição por liga, migração. A capacidade ainda não está em `openspec/specs/` (a change `wealth-tracking` segue aberta, falta a conferência no jogo), então esta change só adiciona requisitos; os dois requisitos que ela muda (`Snapshots locais e limitados`, `Gráfico do valor`) foram reescritos por liga direto no delta de `wealth-tracking`, e as duas arquivam em qualquer ordem.

## Impact

- `crates/pricing/src/wealth.rs` (`LeagueWealth`, `WealthLog` v2, migração), `crates/pricing/src/lib.rs`, `src-tauri/src/wealth.rs`, `src/lib/WealthPanel.svelte` (só a origem da liga), `src/lib/types.ts`, `design/preview/mock/fixtures.ts`.
- Arquivo de uma versão mais nova continua ignorado por versões antigas do app (começa vazio); a 2 lê a 1.
- Sem dependência nova; nada sai da máquina.
