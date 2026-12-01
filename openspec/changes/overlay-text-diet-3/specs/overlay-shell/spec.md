## ADDED Requirements

### Requirement: Ações e ajuda de bater o olho

Toda ação SHALL ser um ícone com no máximo uma palavra; ação de ícone inequívoco MAY ser só o ícone, com `aria-label`, `title` e foco visível. Frase com mais de cerca de 8 palavras SHALL ir para uma dica ou ser cortada; estado vazio SHALL ser uma linha curta e uma ação. Avisos de privacidade MUST ficar visíveis em uma linha cada.

Código: `src/lib/ItemHub.svelte`, `src/lib/UpgradesPanel.svelte`, `src/lib/CraftPanel.svelte`, `src/lib/FilterPanel.svelte`

#### Scenario: Barra de ações de um raro

- **WHEN** o jogador confere um anel raro
- **THEN** a barra mostra um funil (Filtros), "Preço", "Anúncios", uma bigorna (Guia de craft) e "Comprar" numa linha, e cada ícone sem palavra diz o nome no leitor de tela e no hover

#### Scenario: Melhorias sem build

- **WHEN** não há build importada
- **THEN** a tela mostra "Nenhuma build importada.", uma dica com a explicação e o botão "Abrir Build"

### Requirement: Ajuda das Configurações em dica

A ajuda de um campo das Configurações MUST NOT aparecer como parágrafo abaixo dele: SHALL abrir numa dica flutuante. Só a linha curta de privacidade dos campos que leem ou enviam dados fica visível.

Código: `src/lib/Setting.svelte`, `src/lib/SettingsPanel.svelte`

#### Scenario: Ajuda da Liga

- **WHEN** o jogador toca ou foca o (i) do campo Liga
- **THEN** uma dica curta explica que vazio segue a liga atual, sem citar a fonte da lista, e nada aparece abaixo do campo
