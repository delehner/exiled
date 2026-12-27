## Why

No 1.0.0, o Denilson apertou F2 sobre um item e o overlay abriu direto a tela de craft. A causa é a opção "Abrir o guia de craft" do grupo "Com F2" (Ajustes › Atalhos, campo `hotkey_open_craft`, da change `item-hub`): ligada, o `onCheck` do `App.svelte` mostra o Preço e logo em seguida navega para a sub-tela de craft com o último item checado (para itens normais, mágicos e raros). Na nova arquitetura de informação (change `overlay-ia-personagem-hub`) o Craft é uma ação, não um destino: o F2 deve cair sempre na visão geral do item (Preço: o item, o preço e as ações, "Craftar" entre elas), e os mockups v2 aprovados não têm mais essa opção no grupo "Com F2". Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- O F2 (atalho "Selecionar item") SHALL abrir sempre a visão geral do item na aba Preço, qualquer que seja o tipo ou a raridade do item e a tela que estava aberta; nenhuma configuração leva o aperto para o craft.
- A opção "Abrir o guia de craft" sai do grupo "Com F2" e o campo `hotkey_open_craft` sai do `settings.json`; um arquivo antigo com o campo ligado carrega normalmente e o campo é ignorado (some no próximo salvamento).
- O craft continua a um clique: o botão "Craftar" da visão do item abre a sub-tela de craft com o item como origem, com "Voltar" para o resultado.
- O evento de telemetria `setting_changed` mantém a chave `hotkey_open_craft` no esquema (o servidor aceita lotes antigos); o overlay só deixa de enviá-la.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `item-hub` (da change `item-hub`, ainda aberta): as ações automáticas do aperto passam de quatro para três (preço, anúncios, Riqueza), e o aperto sempre mostra a visão do item.

## Impact

- `src/App.svelte` (`onCheck`), `src/lib/routes.ts` (`routeForCheck`), `src/lib/nav.svelte.ts` (`showPriceCheck`), `src/lib/settings/Hotkeys.svelte`, `src/lib/settings/sections.ts`, `src/lib/types.ts`, `src/lib/telemetry.ts`, catálogos de `src/lib/i18n/locales/*` (chave `settings.hotkeyActions.craft` removida).
- `src-tauri/src/settings.rs` (campo `hotkey_open_craft` removido; teste de arquivo antigo).
- `README.md`, `docs/install.md`.
