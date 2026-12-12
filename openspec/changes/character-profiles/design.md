## Contexto

Antes desta change, "quem é o personagem" vivia em três lugares (`gear.json`, `builds.json` com a build "sem personagem", e a identidade do log), cada um com o seu fallback. A falha visível era sempre a mesma: depois de trocar ou criar personagem, o overlay mostrava a build e o equipamento do anterior.

## Decisões

### Um registro por personagem: `Profile` em `profiles.json`

`Profile` (antes `CharacterGear`) guarda nome, liga, classe, nível, última zona, equipamento capturado e a build (`ProfileBuild`: código, rótulo, data). `ProfileStore` (antes `GearStore`) guarda os perfis, a chave do ativo (`ProfileKey { name, league }`) e o arquivo morto. Um arquivo só, escrito de forma atômica. A chave tem a liga porque um personagem pertence a uma liga; o nome sozinho identifica o personagem no realm, mas a liga evita que perfis de ligas passadas apareçam no seletor da atual.

`build-price.json` (preço por hash do código), `build-targets.json` (itens desejados por build) e as marcas do guia (por passos da build) continuam chaveados pela build: como a build é do perfil, seguem o perfil sem cópia. `passives.json` continua por nome, mas a árvore mostrada é a do perfil ativo, nunca a do último nome do log. A riqueza tem duas visões, escolhidas pelo jogador e lembradas no computador (pedido do Denilson: "gosto de ter a opção de ver os dois"). "Liga": a moeda digitada do baú, que no PoE 2 é da conta e da liga, compartilhado entre os personagens (guardar moeda por personagem inventaria dados), mais o equipamento de todos os personagens da liga. "Personagem": só o equipamento do perfil ativo; no estado neutro, nada. Cada registro guarda o valor de cada personagem (`characters`) além da soma; registros antigos não têm, e o `gear` deles era o do personagem ativo na época: aparecem só na visão Liga. O inventário (bolsa) de cada personagem não é rastreado pelo exiled (os ícones do inventário são só apertos de F2, sem valor guardado), então não entra na visão Personagem.

### Um decisor do perfil ativo

`gear.rs` guarda o `ProfileStore` e é o único que muda `active`. Entradas: a escolha do jogador (seletor, hotkey, lista da aba Build), a confirmação do log (subida de nível ou morte de um nome conhecido, "sim" no "É você?") e o login visto no log (vai para neutro). O palpite pela zona nunca ativa. A build em memória (`builds.rs`) recebe o código do perfil ativo em `push_to_builds`; sem perfil ativo, não há build nem equipamento, e o `get_build` devolve o dono junto (`owner`), que a interface confere antes de mostrar.

### Liga

A liga do app (`Pricer::current_league`) é o escopo: `ProfileStore::set_league`. Mudou a liga e o ativo é de outra: neutro. Perfil migrado fica com liga `None` ("sem liga"): o seletor lista esses à parte; uma escolha ou a subida de nível com o nome dele o adota na liga atual (nome igual = mesmo personagem no realm). Um perfil com liga conhecida nunca é adotado por outra liga: o personagem do Early Access com o mesmo nome jogado no 1.0 vira um perfil novo, vazio.

### Detecção

Sinais (todos linhas do sistema, nunca chat):

| Linha | Efeito |
|---|---|
| `***** LOG FILE OPENING *****` | cliente abriu: neutro (`Event::ClientOpened`) |
| `Async connecting to <host>.login.pathofexile…:<porta>` | login ou seleção de personagem: neutro (`Event::CharacterSelect`) |
| `: <nome> (<classe>) is now level N` | nome conhecido da liga (mesma classe base): confirma e troca na hora; desconhecido: pergunta |
| `: <nome> has been slain.` | nome conhecido: confirma |
| `Generating level 1 area "…"` como primeira área do login | dica "personagem novo?" |
| primeira zona do login = última zona de um conhecido | só sugestão no seletor |

`/played`, `/age` e `/deaths` não trazem o nome do personagem, então não servem. Nada de chat, nada de nome de outro jogador.

### Velocidade

O laço do `log_watcher` passa a esperar num `Waiter`: o padrão dorme até 200 ms; no Windows, `src-tauri/src/log_wake.rs` espera uma notificação de mudança na pasta do `Client.txt` (`FindFirstChangeNotificationW`, tamanho e escrita) com o mesmo limite de 200 ms (o NTFS pode atrasar a notificação de um arquivo aberto pelo jogo, daí a sondagem de reserva). A leitura já era incremental a partir do último offset.

### Fonte futura (API da GGG)

`CharacterSource` define `characters()` (nome, classe, nível, liga) e `equipment(name)`. `ProfileStore::sync_from_source` cria ou atualiza os perfis da lista sem tocar em build nem em equipamento já capturado. Sem implementação agora.

## Riscos

- A linha de login e a de abertura do log vêm de rastreadores da comunidade; sem o jogo, não há como confirmar que o PoE 2 1.0 escreve a de login a cada volta à seleção. Se não escrever, a troca ainda é vista pela subida de nível de um conhecido, pela escolha (pílula/hotkey) e nunca fica um perfil velho "confirmado" depois de uma abertura do cliente.
- Perfis migrados sem liga precisam de uma escolha ou de uma subida de nível para voltar a aparecer como da liga atual.
