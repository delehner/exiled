## Why

Em 2026-12-20 o PC do Denilson travou por inteiro quatro vezes numa noite, com o exiled 1.0.2 (teste 38) rodando junto com o PoE 2. Nenhum evento de GPU, disco, hardware ou crash foi registrado, o log do exiled não mostra nada anormal e a causa continua desconhecida. A ordem dele ("ARRUMA!!!") cobre dar ao exiled um jeito de mostrar, na próxima vez, o que estava crescendo ou travado. Esta change não é a correção do travamento.

## What Changes

- **Linha de recursos no `exiled.log`** a cada 10 s com o jogo rodando (`diag: ...`): handles, threads, memória privada, objetos GDI e USER do processo, sockets TCP dele por estado, totais dos processos WebView2 filhos, commit livre do sistema, janelas visíveis do processo e o tempo de ida e volta até a thread principal.
- O amostrador tem thread própria e nunca espera a thread principal além de 3 s: thread principal parada aparece como `main=STUCK <s>s`.
- A linha é sincronizada em disco ao ser escrita (o PC pode ser desligado logo em seguida).
- A linha inicial do log passa a dizer o build (`run <n> <commit>` no CI, `git describe` local), já que todo build de teste tem a mesma versão.
- Só local: contagens e tamanhos, nenhum nome, caminho ou título; nada vai para a telemetria.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `logging`: linha inicial com o build; linha periódica de recursos.

## Impact

- `crates/sysmon` (novo, só `windows-sys` já usado, com mais features), `crates/file_log/src/lib.rs` (`DURABLE_TARGET`), `src-tauri/src/diagnostics.rs`, `src-tauri/src/logging.rs`, `src-tauri/build.rs`.
- Inegociáveis: nada novo é enviado, lido do jogo nem injetado; sem hook; consultas só de leitura ao próprio processo e ao sistema. Sem regra de negócio nova nem alterada.
- Sem dependência nova (features adicionais do `windows-sys`).
