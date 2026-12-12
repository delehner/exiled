## Why

O Denilson pediu: "seria legal mostrar o total de wealth permitindo o usuário trocar entre exalteds e divines". Hoje a aba Wealth mostra o total como um de três blocos do mesmo tamanho e a unidade num seletor genérico (Chaos, Exalted, Divine e outras moedas), longe do número. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- O total de riqueza da liga selecionada (último registro: moedas + equipamento) vira o número em destaque no topo da aba, grande e com pouco texto; moedas e equipamento ficam em dois blocos menores abaixo.
- Ao lado do total, uma troca compacta **Ex ⇄ Div**: dois botões com o ícone de cada moeda, `aria-pressed`, acessíveis por teclado. Ela substitui o seletor de unidade da aba Wealth (as outras views mantêm o seletor).
- A escolha usa a preferência de unidade que já existe (`set_view_unit`, view `wealth`), lembrada em `settings.json`; uma unidade salva que não seja Exalted ou Divine é lida como Exalted.
- Conversão só com taxas da mesma liga: em divines pelo preço do divine de cada registro (da liga selecionada), em exalteds a moeda base; as taxas atuais só entram se forem da liga selecionada. Sem taxa, o total fica na unidade em que foi avaliado e a troca fica desabilitada com uma dica.
- Uma dica "Convertido pela taxa de <liga>" quando o total aparece em outra unidade que não a da avaliação.
- Gráfico, blocos, variações e histórico seguem a mesma unidade. Em divines, os valores da aba têm 1 a 2 casas decimais; em exalteds, como antes (nenhuma acima de 100).

## Capabilities

### Modified Capabilities

- `wealth`: total em destaque e troca Ex ⇄ Div. A capacidade ainda não está em `openspec/specs/` (a change `wealth-tracking` segue aberta), então esta change só adiciona um requisito.
- `currency-units`: a aba Wealth deixa de ter o seletor genérico; o requisito `Unidade por view` do delta aberto da change `currency-units` foi ajustado direto (ela ainda não foi arquivada), e as duas arquivam em qualquer ordem.

## Impact

- `src/lib/WealthPanel.svelte`, `src/lib/Money.svelte` (`fineDivines`), os 7 catálogos em `src/lib/i18n/locales/` (`wealth.unitToggle`, `wealth.convertedAt`, `wealth.noRate`; sai `wealth.otherUnit`), `design/preview/mock/fixtures.ts` (`set_view_unit`), `README.md`, `CHANGELOG.md`.
- Sem mudança no backend, sem dependência nova; nada sai da máquina.
