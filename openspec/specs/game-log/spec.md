# game-log Specification

## Purpose

Leitura do log do jogo (`Client.txt`) para mostrar nível, classe, zona e nível de área no overlay, sempre só leitura, ligada por padrão desde o 1.0.2 (ADR 0016) e desligável em Ajustes, sem nunca agir no jogo nem enviar dados para fora da máquina.

## Requirements

### Requirement: Ligado por padrão e com texto do que é lido

A leitura do `Client.txt` SHALL acontecer só com a configuração **Read game log (Client.txt)** ligada (`log_enabled`). O padrão é verdadeiro desde o 1.0.2 (ADR 0016). A configuração MUST dizer o que é lido e que vem ligada. O arquivo MUST NOT ser copiado, e chat e nomes de outros jogadores MUST NOT ser registrados nem guardados.

Código: `src-tauri/src/settings.rs` (`log_enabled`, `migrate_defaults`), `src-tauri/src/game_log.rs` (`GameLog::apply`), `src/lib/settings/`

#### Scenario: Instalação nova

- **WHEN** o app inicia sem `settings.json` com o jogo aberto
- **THEN** o leitor do log começa, procurando o `Client.txt` nos locais padrão

#### Scenario: Texto da configuração

- **WHEN** o jogador abre Ajustes
- **THEN** a opção diz que vem ligada e desliga ali, e que lê o arquivo uma vez por segundo, só leitura, só as linhas de nível, zona e passivas, sem enviar nada

#### Scenario: Só o próprio personagem

- **WHEN** o log traz chat e o nível de um membro do grupo
- **THEN** só o nome do personagem do próprio jogador fica na máquina, e nada do chat nem o nome do outro jogador é guardado

#### Scenario: Desligar

- **WHEN** o jogador desliga a configuração
- **THEN** o leitor é parado e o status emitido é `off`

### Requirement: Abertura só leitura e compartilhada

O arquivo MUST ser aberto só para leitura com compartilhamento total (leitura, escrita e exclusão no Windows), reaberto a cada leitura sem manter handle entre leituras, e MUST NOT ser travado, escrito ou truncado. Ler o log MUST NOT disparar nenhuma ação no jogo.

Código: `crates/log_watcher/src/tail.rs` (`open_shared`, `Tailer::poll`), `crates/log_watcher/src/lib.rs`

#### Scenario: Jogo escrevendo no arquivo

- **WHEN** o jogo está aberto escrevendo no `Client.txt` e o leitor está ligado
- **THEN** o jogo continua escrevendo normalmente e o arquivo nunca é alterado pelo exiled

### Requirement: Leitura pelo fim com backfill limitado

Na primeira leitura, o leitor SHALL começar nos últimos 512 KiB do arquivo (descartando a linha parcial) para recuperar o estado atual, MUST NOT ler o histórico inteiro, e depois SHALL ler só o que foi acrescentado, com no máximo 4 MiB por leitura e linhas de até 64 KiB.

Código: `crates/log_watcher/src/tail.rs` (`TailOptions::default`, `MAX_LINE`)

#### Scenario: Log grande

- **WHEN** o `Client.txt` tem 200 MiB
- **THEN** a primeira leitura lê só os últimos 512 KiB

### Requirement: Truncamento, troca e arquivo ausente

O leitor SHALL voltar ao início quando o arquivo encolhe ou é substituído (data de criação diferente), SHALL tratar arquivo ausente como estado `file_missing` sem erro, e SHALL reportar erro de leitura com a mensagem do sistema.

Código: `crates/log_watcher/src/tail.rs` (`Tailer::poll`), `crates/log_watcher/src/watch.rs` (`WatchStatus`), `crates/log_watcher/tests/watcher.rs`

#### Scenario: Arquivo truncado

- **WHEN** o arquivo fica menor que a posição já lida
- **THEN** a próxima leitura recomeça do início do arquivo

#### Scenario: Jogo ainda não iniciado

- **WHEN** o caminho não existe
- **THEN** o overlay mostra "Waiting for the game log (Client.txt)…"

### Requirement: Eventos reconhecidos

Cada linha SHALL virar no máximo um evento: subida de nível (nível 1–100), zona, área gerada, seleção de personagem e passiva alocada ou devolvida (`Successfully allocated|unallocated passive skill id: <id>, name: <nome>`). Só o cliente em inglês SHALL ser reconhecido; chat MUST NOT gerar eventos.

