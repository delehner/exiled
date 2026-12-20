## 1. Linha de recursos

- [x] 1.1 `crates/sysmon`: `Sample`, `line`, `Ping`, `main_label` com testes; coleta do Windows (`win.rs`)
- [x] 1.2 `file_log`: `DURABLE_TARGET` (sync em disco só desses registros)
- [x] 1.3 `src-tauri/src/diagnostics.rs`: thread própria, ping à thread principal sem esperar além de 3 s, linha a cada 10 s com o jogo rodando
- [x] 1.4 Linha inicial do log com o build (`build.rs`, `EXILED_BUILD`)
