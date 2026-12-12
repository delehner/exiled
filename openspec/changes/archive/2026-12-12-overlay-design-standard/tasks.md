## 1. Padrão declarado

- [x] 1.1 `DESIGN.md` na raiz: princípios, tokens, primitivas, ícones, janelas no jogo, i18n, acessibilidade, telas de referência e o que não fazer
- [x] 1.2 `CLAUDE.md` aponta para o `DESIGN.md` (preview, monkey e capturas num artefato)

## 2. Verificação

- [x] 2.1 `scripts/design-lint.mjs` no `npm run check` e em `npm run lint:design`, com exceções comentadas; zero achados hoje
- [x] 2.2 `scripts/design-lint.test.mjs` cobre cada regra, os falsos positivos conhecidos e o repositório limpo
- [x] 2.3 `.github/workflows/app.yml` roda quando o lint muda

## 3. Ferramentas

- [x] 3.1 `scripts/add-lucide.mjs` no repositório (versão fixada do `lucide.ts`, unpkg ou pasta local)
- [x] 3.2 `scripts/shoot.mjs` para as capturas do preview
