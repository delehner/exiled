## 1. Janela do overlay

- [x] 1.1 480×720, redimensionável, mínimo 360×420 (`tauri.conf.json`); alça de canto (`startResizeDragging`, permissão `core:window:allow-start-resize-dragging`)
- [x] 1.2 `window` em `settings.json`, salvo 600 ms depois do último movimento ou redimensionamento, só com a janela visível; nunca sobrescrito por um salvamento do painel
- [x] 1.3 Restaurar ao iniciar quando o topo cabe num monitor; senão, lugar padrão ao lado do lançador, encolhido para caber
- [x] 1.4 `ui_scale_pct` (90..=150) como zoom do webview, no carregamento da página e ao salvar

## 2. Lançador

- [x] 2.1 Janela `launcher` 44×44 (`tauri.conf.json`), `src/Launcher.svelte` montado por rótulo em `src/main.ts`
- [x] 2.2 Clique chama `toggle_overlay`; arrastar move; pulso em `check` (exceto `parsed`); realce com o evento `overlay-visible`
- [x] 2.3 `launcher_enabled` e `launcher_position` em `settings.json`; caixa no painel

## 3. Cabeçalho e ícone

- [x] 3.1 Cabeçalho com ícone, nome, atalho de mostrar/esconder e separador
- [x] 3.2 Ícone Ember eye (escolha do Denilson) em `src-tauri/icons/*` e `src/assets/app-icon.svg` via `design/icon-concepts/use.sh ember-eye`

## 4. Verificação

- [x] 4.1 `cargo fmt`, `clippy -D warnings`, `cargo test`; clippy do `src-tauri` para `x86_64-pc-windows-msvc`; `npm run check && npm run build`
- [ ] 4.2 CI **App: Build** verde e teste manual no Windows (1080p e 4K)
