## ADDED Requirements

### Requirement: Reconfirmação pela zona depois do login

A primeira zona após um login SHALL ser comparada com a última zona (e nível de área) dos personagens conhecidos da liga. Se o personagem ativo antes do login é o ÚNICO que bate, ele SHALL voltar a ser o ativo com a origem "reconhecido pela zona". MUST NOT reconfirmar sem personagem antes, com zona ou nível diferentes, com outro conhecido na mesma zona, ou com a primeira área de nível 1.

Código: `crates/log_watcher/src/identity.rs` (`recognize`, `Source::Zone`)

#### Scenario: Relog na mesma cidade

- **WHEN** Fenrir estava confirmado, o jogador volta à seleção, entra de novo e a primeira zona é Clearfell Encampment, a última zona de Fenrir, e nenhum outro personagem tem essa última zona
- **THEN** Fenrir volta a ser o ativo sem subir de nível, com a origem "reconhecido pela zona", e o guia mostra as marcas dele

#### Scenario: Dois personagens na mesma cidade

- **WHEN** Fenrir e Lyra têm Clearfell Encampment como última zona e a primeira zona depois do login é Clearfell Encampment
- **THEN** ninguém é reconfirmado e a pergunta "Qual personagem?" aparece no jogo

#### Scenario: Outra zona

- **WHEN** Fenrir estava confirmado e a primeira zona depois do login é The Grelwood, que não é a última zona dele
- **THEN** ninguém é reconfirmado e a pergunta aparece no jogo

#### Scenario: Ninguém antes

- **WHEN** o app abriu com o jogo, o histórico não confirmou ninguém antes do login e nenhum perfil estava ativo
- **THEN** ninguém é reconfirmado e a pergunta aparece no jogo

### Requirement: Pergunta no jogo quando a zona não reconhece

Quando a primeira zona após o login não reconfirma ninguém, o app SHALL abrir a pergunta "Qual personagem?" no mini HUD. Escolher nela SHALL valer como a escolha no seletor. A pergunta SHALL sumir com uma prova do log, uma escolha, o ✕ ou um login novo; dispensada, MUST NOT voltar até o próximo login. A faixa do personagem SHALL dizer que a pergunta está aberta no jogo.

Código: `crates/log_watcher/src/identity.rs` (`asking`), `src-tauri/src/character_prompt.rs`

#### Scenario: Escolher na pergunta

- **WHEN** a pergunta está aberta e o jogador clica em Lyra
- **THEN** Lyra é o perfil ativo como se escolhida no seletor, a pergunta some e o guia da zona volta com as marcas dela

#### Scenario: Subida de nível antes da resposta

- **WHEN** a pergunta está aberta e o log mostra a subida de nível de Fenrir, conhecido
- **THEN** Fenrir é o ativo e a pergunta some

### Requirement: Correção da reconfirmação pela zona

A reconfirmação pela zona SHALL ser provisória: subida de nível ou morte de OUTRO conhecido SHALL trocar na hora; subida de nível de um nome desconhecido SHALL ser perguntada ("É você?"), MUST NOT ser tratada como de membro do grupo. A subida de nível do próprio personagem SHALL mudar a origem para "subida de nível". O equipamento salvo pelo F2 e a última zona enquanto isso ficam com ele (risco aceito).

Código: `crates/log_watcher/src/identity.rs` (`level_up`, `death`)

#### Scenario: Reconhecido errado

- **WHEN** Fenrir foi reconhecido pela zona e o log mostra a subida de nível de Lyra, conhecida
- **THEN** Lyra passa a ser a ativa na hora

#### Scenario: Personagem novo depois de reconhecer outro

- **WHEN** Fenrir foi reconhecido pela zona e um nome desconhecido sobe de nível
- **THEN** o overlay pergunta "É você?" sobre esse nome, sem guardá-lo antes do "sim"

## MODIFIED Requirements

### Requirement: Nome desconhecido, dicas e sugestões

Um nome desconhecido numa subida de nível SHALL ser perguntado ("É você?") e MUST NOT ser guardado antes do "sim". A primeira área do login com nível 1 SHALL virar a dica "personagem novo?". Fora da reconfirmação pela zona, a última zona de um conhecido SHALL ser só uma sugestão no seletor e na pergunta no jogo e MUST NOT ativar perfil.

Código: `crates/log_watcher/src/identity.rs` (`Identity::level_up`, `suggestion`, `Hint`)

#### Scenario: Personagem recém-criado

- **WHEN** depois de um login a primeira área tem nível 1 e uma subida de nível nomeia um personagem desconhecido
- **THEN** o seletor mostra a dica de personagem novo e a opção de um clique com esse nome, e nada é guardado antes da escolha

#### Scenario: Sugestão sem reconfirmar

- **WHEN** Lyra estava ativa antes do login e a primeira zona é a última zona só de Fenrir
- **THEN** ninguém é ativado, e Fenrir aparece marcado como sugestão na pergunta e no seletor

### Requirement: Aba Personagem como centro do personagem

A aba Build SHALL se chamar "Personagem" (Character nos outros idiomas) e mostrar, nesta ordem: o cartão do personagem ativo (nome, classe, nível, liga e a origem: confirmado pelo log, reconhecido pela zona ou escolhido à mão), a build dele (importar, copiar código PoB, exportar .build, copiar build de outro personagem) e o equipamento equipado.

Código: `src/lib/BuildPanel.svelte`, `src/lib/logCharacter.ts` (`activeSource`)

#### Scenario: Personagem confirmado pelo log

- **WHEN** o log viu Fenrir subir de nível e Fenrir é o perfil ativo
- **THEN** a aba Personagem mostra o cartão de Fenrir com classe, nível, liga e "Confirmado pelo log do jogo", depois a build e o equipamento

#### Scenario: Personagem escolhido à mão

- **WHEN** o jogador escolheu Lyra no seletor
- **THEN** o cartão de Lyra diz "Escolhido à mão"

#### Scenario: Personagem reconhecido pela zona

- **WHEN** Fenrir voltou a ser o ativo pela primeira zona depois do login
- **THEN** o cartão de Fenrir diz "Reconhecido pela zona"
