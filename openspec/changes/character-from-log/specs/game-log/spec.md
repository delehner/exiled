## ADDED Requirements

### Requirement: Personagem do jogador pela subida de nível

A linha do overlay SHALL mostrar nome e nível do personagem do jogador, não "?". Uma subida de nível do login atual SHALL ser do jogador só com prova: o nome é de um personagem conhecido de mesma classe base, ou o jogador confirmou. Nome desconhecido MUST NOT ser aceito sem confirmação, mesmo sem outro jogador visto. Chat e outro idioma MUST NOT nomear personagem.

Código: `crates/log_watcher/src/identity.rs` (`Identity`)

#### Scenario: Login e subida de nível jogando sozinho

- **WHEN** o log mostra um login e depois `: Solo_Monk (Monk) is now level 16`, Solo_Monk sem registro
- **THEN** o overlay pergunta se Solo_Monk é o jogador, e depois do "sim" mostra "Level 16", "Monk" e "Solo_Monk"

#### Scenario: Membro do grupo já na cidade sobe de nível primeiro

- **WHEN** sem linha de entrada na área, chega `: Party_Pal (Titan) is now level 29` antes de qualquer subida de nível do jogador
- **THEN** o overlay só pergunta, nada é gravado em `gear.json`, e as subidas de nível seguintes do jogador continuam valendo

#### Scenario: Linha em outro idioma

- **WHEN** chega `: Nome (Monge) agora está no nível 16`
- **THEN** nenhum personagem é detectado

### Requirement: Membros do grupo não são o jogador

As linhas `<nome> has joined the area.` e `<nome> has left the area.` SHALL marcar que há outro jogador no login. Depois que uma subida de nível nomeou o personagem do jogador, a de outro nome no mesmo login MUST ser tratada como de outro jogador, e MUST NOT chegar à árvore passiva ao vivo, à telemetria nem ao guia ativo.

Código: `crates/log_watcher/src/parse.rs` (`Event::OtherPlayer`), `src-tauri/src/game_log.rs` (`own_events`)

#### Scenario: Membro do grupo sobe de nível

- **WHEN** o personagem do jogador já subiu de nível neste login e chega a subida de nível de outro nome
- **THEN** a linha continua com o personagem do jogador

### Requirement: Relogin reconhecido pela última zona

Logo depois de um login, a primeira zona com linha `Generating level` SHALL ser comparada com a última zona de cada personagem conhecido. Uma só coincidência SHALL ser mostrada na hora como palpite marcado ("?"), com o nível salvo; a próxima subida de nível SHALL confirmá-lo ou substituí-lo. Duas ou mais coincidências MUST NOT gerar palpite. A linha de morte de um personagem conhecido SHALL nomeá-lo.

Código: `crates/log_watcher/src/identity.rs` (`guess_from_zone`, `death`)

#### Scenario: Relogin sem subida de nível

- **WHEN** o jogador volta à seleção e entra de novo na zona em que só um personagem conhecido estava por último
- **THEN** a linha mostra esse personagem com o nível salvo, marcado como palpite

### Requirement: Pergunta única quando há dúvida

Quando chega a subida de nível de um nome desconhecido, o overlay SHALL perguntar uma vez "X (classe, nível N) é você?" (`answer_log_character`). "Sim" SHALL tornar o personagem o do jogador; "não" SHALL valer até o próximo login. O nome em dúvida MUST ficar só em memória, MUST NOT ser gravado antes da resposta e MUST NOT fazer as subidas de nível do jogador contarem como de outro.

Código: `crates/log_watcher/src/identity.rs` (`Identity::answer`), `src-tauri/src/lib.rs` (`answer_log_character`)

#### Scenario: Outro jogador na área antes de qualquer subida de nível

- **WHEN** `Party_Pal has joined the area.` e depois `: Fresh_Druid (Druid) is now level 2`
- **THEN** o overlay pergunta se Fresh_Druid é o jogador, e a subida de nível de Party_Pal é ignorada

