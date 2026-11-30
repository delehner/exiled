## Why

Depois de testar o build 1.0 o Denilson perguntou: "Onde fica a aba de craft? É difícil de achar. Só posso craftar os itens da minha build? E se eu quiser fazer um item personalizado?" Hoje o Craft só abre a partir de um price check ou de um espaço da build/melhorias, e o cabeçalho dele diz "Craft: Onslaught Core, Weapon 1". Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- **Aba Craft** na barra de abas (ícone de bigorna, desenhado com as regras do `Icon.svelte`), entre Melhorias e Riqueza. Com 7 abas a barra continua cabendo na largura mínima: quebra em duas linhas, centralizada.
- **Tela de início do Craft** com três origens: o último item checado no preço (o padrão quando há um), um espaço da minha build, ou um item personalizado. Escolher só navega; o plano roda sozinho na tela de plano, como hoje.
- **Item personalizado**: escolher classe e tipo de base (lista com busca, dos dados de craft), o nível do item, e adicionar mods do conjunto que aquela base e aquele nível permitem (busca), cada um com seletor de tier ("T1+", como hoje) e, opcionalmente, um marcado como fraturado ou profanado. O backend valida o alvo (limite de prefixos e sufixos de um raro, mods do mesmo grupo que se excluem, mod que a base não rola, tier que o nível não alcança, mais de um fraturado, profanados além do limite) e a tela mostra mensagens traduzidas; "Planejar" só liga sem problemas.
- O último item personalizado fica em memória enquanto o app roda (não é salvo em disco). "Trocar item" volta à tela de início.
- Os pontos de entrada atuais (botão Craft do price check, Melhorias, Build, Guia) continuam e abrem a aba Craft já no plano.
- `CraftSource::Custom` no backend; comandos `craft_catalog`, `craft_mod_pool` e `craft_validate_custom` (módulo `crafting::custom`). Textos novos nos 7 catálogos; sem dependência nova.

## Capabilities

### Modified Capabilities

- `overlay-shell`: a rota `craft` passa a ter aba própria e alvo opcional.
- `crafting-ui`: tela de início, item personalizado e validação do alvo (requisitos adicionados abaixo).

## Impact

- `crates/crafting/src/custom.rs`, `src-tauri/src/{crafting,lib}.rs`, `src/App.svelte`, `src/lib/{CraftSources,CraftCustom,CraftPanel,craftCustomStore.svelte,nav.svelte,Icon,domain}`, 7 catálogos de i18n, mock do `design/preview`.
- Inegociáveis: nada é lido do jogo nem enviado a ele; nenhuma requisição nova (catálogo, conjunto de mods e validação vêm dos dados de craft locais). Um item personalizado não tem preço de compra no trade, só o plano de craft. Sem dependência nova.
