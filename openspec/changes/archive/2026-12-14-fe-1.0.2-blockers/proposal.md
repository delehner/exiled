## Why

O QA do 1.0.2 (B3) achou o F2 sobre o equipamento batendo no limite de requisições do trade depois de umas 5 teclas, com erro em vez de preço. O Denilson pediu (coordenador, 2026-12-14): o F2 sempre checa o preço, o mesmo item não é buscado de novo enquanto o resultado é novo (decisão do coordenador: cotação por 10 min, sem anúncios ou erro por 2 min), o limite é respeitado com fila e espera ("aguardando o limite, N s") em vez de falha, e uma busca e um fetch por busca de verdade. Também pediu (R-F2-005) que a busca editável abra mesmo quando nenhum mod do item foi reconhecido. Pedidas explicitamente por ele, contam como aprovadas (ADR 0008 do handbook).

## What Changes

- **Fila no limite:** a checagem de um item que excede o limite espera a vez (até 60 s), sem enviar nada enquanto espera, e o overlay e o selo do F2 mostram "Aguardando o limite de buscas do trade: N s" (evento `trade-wait`); passa de 60 s, recusa como antes.
- **Um resultado por item, com validade:** a cotação de um item (texto, opções, liga) vale 10 minutos, "sem anúncios" ou um erro vale 2 minutos (o limite não é guardado); o mesmo item apertado de novo nesse tempo não busca e mostra a idade da cotação ("2 min ago"); depois, a tecla busca de novo. Duas teclas ao mesmo tempo dividem uma busca. O cache de 5 minutos do trade continua para as outras buscas.
- **Edit search sem mods casados:** com nenhuma linha reconhecida, a busca editável (tipo base) é oferecida para o jogador escolher os filtros.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `price-check`: limite com fila e espera; resultado por item com validade; Edit search sem mods casados.

## Impact

`crates/pricing/src/lib.rs` (`price_rare`, `queued`, `on_trade_wait`), `crates/pricing/src/trade/query.rs` e `trade/mod.rs` (`editable`), `src-tauri/src/league.rs`, `src-tauri/src/lib.rs` (`search_was_built`), `src/Hud.svelte`, `src/lib/ItemHub.svelte`, locales, `CHANGELOG.md`.
