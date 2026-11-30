## 1. Arquivo

- [x] 1.1 Ler o formato no exportador do PoB 2 (`BuildExportPoE2.lua`) e citar a fonte
- [x] 1.2 `game_id` nos dados da árvore; manifest regenerado
- [x] 1.3 `guide::build_file` com testes do conteúdo (sintético e build real com a árvore real)

## 2. Salvar

- [x] 2.1 `save_build_file` com o diálogo nativo (`rfd`, só Windows), pasta do Build Planner ou Documents, sem criar pasta, sem substituir sem perguntar
- [x] 2.2 Botão "Save .build" e texto do aviso
- [x] 2.3 Inegociável em `CLAUDE.md` e `openspec/config.yaml`; docs e `docs/dependencies.md`

## 3. Verificação

- [x] 3.1 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build`, `openspec validate`
- [ ] 3.2 Conferir no jogo que o Build Planner carrega o arquivo (Denilson)
