## 1. Atalho e ordem do aperto

- [x] 1.1 `hotkey`: `Action::VendorSearch` (padrão F6), `Hotkeys::vendor_search`, `Hotkeys::registered`
- [x] 1.2 `hotkey::press`: `chord`, `run` (portas, salvar clipboard, escrever, Ctrl+F/A/V, restaurar), trait `Io`, testes
- [x] 1.3 `capture.rs`: o Ctrl+C do price check passa a usar `chord`; `game_is_foreground` e `send_chord` públicos

## 2. Shell e UI

- [x] 2.1 `settings.vendor_hotkey` (desligada), registro só com ela ligada, novo registro ao mudar
- [x] 2.2 `vendor_hotkey.rs` e `vendor::set_vendor_selection`/`hotkey_text`; toast `vendor-hotkey` no overlay
- [x] 2.3 Painel de configurações: caixa e campo da tecla; `VendorSearch.svelte` informa a seleção; 7 idiomas
- [x] 2.4 Docs: `CLAUDE.md`, `README.md`, `CONTRIBUTING.md`, `docs/install.md`, `docs/architecture.md`, ADR 0010

## 3. Verificação

- [x] 3.1 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build && npm test`, `openspec validate --all --strict`
- [ ] 3.2 Conferir no jogo: Ctrl+F abre a caixa do vendedor, Ctrl+A+Ctrl+V trocam o texto, destaca sem Enter, as pausas bastam, o clipboard volta; ver se a caixa do baú aceita o mesmo texto
