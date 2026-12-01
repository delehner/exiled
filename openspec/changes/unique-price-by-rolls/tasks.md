## 1. Preço

- [x] 1.1 Filtros do trade para únicos: nome, base, raridade `unique`, mínimos dos rolls, corrompido (`TradeFilters.name`, `TradeRarity::Unique`)
- [x] 1.2 `Pricer::price_rare`, `item_search`, `editable_search` e listagens aceitam únicos
- [x] 1.3 `price_event`: único pela busca do trade; preço base do poe2scout à parte (`base_price`)

## 2. Interface

- [x] 2.1 Filtros, anúncios e comprar para únicos; "Preço base do único" com dica
- [x] 2.2 "Por unidade" e faixa só para empilháveis
- [x] 2.3 Textos nos 7 catálogos

## 3. Testes

- [x] 3.1 Busca de único: nome, base, mínimos, corrompido, ida e volta dos filtros; único chega à fonte de raros
- [x] 3.2 Veredito do mesmo único melhor e pior rolado
