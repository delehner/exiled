## 1. Regras puras (`domain::lifecycle`)

- [x] 1.1 `GameWatch`: começa esperando; a primeira olhada com o jogo dá `Started`; duas olhadas seguidas sem ele dão `Exited`
- [x] 1.2 `launched_in_background` (`--background`), `autostart_command` e `autostart_plan` (manter, escrever, remover)
- [x] 1.3 Testes de unidade (`cargo test -p domain`)

## 2. Casca (`src-tauri`)

- [x] 2.1 `lifecycle.rs`: thread `game-watch` a cada 2,5 s, janela do jogo por `FindWindowExW` + `capture::is_game_window`
- [x] 2.2 Jogo abriu: arma os atalhos (`Registry::set_armed`) e mostra o lançador; jogo fechou: desarma, esconde overlay e lançador; logs de cada mudança
- [x] 2.3 Instância única por sessão (mutex `Local\exiled-overlay`, espera de 3 s para a troca depois de uma atualização)
- [x] 2.4 Entrada `exiled` na chave `Run` com `--background`, só em release no Windows, ao iniciar e ao mudar a configuração
- [x] 2.5 Tray: linha desativada e tooltip "Esperando o Path of Exile 2" sem o jogo
- [x] 2.6 O lançador só aparece pela configuração enquanto o jogo roda

## 3. Configuração e UI

- [x] 3.1 `start_with_windows` (padrão true) em `settings.json` e em `types.ts`
- [x] 3.2 Caixa **Iniciar com o Windows** no painel; textos `settings.startWithWindows`, `settings.startWithWindows.note` e `tray.waiting` nos 7 idiomas

## 4. Verificação

- [x] 4.1 `cargo fmt`, clippy do workspace e do `exiled` para Windows, `cargo test --workspace --exclude exiled`, `npm run check`, `npm run build`, `npm test`, `openspec validate --all --strict`
- [ ] 4.2 No Windows real: iniciar com o Windows (só tray), abrir e fechar o jogo, abrir pelo menu Iniciar com o app rodando, desligar a configuração e conferir a chave `Run`, desinstalar e conferir que a entrada some
