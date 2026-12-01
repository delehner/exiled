## Why

O Denilson pediu, para a 1.0 (lançamento em 2026-12-11): "seria bom se todo o UI do overlay tivesse o mesmo padrão". A referência escolhida por ele é a pílula de mapa do guia ativo: superfície escura com borda fina e cantos arredondados, um ícone à esquerda, um bloco de duas linhas (título claro "Assunto · fatos", detalhe apagado embaixo), ações só com ícone à direita (✓ ✕) e espaçamento compacto e constante. Ele também quer a "dieta de texto": ícone e dica no lugar de palavra. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

Hoje cada aba resolveu isso de um jeito: botões de texto ("Trocar build", "Remover", "Reimportar do PoB", "Recapturar", "Restaurar padrões", "Calibrar", "Limpar"), raios de 3 a 14 px, espaçamentos e tamanhos de fonte diferentes, e chips com glifos soltos diferentes ("? +7 espaços sem preço", "! Desatualizado", "≠").

## What Changes

- **Tokens únicos** em `src/theme.css` (`--ui-*`): superfície, borda (normal, suave, destaque), raio (cartão e pílula), espaçamento (`--ui-pad-y`, `--ui-pad-x`, `--ui-gap`, `--ui-stack`), escala de texto (título e detalhe), tamanho de ícone e de ação. Os raios gerais (`--radius-sm`, `--radius`, `--radius-lg`) passam a 6, 8 e 10 px.
- **Primitivos em `src/lib/ui/`**, só com os tokens da paleta:
  - `Row`: ícone à esquerda, título e detalhe apagado, ações de ícone à direita, alvo de clique opcional (a mesma anatomia da pílula);
  - `IconAction`: botão só com ícone, com `aria-label` e dica (`title`), tons neutro, ok, perigo e destaque, e estado pressionado;
  - `Chip`: um estilo só, com tom (info, warn, error, ok, mais neutral e magic) e glifo num selo redondo (substitui `src/lib/Chip.svelte`);
  - `Section`: cabeçalho de seção (título, (i) e ações de ícone);
  - `Tile`: ladrilho de grade (espaços do Custo da build, níveis de custo), com faixa de tom embaixo;
  - `EmptyState`: estado vazio ou de erro com ícone, uma linha e a ação.
- **Telas migradas**: Preço/central do item (comparar e perguntar ao assistente viram ícones, ações do tipo de item, estoque na Riqueza como `Row`), Build (trocar e remover build, importar árvore, árvore ao vivo, edições locais, captura de equipamento), Custo da build (cabeçalho, chips, níveis e espaços como `Tile`, ações do espaço e reprecificar/cancelar como ícones), Guia (avisos abertos da campanha como `Row` com ✓ ✕, passos e equipamento do guia com ações de ícone), Riqueza (cabeçalho, chip "Automático", preço da build e apagar registro como ícones), Configurações (navegação das seções só com ícones, cabeçalhos `Section`, restaurar atalhos, calibrar/limpar inventário, chave da API, verificar atualização), Melhorias (cabeçalho e estado vazio), Craft (trocar item, cancelar, melhorias, remover grupo) e Assistente (parar, nova conversa).
- **Mini HUD**: o selo do item, os ícones do inventário, o aviso e a calibração usam os mesmos tokens (`--ui-surface`, `--ui-border`, `--ui-radius-pill`); o cancelar da calibração vira ícone. `GuidePill.svelte` e `hud.rs` não mudam.
- Ação de fato principal continua com palavra (Importar, Capturar equipamento, Precificar, Adicionar registro, Planejar, Enviar, Salvar). Consentimento e termos da telemetria e avisos de privacidade continuam com texto.

## Impact

Só apresentação (`src/`). **Comportamento inalterado**: nenhum comando, evento, configuração ou dado novo; os mesmos cliques fazem as mesmas coisas, com os mesmos `aria-label`, ids e `aria-*` (as palavras que saíram da tela continuam como nome acessível e dica). Nenhuma chave de i18n nova. Nada muda no Rust.
