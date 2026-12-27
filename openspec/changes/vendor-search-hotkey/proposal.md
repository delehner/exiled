## Why

No 1.0, o Denilson decidiu (2026-11-30, pergunta estruturada) que, com a janela do vendedor aberta, um aperto de um atalho deve fazer o Ctrl+F e colar o filtro do exiled, e o jogo destaca os itens. É o mesmo que a busca do baú do Awakened PoE Trade: só destaque no cliente, nenhuma ação no servidor. Isso muda a regra do projeto (a única entrada enviada ao jogo era o Ctrl+C do price check, ADR 0007), então fica desligado por padrão, com uma opção própria nas configurações. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Novo atalho `vendor_search` (padrão F6; livre no jogo e fora do F5/F9 do Awakened PoE Trade e do Exiled Exchange 2), registrado só com a configuração **Vendor search hotkey** (`vendor_hotkey`, desligada por padrão) ligada; a tecla é configurável como as outras e fica reservada mesmo com a opção desligada.
- Um aperto, só com a opção ligada e o Path of Exile 2 em primeiro plano (senão não faz nada): salva o texto do clipboard, escreve a busca do exiled, envia Ctrl+F, Ctrl+A e Ctrl+V uma vez cada (um `SendInput` por tecla, com pausas curtas) e devolve o clipboard anterior. Sem Enter, sem clique, sem repetição, sem timer.
- O texto é a busca da seção Vendor como o jogador a deixou (preset e termos desligados, em memória via `set_vendor_selection`) ou "Upgrades for my build" com todos os termos ligados; sem build ou sem termos, não envia nada e o overlay mostra um toast (`vendor-hotkey`).
- `crates/hotkey::press`: `chord` (eventos de tecla de um Ctrl+letra, usado também pelo Ctrl+C do price check), a ordem do aperto e as portas, contra um trait `Io`, testados sem o jogo.
- Regra inegociável do `CLAUDE.md` reescrita com essa única exceção; README, CONTRIBUTING, `docs/install.md`, `docs/architecture.md`, ADR 0010.

## Capabilities

### Modified Capabilities

- `vendor-helper`: "Cópia só no clique, nada digitado no jogo" ganha a exceção do atalho opcional (já na spec principal desde o arquivamento de `vendor-helper` em 2026-12-13, com os requisitos "Atalho opcional da busca no vendedor" e "Limites do atalho da busca no vendedor").
- `hotkeys`: o quarto atalho, opcional.
- `overlay-shell`: a configuração `vendor_hotkey` e o painel.

## Impact

- `crates/hotkey/src/lib.rs`, `crates/hotkey/src/press.rs`, `src-tauri/src/vendor_hotkey.rs`, `src-tauri/src/vendor.rs`, `src-tauri/src/capture.rs`, `src-tauri/src/settings.rs`, `src-tauri/src/lib.rs`, `src/lib/SettingsPanel.svelte`, `src/lib/VendorSearch.svelte`, `src/App.svelte`, `src/lib/types.ts`, `src/lib/i18n/` (7 idiomas); docs e `CLAUDE.md`.
- Política (inegociáveis): nova exceção, só esta: Ctrl+F, Ctrl+A e Ctrl+V uma vez por aperto manual do atalho opcional; o resto fica igual (um Ctrl+C por price check, nenhuma leitura de memória ou tela). O clipboard é lido uma vez por aperto, só para devolvê-lo.
- Sem dependência nova.
- A espera entre as teclas, se a caixa aceita o texto sem Enter e se vale para a busca do baú ficam para conferir no jogo (não afirmados na documentação até lá).
