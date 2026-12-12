## 1. Parser

- [x] 1.1 Separar nome e base de item mágico pelos nomes dos afixos do texto avançado
- [x] 1.2 Fixtures: luva mágica (avançada e simples), item só com prefixo, só com sufixo, luva normal; tabela de capturas reais atualizada

## 2. Busca de trade

- [x] 2.1 "(Local)" em armaduras só para defesas
- [x] 2.2 Testes da busca da luva mágica, de armaduras e de itens normais; teste ao vivo ignorado (Gauze Wraps em Forbidden Rites)

## 3. Tela do item

- [x] 3.1 Um resultado de busca por vez (preço, confiança, anúncios), estado vazio único com "Relax filters"
- [x] 3.2 "edited search" só com filtros alterados; "Listings" com os filtros da última busca
- [x] 3.3 Testes das regras (`searchResult.test.mjs`)

## 4. Lista de bases, tipo e raridade

- [x] 4.1 `data/items` sob demanda, uma vez por dia, mesma política e recuo da lista de stats; sem lista, como antes
- [x] 4.2 Base de texto simples pelo trecho mais longo conhecido; reserva para o texto avançado; base na tela a partir da lista em memória
- [x] 4.3 `type` = base para joias, frascos, charms e waystones normais ou mágicos
- [x] 4.4 Raridade `magic` para mágicos com até 2 mods; raridade editável no editor
- [x] 4.5 Resultado de "Search again" de um aperto anterior descartado
- [x] 4.6 Testes: cache de `data/items`, falha sem tipo, busca por base, raridade, descarte por aperto
