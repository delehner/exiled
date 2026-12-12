## Why

O Denilson pediu (2026-12-01): "o overlay abre fora do PoE. Seria legal se ele iniciasse somente quando eu abrisse o PoE e sempre que eu abrisse o PoE". Hoje o app só roda quando o jogador o abre, e aí o lançador aparece e os atalhos (F2, F3, F4, F6) ficam registrados em qualquer lugar do Windows, com ou sem o jogo. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- **Iniciar com o Windows:** o app passa a iniciar com o Windows, em segundo plano (só o tray, nenhuma janela), por uma entrada `exiled` na chave `Run` do usuário (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`) com o argumento `--background`. Configuração nova `start_with_windows` (padrão ligada, também para arquivos antigos; desligada pelo jogador, fica desligada), com a caixa **Iniciar com o Windows** no painel, nos 7 idiomas. Só builds de release no Windows escrevem a entrada; desligar a remove. Desativar o exiled no Gerenciador de Tarefas continua valendo (o Windows guarda isso em outro lugar, que o app não toca).
- **O overlay segue o jogo:** uma thread procura a janela do Path of Exile 2 a cada 2,5 s (o mesmo teste da janela do jogo do price check: título exato e classe ou executável do jogo; poucas chamadas de janela, sem input, sem leitura de memória). Quando o jogo aparece, o lançador aparece (se ligado) e os atalhos são registrados, sem tirar o foco do jogo. Quando o jogo some por duas olhadas seguidas, os atalhos são desregistrados e o overlay e o lançador se escondem; o app fica no tray. Cada mudança vai para o log.
- **Esperando o jogo:** sem o jogo, nenhum atalho fica registrado e nenhuma janela aparece; o tray mostra a linha desativada **Esperando o Path of Exile 2** e o mesmo no tooltip, e continua com Mostrar overlay, Configurações, Procurar atualizações, Abrir pasta de logs e Sair. Abrir o app pelo menu Iniciar sem o jogo dá o mesmo estado (só o tray).
- **Uma instância por sessão:** um segundo início (menu Iniciar com o app já rodando desde o Windows) sai na hora; depois de uma atualização, o novo espera até 3 s o antigo fechar. Builds de desenvolvimento usam outro nome e rodam ao lado do app instalado.
- O atualizador segue verificando ao iniciar, também em segundo plano.
- Sem crate novo: a chave `Run` pelo `windows-registry`, que já está na árvore (via `hyper-util` do `reqwest`); a janela do jogo e a instância única pelo `windows-sys` já usado.

Inegociáveis da GGG e telemetria: nada é enviado ao jogo; procurar a janela do jogo só lê título, classe e nome do executável das janelas de topo (o mesmo que o price check já faz), nunca memória ou tela. Nenhuma requisição de rede nova, nenhuma telemetria nova (a configuração nova não entra no `setting_changed`).

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `overlay-shell`: o overlay segue o jogo, iniciar com o Windows, instância única e a linha de espera no tray.
- `hotkeys`: os atalhos só ficam registrados enquanto o jogo roda.

## Impact

- Sem issue; branch `agent/poe-lifecycle`, a partir de `agent/1.0-integration`.
- `crates/domain/src/lifecycle.rs` (novo: máquina de estados, argumento `--background`, plano da entrada de autostart, testados no CI), `src-tauri/src/lifecycle.rs` (novo), `src-tauri/src/lib.rs`, `src-tauri/src/hotkeys.rs`, `src-tauri/src/capture.rs` (visibilidade), `src-tauri/src/settings.rs`, `src-tauri/Cargo.toml` (`windows-registry`), `src/App.svelte`, `src/lib/SettingsPanel.svelte`, `src/lib/types.ts`, `src/lib/i18n/locales/*.ts`, `docs/dependencies.md`, `CLAUDE.md`, `README.md`.
- Risco: a janela do jogo é reconhecida pelo título `Path of Exile 2`; se o cliente da 1.0 mudar o título, o overlay não aparece (o mesmo vale hoje para o Ctrl+C do price check).
