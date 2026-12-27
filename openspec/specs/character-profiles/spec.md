# character-profiles Specification

## Purpose

Perfis de personagem como fonte única do personagem ativo: cada perfil pertence a uma liga e guarda a build, o equipamento e a árvore dele; o log do jogo (`Client.txt`) detecta o personagem só por sinais passivos, um nome desconhecido só vale com a confirmação do jogador, a troca de personagem é sempre possível à mão e a aba Personagem é o centro do personagem. Sem personagem confirmado, o app fica num estado neutro e as abas que precisam dele avisam.

## Requirements

### Requirement: Perfil de personagem como fonte única

O app SHALL guardar cada personagem do jogador como um perfil em `profiles.json`, com chave (nome, liga), dono da sua build, do seu equipamento capturado, classe, nível e última zona. MUST NOT existir build ou equipamento global fora de um perfil. O arquivo SHALL ser escrito de forma atômica e MUST NOT sair da máquina.

Código: `crates/domain/src/capture.rs` (`Profile`, `ProfileStore`, `ProfileKey`), `src-tauri/src/gear.rs`, `src-tauri/src/builds.rs`

#### Scenario: Dois personagens, duas builds

- **WHEN** o jogador importa uma build com o perfil "A" ativo e depois ativa o perfil "B"
- **THEN** a aba Build de "B" não mostra a build de "A", e voltar para "A" traz a build dele

### Requirement: Estado neutro sem perfil confirmado

Sem perfil ativo, o app SHALL mostrar um estado neutro e vazio ("Qual personagem?") com o seletor, e MUST NOT mostrar build, equipamento ou árvore de outro perfil. Login, volta à seleção ou abertura do cliente vistos no log SHALL tirar o perfil ativo. A interface SHALL conferir o dono (`owner`) da build antes de mostrá-la.

Código: `src-tauri/src/gear.rs` (`follow_log`, `push_to_builds`), `src-tauri/src/builds.rs` (`get_build`), `src/lib/buildLink.ts` (`buildForActive`)

#### Scenario: Login com outro personagem

- **WHEN** o log mostra um login depois de o perfil "A" estar ativo e nenhuma subida de nível veio ainda
- **THEN** o overlay fica em "Qual personagem?", sem a build nem o equipamento de "A"

### Requirement: Personagem novo começa vazio

Um perfil novo (criado pelo seletor, pela resposta "sim" ou pela subida de nível de um nome adotado) SHALL começar sem build e sem equipamento, com só a caixa de importação. A build de outro perfil SHALL ser alcançável só pela ação explícita "Copiar build de outro personagem", que lista dono (ou "arquivada"), liga e data; MUST NOT haver oferta automática de builds salvas.

Código: `src-tauri/src/builds.rs` (`list_builds`, `choose_build`), `src/lib/BuildPanel.svelte`

#### Scenario: Criar personagem

- **WHEN** o jogador escolhe "Novo personagem" no seletor
- **THEN** a aba Build mostra só a importação e o botão "Copiar build de outro personagem"

### Requirement: Migração única para perfis

Na primeira partida sem `profiles.json`, o app SHALL converter `gear.json`, `builds.json` e `build.json`: registro de personagem vira perfil sem liga, com a build vinculada a ele; a build sem dono SHALL ir para o arquivo morto, nunca mostrado sozinho. Os arquivos antigos SHALL ficar renomeados para `*.migrated` depois de `profiles.json` escrito.

Código: `crates/domain/src/capture.rs` (`ProfileStore::migrate`), `src-tauri/src/gear.rs` (`load`)

#### Scenario: Build antiga sem dono

- **WHEN** o `builds.json` tem uma build "sem personagem" e o app migra
- **THEN** nenhum perfil a mostra, e ela aparece só em "Copiar build de outro personagem" como arquivada

### Requirement: Perfil pertence a uma liga

