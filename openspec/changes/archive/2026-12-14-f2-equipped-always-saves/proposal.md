## Why

No teste do pacote 1.0.2, o F2 sobre um item equipado não salvou nada no equipamento do personagem. No log, todo aperto foi lido no layout padrão (2560x1440, sem calibração), e o `profiles.json` ficou com o personagem ativo sem nenhum slot. A regra antiga (`gear-equipped-only`) só salvava com uma calibração daquele tamanho de janela, mesmo com os ícones do inventário já desenhados certinho sobre os slots pelo layout padrão. Ela também só salvava no personagem ATIVO, e com o log ligado por padrão no 1.0.2 cada login novo deixa o app sem personagem ativo até o log provar quem joga.

Pedido do Denilson (2026-12-13): "o f2 no item equipado tambem nao esta mais adicionando ele aos itens equipados!!!!". O F2 sobre um item equipado volta a entrar no equipamento. Ele pediu explicitamente; a change conta como aprovada (ADR 0008 do handbook).

## What Changes

- **Sem calibração também salva:** `press_place` usa a mesma geometria dos ícones, ou seja, a calibração do tamanho atual e, sem ela, o layout padrão. A calibração só refina onde ficam os slots. Lugar desconhecido passa a ser só o jogo fora de foco (ou sem cursor), e aí nada é salvo.
- **Personagem em dúvida também salva:** o item vai para o personagem ativo. Sem ativo, vai para o último ativo (`ProfileStore::last_active`, guardado em `profiles.json` e mantido quando a dúvida do log tira o ativo). Sem esse, vai para o único perfil da liga. Salvar não torna ninguém ativo: o estado neutro continua até a prova do log ou a escolha do jogador.
- **Só espera quando é ambíguo de verdade** (vários perfis e nenhum ativo antes): o item espera com o preço que chegar e é salvo assim que um perfil fica ativo (escolha na pergunta "Qual personagem?", no seletor ou no atalho, prova do log, fim de uma captura). Ele é descartado depois de 10 min ou se o slot for salvo de novo, então nunca cai num personagem horas depois. A view diz que espera o personagem.
- Durante a captura guiada, um aperto com o jogo fora de foco mostra o aviso de "jogo fora de foco" no lugar do aviso de calibrar.
- Nada muda nas regras do jogo: um Ctrl+C por aperto, cursor lido passivamente, nada lido da tela, nenhuma entrada simulada.

## Capabilities

### Modified Capabilities

- `gear-capture`: salvar sem calibração; personagem de destino do F2 sobre item equipado.
- `character-profiles`: o último personagem ativo, guardado durante o estado neutro, recebe o equipamento apertado.

## Impact

- `crates/domain/src/inventory.rs` (`press_place`, testes), `crates/domain/src/capture.rs` (`ProfileStore::last_active`, `save_target`, `save_pressed`, testes).
- `src-tauri/src/gear.rs` (`save_pressed` com espera, `pick` salva o que esperava, aviso da captura).
- `src-tauri/src/settings.rs` (teste: a migração do 1.0.2 mantém a calibração e todo campo do jogador), `src/lib/settingsMerge.test.mjs`.
- `CLAUDE.md`, `CHANGELOG.md`.