Código: `crates/log_watcher/src/parse.rs` (`parse_line`, `Event`), `crates/log_watcher/src/watch.rs` (`Progress::apply`)

#### Scenario: Chat imitando subida de nível

- **WHEN** um jogador digita no chat "X (Monk) is now level 99"
- **THEN** a linha não gera evento e o nível mostrado não muda

#### Scenario: Subida de nível do sistema

- **WHEN** chega a linha `[INFO Client 123] : Name (Blood Mage) is now level 12`
- **THEN** o progresso fica com classe `Blood Mage` e nível 12

#### Scenario: Passiva alocada

- **WHEN** chega a linha `[INFO Client 123] Successfully allocated passive skill id: ranged31, name: Careful Aim`
- **THEN** sai um `PassiveAllocated` com esse id e esse nome, e o progresso (nível, zona) não muda

### Requirement: Localização automática

Com o caminho em branco, o app SHALL procurar o `Client.txt` no Steam (pasta principal em `Program Files (x86)` e bibliotecas de `libraryfolders.vdf`) e na instalação standalone (`Grinding Gear Games\Path of Exile 2` em `Program Files (x86)` e `Program Files`), usando o primeiro que existe. Sem nenhum, o status SHALL ser `not_found`.

Código: `crates/log_watcher/src/discover.rs` (`discover`, `candidates`, `steam_library_paths`), `src-tauri/src/game_log.rs`

#### Scenario: Nada encontrado

- **WHEN** o log está ligado, o caminho em branco e nenhum local padrão tem o arquivo
- **THEN** o overlay mostra "Game log not found. Set the path to Client.txt in the settings."

### Requirement: Status no overlay

O app SHALL enviar o evento `log-status` (`off`, `not_found` ou `watching` com caminho, estado e progresso) a cada início, parada e mudança, e responder `get_log_status`. O overlay SHALL mostrar nível, classe, zona e nível de área; relatórios de um leitor já parado MUST ser ignorados.

Código: `src-tauri/src/game_log.rs` (`LogStatus`, `report`, `generation`), `src-tauri/src/lib.rs` (`get_log_status`), `src/App.svelte`

#### Scenario: Linha do overlay

- **WHEN** o log informou nível 12 Monk e a área "Clearfell" de nível 3
- **THEN** o overlay mostra "Level 12 Monk · Clearfell (area level 3)"

### Requirement: Nada sai da máquina

Os dados do log MUST ficar na máquina. As únicas exceções são duas configurações separadas (desligadas por padrão, com o texto dizendo o que vai ao provedor de IA): nível, classe, zona e nível da área (`ProgressPermit`), e os nomes das últimas passivas alocadas ou devolvidas (`PassivePermit`), nunca com o nome do personagem.

Código: `src-tauri/src/game_log.rs`, `crates/domain/src/tools.rs` (`ProgressPermit`, `with_progress_sharing`), `src-tauri/src/settings.rs`

#### Scenario: Log ligado na main atual

- **WHEN** o log está ligado e o jogador usa o app
- **THEN** nenhum dado do `Client.txt` é enviado pela rede

### Requirement: Troca de personagem esquece o anterior

A linha `Async connecting to <host>.login.pathofexile2.com:<porta>` (login ou volta à seleção de personagem) SHALL gerar o evento `CharacterSelect`, que MUST apagar personagem, classe, nível e zona do progresso e somar 1 a `switches`. Só uma subida de nível posterior SHALL voltar a informar o personagem. Chat MUST NOT gerar o evento.

Código: `crates/log_watcher/src/parse.rs` (`login_server`, `Event::CharacterSelect`), `crates/log_watcher/src/watch.rs` (`Progress::apply`, `switches`)

#### Scenario: Volta à seleção de personagem

- **WHEN** o log mostra `: Old (Mercenary) is now level 11` e depois a conexão ao servidor de login
- **THEN** o progresso fica sem personagem, classe e nível, e `switches` aumenta em 1

#### Scenario: Troca de zona

- **WHEN** o jogador só muda de zona (conexão ao servidor de instância)
- **THEN** o progresso não é apagado

#### Scenario: Novo personagem sobe de nível

- **WHEN** depois da seleção chega `: New (Witch Hunter) is now level 97`
- **THEN** o progresso fica com essa classe e esse nível

### Requirement: Escolha com um clique do personagem conhecido

