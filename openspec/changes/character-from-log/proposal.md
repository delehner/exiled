## Why

Denilson testou o test20 e não conseguiu salvar o personagem. Nas palavras dele:

> "ta uma bosta, nao consigo mais salvar o personagem... porque ele nao pega isso do log? nao tem como ver qual personagem logou no sistema? porra, soh quebra essa parada... arruma um harness pra ISSO NUNCA MAIS QUEBRAR!"

A tela dele (test20, `49.png`) mostrava "LEVEL ?" e "CHARACTER ?" com o aviso "Character changed · Open build". Causa raiz:

- Depois de um login, o log não nomeia o personagem até a próxima subida de nível (`CharacterSelect` apaga tudo), e nada no app tentava descobrir quem era.
- O único jeito de "salvar" na linha do overlay era o seletor de classe e nível (`set_log_character`), que não tem nome e marca o progresso como `manual`. Com `manual`, `gear::log_character` e `gear::on_log_progress` desistem, então a captura e o "usar como meu item atual" não achavam personagem (`unknown_character` / `NoCharacter`). O atalho dos personagens conhecidos (`pickKnown`) só copiava classe e nível: nunca escolhia o registro do personagem.
- A lista de personagens conhecidos só tinha quem já tinha gear capturado; sem captura, nada para escolher.
- Qualquer subida de nível virava "o personagem", inclusive a de um membro do grupo.
- Com o "esquecer personagem" pendente (undo, change `overlay-site-visual`), escolher de novo o mesmo personagem era apagado segundos depois, quando o undo expirava.

Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- **Personagem detectado pelo log** (`log_watcher::Identity`, novo): nome, classe e nível do personagem do jogador a partir das linhas do login atual. Regras:
  1. Subida de nível de um personagem já conhecido (registro salvo) com a mesma classe base (Monk → Invoker vale) é do jogador.
  2. Subida de nível de nome desconhecido nunca é aceita sem prova (um membro do grupo pode já estar na cidade no login, sem linha de entrada, ou subir de nível em outra área): o overlay pergunta uma vez "X (classe, nível N) é você?". Até a resposta o nome fica só em memória, nada é gravado e as subidas de nível do jogador não viram "de outro". O "não" vale até o próximo login.
  3. Quem aparece em `<nome> has joined the area.` / `has left the area.` é outro jogador e não é perguntado.
  4. Depois que o personagem foi provado (conhecido ou confirmado), outro nome no mesmo login é membro do grupo (não se troca de personagem sem novo login).
  5. Logo depois do login, a primeira zona (com sua linha `Generating level`) é comparada com a última zona de cada personagem conhecido: uma só coincidência é um palpite mostrado na hora (marcado com "?"), que a próxima subida de nível confirma ou troca.
  6. Linha de morte (`<nome> has been slain.`) de um personagem conhecido também o nomeia.
- **Registro criado ou atualizado sozinho**: o personagem detectado (conhecido, confirmado ou escolhido; nunca um nome não confirmado) ganha registro em `gear.json` (sem gear, se ainda não tem), com classe, nível e última zona, e vira o ativo. Um registro criado assim nunca tira lugar de um com gear capturado.
- **Salvar à mão sempre funciona**: o atalho dos conhecidos e o seletor (agora com nome opcional) chamam `pick_log_character`, que cria ou atualiza o registro e o ativa. O seletor só de classe e nível continua como último recurso. Depois da change `inputs-monkey-hideout`, o "esquecer" roda na hora após a confirmação no botão, então não há esquecer pendente para desfazer.
- **Subidas de nível de outros jogadores não chegam** à árvore passiva ao vivo, à telemetria nem ao guia ativo.
- **Privacidade**: só o nome do próprio personagem fica salvo (já era a chave do registro). Nomes de outros jogadores nunca são guardados: as linhas de entrada e saída da área viram uma marca de mão única (`player_tag`) em memória, e o nome da pergunta pendente fica só em memória até a resposta ou o próximo login. Nada disso vai para telemetria nem para o `exiled.log`. O `Client.txt` continua lido de forma incremental, nunca copiado.
- **Harness** para isso nunca mais quebrar em silêncio:
  - `crates/log_watcher/tests/identity.rs`: fixtures sintéticas e anonimizadas (`tests/fixtures/identity_*.txt`) de login, subida de nível, membro do grupo (inclusive já presente no login, `identity_party_present.txt`), troca de personagem, logout e relogin, pergunta e linhas em outro idioma; cada teste afirma o personagem detectado.
  - `crates/log_watcher/tests/character_flow.rs`: fluxo inteiro, linha no disco → evento → personagem detectado → registro salvo (`domain::capture::GearStore`) → payload da linha de status, comparado com `src/lib/fixtures/log-progress-detected.json`.
  - `src/lib/logCharacter.test.mjs` (`npm test`): renderiza esse mesmo payload (nome e nível, nunca "?") e salva o personagem depois de um esquecer confirmado e de um cancelado.
  - Os dois rodam no CI que já existe (`cargo test --workspace --exclude exiled` em **Rust: Libraries**, `npm test` em **App: Build**); o `rust.yml` também roda quando muda `src/lib/fixtures/`.

## Capabilities

### Modified Capabilities

- `game-log`: detecção do personagem do jogador, pergunta em caso de dúvida, escolha à mão com nome, registro salvo, filtro de outros jogadores, harness.

## Impact

- `crates/log_watcher` (`identity.rs` novo, `parse.rs` com `OtherPlayer`, `watch.rs` com `source` e `confirm` no `Progress`), `crates/domain/src/capture.rs` (`GearStore::remember`, `last_area`), `src-tauri/src/game_log.rs`, `gear.rs`, `lib.rs` (`pick_log_character`, `answer_log_character`), `permissions/overlay.toml`, `active_guide.rs`, `passives.rs`, `src/App.svelte`, `src/lib/logCharacter.ts`, `src/lib/types.ts`, 7 catálogos de i18n.
- Inegociáveis: só leitura do log, nada enviado ao jogo; nada do log sai da máquina; nomes de outros jogadores e chat nunca guardados. Sem dependência nova (o `domain` entra só como dev-dependency do teste do `log_watcher`).
