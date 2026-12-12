## Why

Reclamação antiga do Denilson, que travou o test27: "o overlay nunca detecta quando troco de personagem... ou se crio um novo... sempre fica com os dados do personagem antigo" e "a build salva é sempre uma build velha de outro personagem". Ele pediu para repensar do zero a base de perfil/personagem/builds vinculadas e chamou a detecção pelo log de "horrível, nunca funciona, é lenta". Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

Causa raiz, no código de hoje:

1. Três lugares decidiam "quem é o personagem" e cada um tinha um "fallback": `builds.json` mostrava a build "sem personagem" (a do `build.json` antigo) sempre que nenhum personagem era conhecido, e a oferecia em primeiro lugar em "Builds salvas"; `gear.rs::follow_log` só trocava o personagem ativo quando o log nomeava outro, então depois de um login o personagem antigo continuava ativo (build, equipamento, riqueza, árvore) até uma subida de nível, que num personagem alto leva horas.
2. Uma subida de nível de outro personagem conhecido no mesmo login era tratada como de membro do grupo ("um personagem por login"): se a linha de login não aparecesse, a troca nunca era vista.
3. O palpite pela zona do login ativava um personagem sem confirmação.
4. O log era lido a cada 1 s, e a identidade só vinha da subida de nível: daí a lentidão.

## What Changes

- **Um modelo, uma fonte da verdade:** o perfil de personagem (`domain::capture::Profile`, guardado em `profiles.json`, `ProfileStore`), com chave (nome do personagem, liga). Cada perfil tem a sua build (código do PoB), o seu equipamento capturado, o nível, a classe e a última zona. Não existe mais build, equipamento ou progresso global: `builds.json`, `build.json` e `gear.json` deixam de ser lidos depois da migração. A árvore ao vivo segue o perfil ativo (nunca o último nome do log); a riqueza tem duas visões, "Liga" (baú compartilhado mais o equipamento de todos os personagens da liga) e "Personagem" (só o equipamento do perfil ativo; nada no estado neutro); as marcas do guia seguem a build do perfil.
- **Perfil ativo:** um só lugar decide (`gear.rs`, que guarda o `ProfileStore`), e tudo lê dele. A escolha do jogador é a fonte da verdade. Sem perfil ativo, ou com o log mostrando um login ainda não confirmado, o app fica num estado neutro e vazio ("Qual personagem?") com o seletor de um clique; NUNCA cai nos dados de outro personagem.
- **Sem vazamento entre personagens:** personagem novo começa vazio (só a caixa de importação). Somem a oferta automática "Builds salvas" e a build "Sem personagem vinculado". A build de outro personagem só chega pela ação explícita "Copiar build de outro personagem", que lista dono, liga e data.
- **Migração única** de `gear.json` + `builds.json` + `build.json` para `profiles.json`: o que tem dono conhecido vai para o perfil dele; a build sem dono (e a de nome sem registro) vai para o arquivo morto (`archive`, guardado no disco, só alcançável por "Copiar build de outro personagem"). Os arquivos antigos ficam no disco renomeados para `*.migrated`.
- **Liga:** um perfil pertence à liga em que é jogado (a liga do app: a escolhida em Settings ou a única atual). O seletor e a detecção só veem os perfis da liga atual; uma liga nova começa sem personagens, então os do Early Access não aparecem no 1.0. Perfis migrados sem liga conhecida ficam "sem liga" e são adotados pela liga atual só quando o próprio nome deles aparece numa subida de nível ou o jogador os escolhe.
- **Detecção pelo log** (só sinais passivos do `Client.txt`): login ou volta à seleção (`Async connecting to <host>.login.pathofexile…`) e a abertura do cliente (`***** LOG FILE OPENING *****`) põem o app no estado neutro; a subida de nível que nomeia um personagem conhecido da liga confirma (e troca) na hora, mesmo que outro já tenha sido confirmado no mesmo login; a morte de um personagem conhecido também; nome desconhecido continua perguntando ("É você?"), agora como uma opção de um clique no seletor; a primeira área do login com nível de área 1 vira a dica "personagem novo?"; a última zona de um personagem conhecido vira só uma sugestão no topo do seletor, nunca ativa nada.
- **Velocidade:** o tail é por evento (no Windows, notificação de mudança na pasta do log) com sondagem de reserva a cada 200 ms (antes 1 s), sempre a partir do último offset; teste de tempo no `cargo test`.
- **Troca instantânea:** a pílula "Trocar personagem" fica sempre visível no overlay (com ou sem log) e abre o seletor de um clique (perfis da liga, o "É você?" pendente, os sem liga e "Novo personagem"); a hotkey nova `pick_character` (padrão Shift+F3, reconfigurável) mostra o overlay com o seletor aberto.
- **Pronto para a API:** trait `domain::capture::CharacterSource` (lista de personagens com liga, nível e classe; equipamento por personagem), com `ProfileStore::sync_from_source`. Nenhuma implementação OAuth agora (o registro de apps da GGG está fechado).

### Substitui

- `build-per-character`: os requisitos de `builds.json`, da build "sem personagem", de `list_builds`/`choose_build` como oferta e da migração do `build.json` para a build sem personagem.
- `character-switch`: o aviso "Personagem mudou: importar build?" e a classe/nível à mão como substituto do personagem (o seletor de perfis toma o lugar).
- `gear-equipped-only`: onde diz que o F2 salva no "personagem ativo" do `gear.json`, passa a ser o perfil ativo do `profiles.json`; sem perfil ativo, nada é salvo (como antes).

## Capabilities

### New Capabilities

- `character-profiles`: o perfil de personagem, o perfil ativo, a migração, a liga, a detecção pelo log, o seletor e a hotkey, a fonte futura da API.

## Impact

- `crates/domain/src/capture.rs` (`Profile`, `ProfileStore`, `ProfileKey`, `CharacterSource`, migração), `crates/log_watcher` (`parse.rs`, `identity.rs`, `watch.rs`: espera por evento), `crates/hotkey` (ação `pick_character`), `src-tauri/src/gear.rs`, `builds.rs`, `game_log.rs`, `passives.rs`, `lib.rs`, permissões, `src/App.svelte`, `src/lib/BuildPanel.svelte`, `src/lib/CapturePanel.svelte`, `src/lib/buildLink.ts`, `src/lib/logCharacter.ts`, 7 catálogos.
- Inegociáveis: só leitura do log (aberto compartilhado, nunca copiado); nada é enviado ao jogo nem para fora da máquina; nomes de outros jogadores e chat nunca são guardados (só a tag de mão única, em memória); os nomes guardados são só dos personagens do próprio jogador, locais. Sem crate novo (a notificação de pasta usa o `windows-sys` que já existe, com mais um recurso).

Acréscimo pedido pelo Denilson: "a tela 'build' poderia ser algo como 'personagem'. Nessa tela, a primeira coisa que aparece quando o usuário abre um personagem novo é deixar bem explícito que ele precisa selecionar o personagem atual (caso não tenha sido possível pelo log)". A aba Build vira a aba Personagem, centro do personagem, com a pergunta explícita no estado neutro.
