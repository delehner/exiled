## 1. Conversor

- [x] 1.1 Crate `build_export`: porte do `BuildExportPoE2.lua` (passivas, ascendência, skills e supports, slots), relatório do que ficou de fora; atribuição MIT no código e no `NOTICE`
- [x] 1.2 Nome de arquivo limpo (`safe_file_stem`): caracteres que o Windows recusa, pontos e espaços nas pontas, nomes reservados, 100 caracteres
- [x] 1.3 Testes: código PoB real → formato documentado pela GGG; sem dados; efeito compartilhado; manifest; ids nos dados 1.0 (ignorado, com os arquivos gerados)

## 2. Dados

- [x] 2.1 `cargo xtask build-export-data` (tabelas do patch pelo `pathofexile-dat` fixado; `--check` contra o manifest)
- [x] 2.2 `data/build-export/manifest.json` do patch 1.0.0.2.3
- [x] 2.3 Workflows de release e de dados geram, conferem e publicam em `updates/data/build-export/`

## 3. App

- [x] 3.1 `copy_build_code`, `export_build_file`, `open_build_export_folder` (ACL em `overlay.toml`); download dos ids na partida, verificado e em cache
- [x] 3.2 `fs_save::save_file` devolve o caminho salvo
- [x] 3.3 Aba Build: "Copiar código PoB" com "Copiado", "Exportar .build" com caminho, "Abrir pasta", contagem do que ficou de fora e o (i) do upload; textos nos 7 catálogos; mocks do preview

## 4. Documentação

- [x] 4.1 `CLAUDE.md` e `openspec/config.yaml` (inegociáveis, layout), `NOTICE`, `data/NOTICE`, `data/build-export/README.md`
