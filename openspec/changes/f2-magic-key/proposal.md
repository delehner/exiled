## Why

Pedido do Denilson: o F2 deve ser a "tecla mágica": apontar para algo, apertar F2 e o exiled descobrir o que é e oferecer as ações certas. O Ctrl+C do PoE 2 só copia itens; habilidades da barra, nós da árvore, NPCs e o atlas não são copiáveis, e ler a tela ou a memória é proibido. Então o F2 continua sendo exatamente um Ctrl+C e a leitura do texto copiado; a view do item vira um roteador por tipo de item. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Classificação de todo tipo copiável pela linha `Item Class:` e pelo item lido: equipamento, frascos, talismãs, joias, moedas e empilháveis, presságios, runas, núcleos de alma, gemas de habilidade e de suporte (também sem lapidar), waystones, tablets, relíquias, chaves e fragmentos, diários de bordo, itens de missão e desconhecido.
- Cada tipo mostra só as suas ações; as ações automáticas existentes continuam desligadas por padrão.
  - Equipamento: preço, anúncios, comprar, craft, "Usar como meu item atual" (escolha de slot que já vem com os slots válidos para a classe, os dois anéis e os dois conjuntos de arma) e "Definir como alvo da build neste slot" (item desejado da build salvo localmente sobre o do PoB, com "restaurar PoB").
  - Frascos e talismãs: as de equipamento, sem alvo da build.
  - Moedas e empilháveis: preço e "atualizar Wealth".
  - Gemas: preço, nível e qualidade, "a build usa esta gema?" contra os grupos de habilidade da build importada, e "adicionar à build" como entrada local.
  - Waystones e tablets: preço, filtros, anúncios, comprar e craft.
  - Runas, núcleos de alma e presságios: preço e "o que faz", a partir do texto copiado.
  - Desconhecido: "Isso não é um item copiável; o F2 só identifica itens."
- Cabeçalho da view do item com uma etiqueta do tipo.
- Os dois usos de gear escrevem no GearStore do personagem ativo (igual a uma captura de um slot) e no alvo local da build, que alimenta Comparar, Upgrades e Craft. Nenhum usa um segundo Ctrl+C: o item é o do último aperto.

## Capabilities

### New Capabilities

- `item-kinds`: classificação por tipo e ações por tipo na view do item.

## Impact

- `crates/domain` (`kind.rs`, `capture.rs`), `crates/item_parser` (`Deserialize` já feito; `effect_lines`), `crates/build` (`BuildSummary::gem_uses`), `src-tauri` (`targets.rs`, `gear.rs`, `builds.rs`, `lib.rs`), `src/` (`ItemHub`, `KindActions`), 7 catálogos de i18n.
- Inegociáveis: o F2 segue com um único Ctrl+C por aperto manual e uma leitura da área de transferência; nada lê tela ou memória; as edições ficam na máquina (`build-targets.json`). Sem dependência nova.
