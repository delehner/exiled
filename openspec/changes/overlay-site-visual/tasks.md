## 1. Visual do site

- [x] 1.1 Tokens e paleta em `src/theme.css` (raios, botões, cabeçalhos, moldura)
- [x] 1.2 `Chip` no estilo da `.tag` do site, glifo leve fora do selo
- [x] 1.3 `Section` com o filete e o losango do site; `Row` e `Tile` com a moldura dos cartões
- [x] 1.4 Mini HUD e `GuidePill` só pelos tokens, sem mudar tamanhos

## 2. Desfazer (substituído pela confirmação em dois passos da change `inputs-monkey-hideout`)

- [x] 2.1 `src/lib/undo.svelte.ts` (uma ação pendente, 6 s, pausa, concluir antes de outra) e `src/lib/ui/UndoToast.svelte`
- [x] 2.2 Remover build, apagar registro da Riqueza, limpar memória do inventário, esquecer personagem (a chave da API sai na hora)
- [x] 2.4 Fila de conclusões em `src/lib/undoQueue.ts` com testes; Sair do tray conclui a pendente (`src-tauri/src/lib.rs`)
- [x] 2.5 Linha de status numa linha a 520 px em todos os idiomas
- [x] 2.3 Chaves `undo.*` nos 7 idiomas

## 3. Verificação

- [x] 3.1 `npm run check`, `npm run build`, `npm test`
- [x] 3.2 `openspec validate --all --strict`
- [x] 3.3 Capturas antes/depois em pt-BR a 520 px e o recorte site × overlay
