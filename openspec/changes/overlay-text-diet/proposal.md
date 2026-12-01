## Why

O Denilson achou o overlay poluído de texto ("muita coisa escrita; tooltips em vez de texto"). A referência é um cartão com título curto em negrito e uma linha curta e apagada. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook). Também corrige os achados da revisão da paleta: tons de estado próximos demais do dourado, barra empilhada distinguida só por cor, botões de personagem iguais para personagens iguais e a condição da nota de tiers iguais.

## What Changes

- Novo componente `Hint` (dica acessível: botão (i) ou o próprio rótulo, `aria-describedby`, abre por toque, foco ou passagem do mouse, Esc e clique fora fecham). Frases explicativas viram dicas; o texto visível fica em rótulos curtos, números e chips.
- Frases de status ("Personagem ?", "Só no clique", "Click-through ligado", "Tiers iguais", "Desatualizado") viram chips curtos com dica.
- Exceção: o aviso de privacidade ao lado de configurações que leem ou enviam dados continua visível, em uma linha ("Envia: ... · só com opt-in"), com os detalhes numa dica. Os termos da telemetria continuam por inteiro.
- Tons `--success`, `--caution`, `--danger` e `--info` separados em claridade e matiz do dourado e do texto apagado, ainda discretos.
- Barra empilhada com padrão por tom e o tom no título e no texto alternativo de cada segmento.
- "Quem está jogando?" mostra o nome do personagem; a nota de tiers iguais só aparece quando todos os preços vêm do poe2scout.
- Chaves de i18n sem uso removidas; os 7 idiomas mantidos.

## Impact

Só a UI (`src/`, textos i18n). Nenhum comando, evento nem dado novo.
