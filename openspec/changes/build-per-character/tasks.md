## 1. Domínio

- [x] 1.1 `domain::build_link::BuildLibrary`: vínculo personagem → build, espaço sem personagem, migração, ofertas, limpeza do arquivo lido; testes (personagem novo sem build, volta ao antigo, migração)
- [x] 1.2 `BuildSummary::label` para a lista de builds salvas

## 2. App

- [x] 2.1 `builds.json` no lugar de `build.json`, com migração na partida (o arquivo antigo só sai depois de o novo ser escrito); teste
- [x] 2.2 `Builds::set_character` chamado por `Gear::push_to_builds`: troca a build quando o personagem ativo muda
- [x] 2.3 `import_build` e `clear_build` vinculam/desvinculam o personagem ativo; comandos `list_builds` e `choose_build` (ACL em `overlay.toml`)
- [x] 2.4 Esquecer um personagem apaga o vínculo; importar apaga só a árvore ao vivo daquele personagem

## 3. Overlay

- [x] 3.1 Aba Build: "Builds salvas" com "Usar", aviso de personagem sem build, chip "Build de <nome>"
- [x] 3.2 Pílula "Personagem mudou" pela troca do personagem ativo sem build (`src/lib/buildLink.ts`, teste)
- [x] 3.3 Textos nos 7 catálogos; mocks do preview
