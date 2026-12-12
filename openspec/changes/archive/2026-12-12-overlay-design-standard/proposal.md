## Why

O Denilson aprovou o padrão visual v2 ("ficou infinitamente melhor") e pediu que as regras de design fiquem declaradas no repositório, para que todo agente futuro mantenha cada tela no padrão. Hoje o padrão vive espalhado em `src/theme.css`, nos comentários das primitivas e em notas fora do repositório; nada impede uma tela nova de voltar à escala antiga, ao `Icon.svelte`, a glifos Unicode ou a cores soltas.

Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook). Não muda o comportamento do app: declara o padrão e o verifica no `npm run check`.

## What Changes

- **`DESIGN.md` na raiz** (em inglês, como os outros documentos): princípios, tokens, catálogo de primitivas (`.x-*` e `src/lib/ui/`), ícones (só Lucide, por `scripts/add-lucide.mjs`), regras das janelas no jogo (compactas, `--hud-fs`), i18n, acessibilidade, a tela de referência de cada padrão e uma lista do que não fazer.
- **`scripts/design-lint.mjs`** (Node, sem dependência), rodado por `npm run check` (e `npm run lint:design`), que falha em: escala antiga (`--fs-xs`, `--fs-sm`, `--fs-2xs`) fora do `theme.css`, import do `Icon.svelte` antigo, cor hex/rgb/hsl fora do `theme.css` e glifo Unicode usado como ícone; com uma lista de exceções comentada que só encolhe (entrada que não casa mais também falha). Testes em `scripts/design-lint.test.mjs`.
- **`scripts/add-lucide.mjs`** (antes fora do repositório) acrescenta ícones ao `src/lib/ui/lucide.ts` na versão fixada; **`scripts/shoot.mjs`** tira as capturas do preview para mostrar telas ao Denilson.
- `CLAUDE.md` manda seguir o `DESIGN.md` em todo trabalho de UI (mock no preview, view no monkey, capturas num artefato).
- CI: o **App: Build** passa a rodar também quando o lint muda.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `overlay-shell`: requisito novo "Padrão visual documentado e verificado".

## Impact

- `DESIGN.md` (novo), `CLAUDE.md`, `package.json` (`check`, `lint:design`), `.github/workflows/app.yml` (paths).
- `scripts/design-lint.mjs`, `scripts/design-lint.test.mjs`, `scripts/add-lucide.mjs`, `scripts/shoot.mjs` (novos); comentário de `src/lib/ui/lucide.ts`.
- Nenhuma mudança de Rust, de tela ou de texto ao jogador.
