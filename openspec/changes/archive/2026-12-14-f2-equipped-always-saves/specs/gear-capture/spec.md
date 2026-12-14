## MODIFIED Requirements

### Requirement: Só item equipado vira equipamento

Um item SHALL entrar no equipamento só se o cursor, lido no aperto do F2, estava sobre um slot, pela geometria dos ícones: a calibração do tamanho atual da janela, senão o layout padrão. A calibração MUST NOT ser exigida. Da bolsa, de outro lugar ou com o jogo fora de foco MUST NOT ser salvo, mas SHALL ser precificado. Um único Ctrl+C por aperto.

Código: `domain::inventory::press_place`, `domain::capture::route_press`

#### Scenario: Slot do equipamento é salvo

- **WHEN** com o inventário aberto, a captura guiada espera o Elmo e o jogador aperta F2 com o cursor sobre o slot do Elmo
- **THEN** o elmo é guardado no slot e a captura passa ao próximo

#### Scenario: Sem calibração, o layout padrão salva

- **WHEN** não há calibração para 2560x1440 e o jogador aperta F2 sobre o anel equipado, num lugar onde o layout padrão desenha o ícone do Anel 1
- **THEN** o anel é salvo no Anel 1, como num inventário calibrado

#### Scenario: Aperto no vão entre dois slots

- **WHEN** sem calibração, o jogador aperta F2 sobre as luvas equipadas num ponto que fica no vão de poucos pixels entre o desenho do Anel 1 e o das luvas
- **THEN** o aperto vale para o slot mais próximo em que a classe do item cabe (as luvas) e o item é salvo ali; um aperto longe de qualquer slot continua fora do equipamento

#### Scenario: Célula da bolsa não é salva, mas é precificada

- **WHEN** sem captura guiada, o jogador aperta F2 sobre um item numa célula da bolsa
- **THEN** a view do item mostra e precifica o item, e o equipamento capturado não muda

#### Scenario: Bolsa durante a captura guiada

- **WHEN** a captura guiada espera um slot e o jogador aperta F2 sobre a bolsa
- **THEN** nada é guardado (um aperto de captura nunca precifica), o slot continua esperando e o painel diz para apertar sobre o slot do equipamento

#### Scenario: Geometria desconhecida não salva

- **WHEN** o jogo não está em primeiro plano (ou não há cursor) no aperto do F2
- **THEN** nada é salvo no equipamento; durante uma captura guiada o painel diz que o jogo não estava em foco

#### Scenario: Usar como meu item atual só com item equipado

- **WHEN** o último item verificado veio da bolsa e o jogador clica em "Usar como meu item atual"
- **THEN** nada é salvo e a view diz que só um item apertado sobre o slot do equipamento pode ser salvo

### Requirement: F2 sobre um item equipado salva sozinho

Um F2 sobre um slot do equipamento SHALL sempre salvar o item naquele slot, sem clique, com o preço quando chegar ("Salvo em <slot>"). Destino: o personagem ativo; senão o último ativo da liga; senão o único perfil. Salvar MUST NOT ativar ninguém. Com vários perfis e nenhum ativo antes, o item SHALL esperar (com o preço) até alguém ficar ativo e ser salvo nele, salvo se passar de 10 min ou o slot for salvo de novo.

Código: `ProfileStore::save_pressed`, `gear.rs` (`pick`)

#### Scenario: Anel equipado salvo com o preço

- **WHEN** há um personagem ativo e o jogador aperta F2 sobre o Anel 2 no inventário aberto
- **THEN** o anel substitui o Anel 2 desse personagem em `profiles.json`, a view mostra "Salvo em Anel 2" e, quando o preço chega, ele fica no anel (valor do equipamento no Wealth)

#### Scenario: Log em dúvida depois de um login

- **WHEN** o log viu um login novo ainda sem prova (nenhum ativo), o último ativo era SahttenHardt, e o jogador aperta F2 sobre o elmo equipado
- **THEN** o elmo é salvo no equipamento de SahttenHardt e o app continua sem personagem ativo até a prova do log ou a escolha

#### Scenario: Um perfil só

- **WHEN** a liga tem um perfil só, nenhum ativo, e o jogador aperta F2 sobre um item equipado
- **THEN** o item é salvo nesse perfil

#### Scenario: Sem personagem ativo

- **WHEN** a liga tem dois perfis, nenhum foi ativo, e o jogador aperta F2 sobre as botas equipadas e depois escolhe Lyra
- **THEN** nada é salvo no aperto, a view diz que espera o personagem, e as botas entram no equipamento de Lyra na escolha, com o preço que chegou antes

#### Scenario: O log prova o personagem depois

- **WHEN** as botas esperam o personagem e o log prova Fenrir (subida de nível) cinco minutos depois
- **THEN** as botas entram no equipamento de Fenrir; uma escolha posterior de outro personagem não as leva

#### Scenario: Bolsa continua sem salvar

- **WHEN** o jogador aperta F2 sobre um item da bolsa com um personagem ativo
- **THEN** o item é precificado e o equipamento não muda