Enquanto o log não nomear o personagem, o overlay SHALL oferecer, ao lado do link de classe e nível, um botão por personagem com equipamento salvo (classe e nível) que define classe e nível como a escolha manual, sem digitar; a escolha manual MUST continuar sendo substituída assim que o log nomear o personagem.

Código: `src/App.svelte`, `src/lib/gear.svelte.ts`

#### Scenario: Personagem conhecido

- **WHEN** o log não nomeia o personagem e há um personagem salvo Deadeye nível 87
- **THEN** o overlay mostra o botão "Deadeye · Level 87" e, ao clicar, a linha mostra nível 87 e Deadeye

### Requirement: Personagem do jogador pela subida de nível

A linha do overlay SHALL mostrar nome e nível do personagem do jogador, não "?". Uma subida de nível do login atual SHALL ser do jogador só com prova: o nome é de um personagem conhecido de mesma classe base, ou o jogador confirmou. Nome desconhecido MUST NOT ser aceito sem confirmação, mesmo sem outro jogador visto. Chat e outro idioma MUST NOT nomear personagem.

Código: `crates/log_watcher/src/identity.rs` (`Identity`)

#### Scenario: Login e subida de nível jogando sozinho

- **WHEN** o log mostra um login e depois `: Solo_Monk (Monk) is now level 16`, Solo_Monk sem registro
- **THEN** o overlay pergunta se Solo_Monk é o jogador, e depois do "sim" mostra "Level 16", "Monk" e "Solo_Monk"

#### Scenario: Membro do grupo já na cidade sobe de nível primeiro

- **WHEN** sem linha de entrada na área, chega `: Party_Pal (Titan) is now level 29` antes de qualquer subida de nível do jogador
- **THEN** o overlay só pergunta, nada é gravado em `profiles.json`, e as subidas de nível seguintes do jogador continuam valendo

#### Scenario: Linha em outro idioma

- **WHEN** chega `: Nome (Monge) agora está no nível 16`
- **THEN** nenhum personagem é detectado

### Requirement: Membros do grupo não são o jogador

As linhas `<nome> has joined the area.` e `<nome> has left the area.` SHALL marcar outro jogador no login. Provado o personagem do jogador, a subida de nível de outro nome desconhecido no mesmo login MUST ser de outro jogador (nome conhecido troca, `character-profiles`) e MUST NOT chegar à árvore ao vivo, à telemetria nem ao guia ativo.

Código: `crates/log_watcher/src/parse.rs` (`Event::OtherPlayer`), `src-tauri/src/game_log.rs` (`own_events`)

#### Scenario: Membro do grupo sobe de nível

- **WHEN** o personagem do jogador já subiu de nível neste login e chega a subida de nível de outro nome
- **THEN** a linha continua com o personagem do jogador

### Requirement: Pergunta única quando há dúvida

Quando chega a subida de nível de um nome desconhecido, o overlay SHALL perguntar uma vez "X (classe, nível N) é você?" (`answer_log_character`). "Sim" SHALL tornar o personagem o do jogador; "não" SHALL valer até o próximo login. O nome em dúvida MUST ficar só em memória, MUST NOT ser gravado antes da resposta e MUST NOT fazer as subidas de nível do jogador contarem como de outro.

Código: `crates/log_watcher/src/identity.rs` (`Identity::answer`), `src-tauri/src/lib.rs` (`answer_log_character`)

#### Scenario: Outro jogador na área antes de qualquer subida de nível

- **WHEN** `Party_Pal has joined the area.` e depois `: Fresh_Druid (Druid) is now level 2`
- **THEN** o overlay pergunta se Fresh_Druid é o jogador, e a subida de nível de Party_Pal é ignorada

### Requirement: Registro do personagem detectado

O personagem detectado (conhecido, confirmado ou escolhido) SHALL ganhar registro local em `profiles.json`, mesmo sem gear, com classe, nível e última zona, e virar o ativo. Um registro criado assim MUST NOT tirar lugar de um registro com gear capturado.

Código: `crates/domain/src/capture.rs` (`ProfileStore::remember`), `src-tauri/src/gear.rs` (`follow_log`)

#### Scenario: Primeira subida de nível de um personagem novo

- **WHEN** o jogador confirma Solo_Monk, que não tem registro
- **THEN** `profiles.json` ganha Solo_Monk (Monk, nível 16, última zona) e ele fica ativo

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
- **THEN** `profiles.json` só tem o personagem do jogador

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
