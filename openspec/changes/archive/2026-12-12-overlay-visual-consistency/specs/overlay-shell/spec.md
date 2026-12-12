## ADDED Requirements

### Requirement: Uma linguagem visual no overlay e no HUD

O overlay e o mini HUD SHALL seguir a anatomia da pílula de mapa do guia: superfície escura, borda fina, cantos arredondados, ícone, título claro sobre detalhe apagado e ações de ícone à direita, com os tokens `--ui-*` de `src/theme.css` e os primitivos de `src/lib/ui/`.

Código: `src/theme.css`, `src/lib/ui/`, `src/Hud.svelte`

#### Scenario: Selo do item no HUD (tokens)

- **WHEN** o selo do item e a pílula do guia aparecem no HUD
- **THEN** os dois usam a superfície, a borda e o raio de pílula dos tokens `--ui-*`

#### Scenario: Chips do Custo da build

- **WHEN** o custo tem espaços sem preço e está desatualizado
- **THEN** os dois chips têm o mesmo formato (pílula, borda fina, glifo num selo redondo) no tom de atenção

#### Scenario: Aviso aberto da campanha

- **WHEN** a campanha do guia tem um aviso aberto
- **THEN** ele aparece como a pílula do HUD: ícone, título, detalhe apagado e ✓ ✕ à direita

### Requirement: Ações secundárias só com ícone, sem mudar comportamento

Ação secundária SHALL ser um `IconAction` com `aria-label` e dica no idioma do overlay; só a ação de fato principal MAY ter palavra. A mudança de aparência MUST NOT mudar comportamento: os mesmos cliques, comandos, ids e `aria-*`.

Código: `src/lib/ui/IconAction.svelte`, `src/lib/BuildPanel.svelte`, `src/lib/BuildCostPanel.svelte`, `src/lib/SettingsPanel.svelte`

#### Scenario: Remover a build

- **WHEN** o jogador olha a build importada na aba Build
- **THEN** trocar e remover a build são ícones à direita do nome da classe, com "Trocar build" e "Remover" na dica e no leitor de tela, e o clique faz o mesmo de antes
