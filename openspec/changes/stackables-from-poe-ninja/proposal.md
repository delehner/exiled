## Why

O preço do poe2scout para empilháveis atrasa em relação à Currency Exchange do jogo: Omen of Amelioration saía a 41 ex no poe2scout contra 20 ex no jogo (Runes of Aldur). A exchange do trade não tem anúncios online para ele e a do jogo não tem API pública. O poe.ninja tem API de economia documentada e pública, e segue a exchange. Decisão do Denilson (poe.ninja "Recomendado"): o app consulta o poe.ninja direto, sem cache em backend nosso ("vai congestionar"). O poe.ninja não abre da rede dele (bloqueio de IP do provedor), então o app precisa de um caminho claro quando ele não responde.

## What Changes

- Empilháveis (`Rarity: Currency`) passam a ser precificados pelo poe.ninja (PoE2), liga selecionada em Settings, uma requisição por categoria no máximo a cada 30 min, só quando um empilhável é precificado.
- Sem resposta do poe.ninja (conexão falha), ele fica de lado por 1 min e vale o poe2scout, rotulado "poe2scout (estimativa)" com uma dica sobre VPN ou Cloudflare WARP.
- Preço digitado pelo jogador ("seu preço"), por item e por liga, guardado só no computador, vale mais que qualquer fonte.
- A linha de fonte mostra "poe.ninja · <liga> · há X min".
- O preço vem do par Exalted Orb do próprio item (detalhes do poe.ninja, uma requisição só para o item precificado, cache de 30 min por item e liga) quando ao menos uma unidade foi negociada nele; senão, do preço em divine da visão geral convertido pela taxa da divine. Motivo: Omen of Amelioration saía a 109 ex pela conversão via divine, contra 50 ex : 1 no jogo e 45,86 ex no par Exalted do poe.ninja. A linha de fonte diz de qual par veio o preço.
- Texto de privacidade e `CLAUDE.md` passam a citar o poe.ninja; ADR 0011 substitui o ponto 5 do ADR 0004.