Cada perfil SHALL pertencer à liga do app em que foi visto; seletor e detecção SHALL considerar só os da liga atual, e mudar para uma liga sem o perfil ativo SHALL levar ao neutro. Um perfil sem liga (migrado) SHALL ser adotado só por escolha ou subida de nível com o nome dele; um perfil de liga conhecida MUST NOT ser adotado por outra.

Código: `crates/domain/src/capture.rs` (`ProfileStore::set_league`, `roster`), `src-tauri/src/gear.rs`

#### Scenario: Early Access e 1.0

- **WHEN** existe o perfil "Ea_Char" da liga do Early Access e o jogador cria um personagem na liga do 1.0
- **THEN** o perfil novo é vazio e "Ea_Char" não aparece no seletor do 1.0

### Requirement: Detecção pelo log só por sinais passivos

A detecção SHALL usar só linhas de sistema do `Client.txt`; chat e nomes de outros jogadores MUST NOT ser usados nem guardados. A abertura do cliente e o login SHALL pôr o app no estado neutro. A subida de nível de um nome conhecido da liga (mesma classe base) SHALL confirmar e trocar na hora, mesmo depois de outro confirmado no mesmo login; a morte de um nome conhecido também confirma.

Código: `crates/log_watcher/src/parse.rs`, `crates/log_watcher/src/identity.rs`

#### Scenario: Troca sem subir de nível

- **WHEN** o jogador volta à seleção e entra com outro personagem que não sobe de nível
- **THEN** o overlay fica em "Qual personagem?" e não mostra o perfil anterior

#### Scenario: Subida de nível de outro conhecido

- **WHEN** um perfil está confirmado e o log mostra a subida de nível de outro personagem conhecido da liga
- **THEN** o perfil ativo passa a ser esse, sem perguntar

### Requirement: Nome desconhecido, dicas e sugestões

Um nome desconhecido numa subida de nível SHALL ser perguntado ("É você?") como opção do seletor e MUST NOT ser guardado antes do "sim". A primeira área do login com nível de área 1 SHALL virar a dica "personagem novo?". A última zona de um personagem conhecido SHALL ser só uma sugestão no topo do seletor e MUST NOT ativar perfil.

Código: `crates/log_watcher/src/identity.rs` (`Identity::level_up`, `suggestion`, `Hint`)

#### Scenario: Personagem recém-criado

- **WHEN** depois de um login a primeira área tem nível 1 e uma subida de nível nomeia um personagem desconhecido
- **THEN** o seletor mostra a dica de personagem novo e a opção de um clique com esse nome, e nada é guardado antes da escolha

### Requirement: Leitura rápida do log

O watcher SHALL reagir a uma linha nova em menos de um segundo: espera por evento de mudança na pasta do log no Windows, com sondagem de reserva de no máximo 250 ms, sempre lendo a partir do último offset.

Código: `crates/log_watcher/src/watch.rs` (`Waiter`), `src-tauri/src/log_wake.rs`

#### Scenario: Linha nova

- **WHEN** uma subida de nível é escrita no fim do `Client.txt`
- **THEN** o evento chega ao app em menos de um segundo

### Requirement: Troca de personagem sempre à mão

O overlay SHALL mostrar sempre a pílula "Trocar personagem", com ou sem log, que abre o seletor de um clique (perfis da liga, a pergunta pendente, perfis sem liga e "Novo personagem"). A hotkey `pick_character` (padrão Shift+F3, reconfigurável) SHALL mostrar o overlay com o seletor aberto. A escolha do jogador SHALL ser o perfil ativo até o próximo login visto no log ou a próxima escolha.

Código: `src/App.svelte`, `crates/hotkey/src/lib.rs`, `src-tauri/src/lib.rs` (`pick_log_character`)

#### Scenario: Hotkey

- **WHEN** o jogador aperta Shift+F3
- **THEN** o overlay aparece com o seletor de personagem aberto

### Requirement: Pronto para a API de personagens da GGG