### Requirement: Registro do personagem detectado

O personagem detectado (conhecido, confirmado ou escolhido) SHALL ganhar registro local em `gear.json`, mesmo sem gear, com classe, nível e última zona, e virar o ativo. Um registro criado assim MUST NOT tirar lugar de um registro com gear capturado.

Código: `crates/domain/src/capture.rs` (`GearStore::remember`), `src-tauri/src/gear.rs` (`follow_log`)

#### Scenario: Primeira subida de nível de um personagem novo

- **WHEN** o jogador confirma Solo_Monk, que não tem registro
- **THEN** `gear.json` ganha Solo_Monk (Monk, nível 16, última zona) e ele fica ativo

### Requirement: Salvar o personagem à mão sempre funciona

Escolher um personagem conhecido, ou digitar nome, classe e nível, SHALL salvar o registro e torná-lo o personagem do log até o próximo login (`pick_log_character`). A classe MUST ter a mesma classe base do registro salvo. O "esquecer" roda na hora depois da confirmação no botão (change `inputs-monkey-hideout`): a escolha SHALL funcionar depois de um esquecer confirmado ou cancelado.

Código: `src/lib/logCharacter.ts` (`pickCharacter`), `src-tauri/src/lib.rs`

#### Scenario: Escolha depois de esquecer

- **WHEN** o jogador confirma "esquecer" Solo_Monk (ou cancela) e depois escolhe Solo_Monk
- **THEN** o registro de Solo_Monk é salvo e fica ativo

#### Scenario: Nome digitado

- **WHEN** o log não conhece o personagem e o jogador digita "Typed_Name", "Witch" e 12
- **THEN** o registro é salvo e a linha mostra "Typed_Name" e "Level 12"

### Requirement: Só o próprio nome fica salvo

Só o nome do personagem do jogador MAY ser guardado (é a chave do registro local). Nomes de outros jogadores MUST NOT ser guardados, nem em memória além de uma marca de mão única (`player_tag`). Nenhum nome MUST ir para a telemetria ou para o `exiled.log`, chat MUST NOT ser guardado, e o `Client.txt` MUST continuar lido de forma incremental, nunca copiado.

Código: `crates/log_watcher/src/identity.rs` (`player_tag`)

#### Scenario: Membro do grupo no arquivo de registros

- **WHEN** o log tem subidas de nível do jogador e de um membro do grupo
- **THEN** `gear.json` só tem o personagem do jogador

### Requirement: Harness da detecção

A detecção SHALL ter testes no CI: fixtures anonimizadas de login, subida de nível, grupo, troca, relogin e outro idioma; o fluxo da linha ao registro salvo e ao payload da linha de status; e o front-end renderizando esse payload e salvando depois de um esquecer confirmado e de um cancelado. O payload MUST ser o mesmo arquivo nos dois lados.

Código: `crates/log_watcher/tests/`, `src/lib/logCharacter.test.mjs`

#### Scenario: Alguém quebra a detecção

- **WHEN** uma mudança faz a linha de status voltar a "?" depois de uma subida de nível, ou guarda o nome de um membro do grupo
- **THEN** `cargo test --workspace --exclude exiled` ou `npm test` falha no CI

### Requirement: Subidas de nível retidas durante a pergunta

Enquanto "X é você?" espera, as subidas de nível de X SHALL ficar em memória só como classe e nível, no máximo 16. Com "sim", SHALL ser repassadas em ordem à árvore passiva ao vivo, à telemetria e ao guia ativo como do jogador; com "não", outro candidato ou novo login, MUST ser descartadas.

Código: `crates/log_watcher/src/identity.rs` (`held`, `Identity::answer`), `src-tauri/src/game_log.rs` (`pass_on`)

#### Scenario: Sim depois de duas subidas de nível

- **WHEN** New_One sobe para 2 e 3 antes da resposta e o jogador diz "sim"
- **THEN** as duas subidas de nível chegam à árvore passiva, à telemetria e ao guia, na ordem
