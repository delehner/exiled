## Why

Pedido do Denilson (pedido explícito, conta como aprovado pelo ADR 0008 do handbook): "toda vez que eu reinstalo, parece que o guia zera". Ele reinstala builds de teste com o jogo aberto.

O que os dados dele mostram: nada zera no disco. `guide-marks.json` (marcas por personagem), `profiles.json` (personagem ativo) e o `localStorage` da WebView sobrevivem ao instalador NSIS, que só apaga a pasta do app quando o jogador marca "apagar dados" ao desinstalar. O que some é a sessão:

- Depois de reiniciar o app, a janela do guia no jogo só volta numa zona nova ou com F7: o histórico lido no início nunca mostra nada. No `exiled.log` dele, cada reinício é seguido de F7 ou de "zone prompt brought back".
- Depois de um login (voltar à seleção, abrir o cliente), o app fica sem personagem confirmado até uma subida de nível ou a escolha no seletor (requisito "Estado neutro sem perfil confirmado" de `character-profiles`). Nesse intervalo a janela mostra os to-dos da zona sem marca e o clique não grava: parece que zerou. No reinício do 1.0.0 o log mostrou um login 34 s depois de o app abrir e a subida de nível que confirmou o personagem só veio 3,5 min depois.

## What Changes

- **A janela do guia volta onde estava depois de reiniciar o app:** se o jogo está aberto quando o histórico é lido e o histórico lido no início deixou o jogador num lugar, o guia desse lugar aparece uma vez sozinho, com as marcas do personagem confirmado, como apareceria ao entrar nele (categoria ligada, zona sem ✓; esconderijo nada). Sem personagem confirmado, espera um (o seletor também a traz). Uma entrada ao vivo noutro lugar ou um login acabam a espera.
- Nenhuma regra de marcação muda: o histórico continua sem marcar nada, e uma linha do log só conclui um to-do num lugar em que o jogador entrou ao vivo nesta sessão.
- Testes de regressão: reiniciar com o mesmo histórico mantém ato, zona atual, ✓ das zonas e to-dos marcados, e o arquivo `guide-marks.json` lido de novo traz as mesmas marcas.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `active-guide`: a janela do guia volta depois de reiniciar o app.

## Impact

- `crates/guide/src/active/mod.rs` (`ActiveGuide::resume`), `src-tauri/src/active_guide.rs` (`pump`, `on_events`, `exited`, `on_character_picked`); testes em `crates/guide/src/active/tests.rs` e `src-tauri/src/active_guide.rs`.
- Fora do escopo: confirmar sozinho o personagem depois de um login (mudaria `character-profiles`, que hoje exige subida de nível, morte ou escolha).
