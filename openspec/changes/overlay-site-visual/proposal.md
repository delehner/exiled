## Why

O Denilson aprovou a unificação do overlay (`overlay-visual-consistency`: primitivos em `src/lib/ui/` e tokens `--ui-*`), mas recusou o restyle do site que tentava seguir o overlay (exiled-site PR #23, fechado): "não gostei do site do jeito que ficou... principalmente as tags. Acho que o movimento talvez deveria ser inverso e implementar o visual do site no overlay e não o inverso." O visual de referência passa a ser o do site como está na `main` do exiled-site (`site/src/style.css`), e o overlay é que vai até ele.

Ele também pediu, antes do próximo teste, duas coisas:

- **Desfazer** depois das ações destrutivas de um clique (remover a build, apagar um registro da Riqueza, limpar a memória do inventário, remover a chave da API, esquecer o personagem): hoje um clique errado perde o dado na hora. Na revisão, a remoção da chave da API ficou sem desfazer: é um dado sensível e precisa sair do cofre na hora.
- **Glifos dos chips**: o ▲ e o ● ficaram pesados dentro do selo redondo (chips do Assistente e da Privacidade).

Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- **Visual do site no overlay**, só pelos tokens `--ui-*`/paleta de `src/theme.css` e pelo CSS dos primitivos de `src/lib/ui/` (estrutura, comportamento, `aria-*` e test ids iguais):
  - cantos quase retos como no site: `--radius` 4 px, botões 3 px; o raio de pílula (`--ui-radius-pill`) vira o mesmo raio do cartão do site;
  - `Chip` com o estilo da `.tag` do site: retangular, Cinzel em caixa alta com espaçamento largo, borda tracejada em tom de pedra para o neutro e, para os tons, borda sólida e fundo apagado como a `.tag-launch`; o glifo sai do selo redondo e fica pequeno, leve e na cor do tom (resolve o ▲ e o ● pesados);
  - `Section` com o cabeçalho das seções do site: título em Cinzel dourado e o filete dourado com o losango (o divisor `.section::before/::after`);
  - botões como a `.btn` do site: Cinzel, cantos de 3 px; o principal continua a placa de bronze, o secundário o `.btn-ghost`;
  - `Row` e `Tile` com a moldura dupla dos cartões do site (`inset` de 3 px e filete claro);
  - mini HUD (selo do item, ícones do inventário, pílula do guia) com os mesmos tokens de superfície, borda e raio. Os tamanhos de que o `hud.rs` depende (`PILL_*`, `TOAST_SIZE`, altura, padding e line-height usados no ajuste) não mudam.
- **Desfazer** (depois substituído pela confirmação em dois passos no próprio botão, change `inputs-monkey-hideout`: o requisito saiu desta change): quatro das ações destrutivas (todas menos a chave da API, que é removida na hora) passam a ficar pendentes por cerca de 6 s, com um aviso "Desfazer" embaixo do overlay. Enquanto o aviso está na tela o item some da vista, mas nada foi apagado; "Desfazer" o traz de volta. Só quando o aviso expira a ação é de fato executada (o mesmo comando de antes). Passar o mouse ou o foco no aviso pausa a contagem. Uma nova ação destrutiva, ou uma ação que dependa da pendente (importar outra build, adicionar um registro, iniciar uma captura), conclui a pendente antes; as conclusões rodam em fila, na ordem dos cliques. Sair pelo tray conclui a pendente antes de fechar (o Rust emite `flush-pending` e espera até 500 ms pelo `pending_flushed`); travamento ou encerramento forçado deixam a ação sem efeito, o lado seguro. Textos nos 7 idiomas.
- **Linha de status** (nível, classe, zona, personagem) sempre numa linha só a 520 px, em qualquer idioma: chips compactos e reticências na classe e na zona, com o texto inteiro na dica.

## Impact

- `src/theme.css`, `src/lib/ui/*`, `src/Hud.svelte`, `src/lib/GuidePill.svelte`: apresentação.
- Novos `src/lib/undoQueue.ts` (com testes), `src/lib/undo.svelte.ts` e `src/lib/ui/UndoToast.svelte`; `BuildPanel`, `WealthPanel`, `SettingsPanel`, `CapturePanel` e `gear.svelte.ts` adiam o comando destrutivo. Chaves novas de i18n `undo.*` nos 7 catálogos.
- Rust: o Sair do tray espera a conclusão (`QuitFlush`, comando `pending_flushed`, evento `flush-pending`); nenhuma configuração nova.
- Risco: travar ou matar o app durante os 6 s deixa a ação sem efeito (o dado continua lá), que é o lado seguro.