O modelo SHALL aceitar uma fonte de personagens (`CharacterSource`: lista com nome, classe, nível e liga; equipamento por personagem) que cria ou atualiza perfis sem apagar build nem equipamento capturado. Nenhuma implementação OAuth faz parte desta change.

Código: `crates/domain/src/capture.rs` (`CharacterSource`, `ProfileStore::sync_from_source`)

#### Scenario: Lista da API

- **WHEN** uma fonte devolve um personagem que já tem perfil com build
- **THEN** o perfil tem classe e nível atualizados e mantém a build

### Requirement: Aba Personagem como centro do personagem

A aba Build SHALL se chamar "Personagem" (Character nos outros idiomas) e mostrar, nesta ordem: o cartão do personagem ativo (nome, classe, nível, liga e a origem: confirmado pelo log ou escolhido à mão), a build dele (importar, copiar código PoB, exportar .build, copiar build de outro personagem) e o equipamento equipado.

Código: `src/lib/BuildPanel.svelte`, `src/lib/logCharacter.ts` (`activeSource`)

#### Scenario: Personagem confirmado pelo log

- **WHEN** o log viu Fenrir subir de nível e Fenrir é o perfil ativo
- **THEN** a aba Personagem mostra o cartão de Fenrir com classe, nível, liga e "Confirmado pelo log do jogo", depois a build e o equipamento

#### Scenario: Personagem escolhido à mão

- **WHEN** o jogador escolheu Lyra no seletor
- **THEN** o cartão de Lyra diz "Escolhido à mão"

### Requirement: Pergunta explícita sem personagem confirmado

Sem personagem confirmado, a primeira e única coisa da aba Personagem SHALL ser um bloco destacado "Qual personagem você está jogando?" com a lista de um clique (nome, classe, nível, liga, visto por último), "Novo personagem" e o atalho Shift+F3. Nada de nenhum perfil SHALL aparecer até uma escolha ou confirmação do log. O bloco SHALL receber o foco quando a aba abre nesse estado.

Código: `src/lib/BuildPanel.svelte`, `src/lib/CharacterChoices.svelte`

#### Scenario: Login sem prova

- **WHEN** o log viu um login e ninguém foi confirmado, e o jogador abre a aba Personagem
- **THEN** a aba mostra só o bloco "Qual personagem você está jogando?", focado, com Fenrir e Lyra (classe, nível, liga, visto por último) e "Novo personagem", sem build nem equipamento

#### Scenario: Escolha no bloco

- **WHEN** o jogador clica em Lyra no bloco
- **THEN** a aba mostra o cartão de Lyra, a build dela e o equipamento dela

### Requirement: Aviso nas abas que precisam de personagem

Sem personagem confirmado, as abas Guia e Melhorias SHALL mostrar no topo o aviso "Selecione o personagem na aba Personagem", que leva à aba Personagem.

Código: `src/App.svelte`

#### Scenario: Melhorias sem personagem

- **WHEN** nenhum personagem está confirmado e o jogador abre Melhorias
- **THEN** o topo da aba diz "Selecione o personagem na aba Personagem" e o clique abre a aba Personagem

### Requirement: Último personagem ativo

O app SHALL guardar em `profiles.json` o último perfil ativo da liga (`last_active`). A dúvida do log tira o ativo, mas MUST NOT apagar o último ativo; esquecer o perfil ou trocar de liga SHALL apagá-lo. Ele só recebe o equipamento apertado com F2 (`gear-capture`) e MUST NOT ativar o perfil nem mostrar os dados dele no estado neutro.

Código: `ProfileStore::last_active`

#### Scenario: Login sem prova guarda o último ativo

- **WHEN** Fenrir está ativo e o log vê um login novo sem prova
- **THEN** nenhum perfil fica ativo, o overlay fica em "Qual personagem?" e Fenrir continua como último ativo

#### Scenario: Perfil esquecido

- **WHEN** o jogador esquece o perfil que era o último ativo
- **THEN** não há último ativo, e o equipamento apertado vai para o único perfil da liga, se só houver um
