## Why

O Denilson aprovou a segunda passada (`overlay-text-diet-2`) e pediu mais: "aprovado! pode focar nisso, é o mais importante!!!". Menos texto e um overlay limpo, de bater o olho, é a prioridade dele para a 1.0. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook). Ela leva o mesmo padrão às telas que a segunda passada não tocou e corrige dois detalhes do preço pelo poe.ninja que apareciam no chip da fonte.

## What Changes

- Barra de ações do item só com ícones (Filtros, Preço, Anúncios, Guia de craft, Comprar e o (i)), do mesmo tamanho e igualmente espaçados, cada um com `aria-label` e `title`.
- Melhorias: "Filtro de loot" na linha do título; estados vazios (sem build, sem preço da build) em uma linha curta, uma dica e uma ação; o método de craft de cada sugestão vai para uma dica ao lado do chip; "Por espaço" com a ordenação na dica.
- Craft: veredito comprar × craftar numa dica ao lado da economia (o "não é realista" vira um chip de atenção); buscar preço e anúncios numa linha com ícones; trade desligado em uma linha com botão de configurações; "Melhorias" com ícone; a nota da política do diagrama vai para a dica.
- Início do Craft: abas com ícone e rótulo curto; estados vazios em uma linha com dica.
- Filtro de loot: voltar como ícone na linha do título; pasta num chip com lápis; opções com rótulo curto; base, preços, "Depois, no jogo" e FilterBlade em dicas.
- Assistente: a ação "Adicione nas configurações" sobe para a linha de status.
- Build: o × de esquecer o equipamento fica no título do painel e não quebra linha em 520 px.
- Riqueza: estado vazio e "sem preço da build" em uma linha com dica; a data do preço do equipamento na dica.
- Configurações: a ajuda de cada campo (como a da Liga) abre numa dica flutuante, nunca como parágrafo; a dica da Liga vira uma linha curta, sem citar a fonte da lista de ligas.
- i18n: chaves curtas novas nos 7 idiomas; removidas as que ficaram sem uso (`gear.instruction`, `gear.step`, `filter.blade.title`, `craft.tradeOffLink`, `craft.noBuyPriceSlot`, `craft.seeListings`). `cmp.mode.*` fica: é usada por chave dinâmica.
- Preço pelo poe.ninja: Divine Orb e Exalted Orb não citam par (`ninja_pair` nulo, o chip diz só "poe.ninja"); o volume do par Exalted conta unidades pelo preço do próprio par em divine (taxa ÷ taxa da divine), não pelo preço da visão geral.

## Impact

UI (`src/`, textos i18n) e `crates/pricing/src/ninja.rs`. Nenhum comando, evento nem dado novo. Fora os dois ajustes do poe.ninja, só a apresentação muda. Avisos de privacidade continuam visíveis em uma linha cada e os termos e o consentimento da telemetria ficam inteiros.
