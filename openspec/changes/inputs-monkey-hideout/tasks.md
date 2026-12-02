## 1. Campos numéricos

- [x] 1.1 `src/lib/numberInput.ts` (filtro, faixa, separador do idioma, vazio) com testes
- [x] 1.2 `src/lib/ui/NumberField.svelte` em todos os campos numéricos (Riqueza, Configurações, guia, log, Craft, Melhorias, preço fixado, filtros do trade, filtro de loot)
- [x] 1.3 Validação no Rust: Riqueza, Melhorias, Craft, preço fixado, com testes

## 2. Monkey harness

- [x] 2.1 `scripts/monkey.mjs` com semente e `npm run monkey` (Playwright só de desenvolvimento)
- [x] 2.2 Job `.github/workflows/monkey.yml` com filtro `paths:` e sem PR em draft
- [x] 2.3 Corrigir o que o monkey achou (lista abaixo)

## 3. Compra instantânea

- [x] 3.1 `instant_buyout` no `TradeListing` pelo `hideout_token`, sem guardar o token, com teste
- [x] 3.2 Etiqueta e "Ir ao hideout" na lista; "Copiar sussurro" segue nos anúncios com sussurro

## 4. Confirmação em dois passos

- [x] 4.1 `src/lib/ui/ConfirmAction.svelte` (✓ na hora; ✕, Esc, clique fora e 5 s cancelam)
- [x] 4.2 Build, registro da Riqueza, memória do inventário, personagem e chave da API
- [x] 4.3 Sair o aviso, a fila e o `quit_after_flush`/`pending_flushed`; textos nos 7 idiomas

## 5. Verificação

- [x] 5.1 `cargo fmt`, clippy (workspace e Windows), `cargo test --workspace --exclude exiled`
- [x] 5.2 `npm run check`, `npm run build`, `npm test`, `npm run monkey`
- [x] 5.3 `openspec validate --all --strict`

## Bugs achados pelo monkey

- [x] Texto em campo numérico (o "0dsadasd" do teste 20): Riqueza, nível do guia, preço fixado e orçamento das Melhorias eram `type="text"` sem filtro; os `type="number"` aceitavam `e`, `-` e colar. Todos agora no `NumberField`.
- [x] Aviso `assignment_value_stale` do Svelte ao adicionar ou tirar runa no item personalizado do Craft (`CraftCustom.svelte`) e ao carregar as unidades (`moneyStore.svelte.ts`): atribuição de objeto a estado usada como valor de retorno. O mesmo padrão corrigido em `gear.svelte.ts` (evento `gear-changed`) e no editor de grupos do Craft.
- [x] Revisão de 18215e7: com casas decimais, três dígitos após o separador viravam agrupamento ("0.125" → 125, "1.50" + "0" → 1500). Ao digitar, o primeiro "." ou "," é decimal em qualquer idioma (em pt-BR "12.5" virava 125 em 1723efa); ao colar só se adivinha sem ambiguidade; casas a mais são cortadas. O monkey confere que o valor depois do blur é o número mostrado.
- [x] Revisão de 7215ff2: ao colar, um separador sozinho fora do idioma virava agrupamento (pt-BR "12.5" → 125, en "2,5" → 25, ".25" depois de "1500" → 150025). Agora só é agrupamento antes de exatamente três dígitos; o pedaço colado é lido sozinho e depois inserido; em campo de inteiros a fração é cortada com aviso (`aria-describedby`).
- [x] Revisão de b6a8c4a: colar "1.375" (en) ou "1,375" (pt-BR) dava 1375. Num campo com casas, um separador sozinho agora é sempre decimal; agrupamento só sem ambiguidade. Colar "-5" depois de "12" é ignorado com aviso (antes dava 125).
