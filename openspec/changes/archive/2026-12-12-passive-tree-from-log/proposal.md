## Why

O jogador importa a árvore de passivas uma vez (código do Path of Building) e depois a árvore muda a cada ponto gasto ou devolvido; reimportar a cada mudança não é prático. O `Client.txt` já registra cada alocação e devolução na sessão (`Successfully allocated passive skill id: <id>, name: <nome>` e `Successfully unallocated passive skill id: <id>, name: <nome>`), o que permite manter a árvore em dia sozinha. O Denilson pediu a funcionalidade explicitamente, então esta change conta como aprovada (ADR 0008 do handbook).

Verificado, só leitura, no log real dele (sem copiar o arquivo): as duas linhas existem; o mesmo formato vale para a árvore do personagem e para a árvore do atlas (os ids do atlas começam com `Atlas`); as linhas só aparecem para a sessão corrente; não há linha de respec nem de "resetar todos os passivos" (cada devolução é uma linha `unallocated`, em sequência), e não há marcador de weapon set na linha (só a mensagem de pontos recebidos, `You have received N Weapon Set Passive Skill Points.`, que não é usada).

## What Changes

- `log_watcher`: dois eventos novos, `PassiveAllocated{id,name,at}` e `PassiveUnallocated{id,name,at}` (`at` é o horário da própria linha do log); chat não gera evento. `spawn_with_events` entrega os eventos de cada leitura (e diz se são do backfill) sem mudar o `spawn`.
- Árvore ao vivo por personagem: parte da alocação importada do PoB, aplica as mudanças do log em ordem e guarda as mudanças (com horário) em `passives.json`, local, com escrita atômica (nome temporário único, gravações em série). Nova importação do PoB limpa as mudanças. Linhas lidas com o personagem desconhecido esperam o nome na mesma sessão; se a sessão acaba antes, são descartadas e a tela mostra "N alterações não atribuídas".
- Árvore do personagem x atlas: o id decide contra os dados da árvore que a importação já usa (`game_id` do nó); sem dados da árvore, só os ids do atlas (prefixo `Atlas`) são descartados e o resto fica como desconhecido, com o nome.
- Build: a seção da árvore mostra "Árvore: importada do PoB + N mudanças pelo log", as últimas mudanças (+/- nome), "Reimportar do PoB" e o aviso "a árvore pode estar desatualizada, reimporte" quando uma devolução cita um nó que não está alocado ou uma alocação cita um já alocado. Textos nos 7 idiomas.
- A build ativa que Melhorias, Guia e a aba Build usam reflete a árvore ao vivo. O assistente só vê a árvore ao vivo e os nomes das últimas mudanças sob o mesmo opt-in do nível e da zona (`ProgressPermit`); sem ele, só a árvore importada do PoB.

## Capabilities

### New Capabilities

- `passive-tree`: árvore de passivas ao vivo a partir do log.

### Modified Capabilities

- `game-log`: eventos de passivas e o que sai da máquina.
- `agent-tools`: o progresso compartilhado passa a incluir os nomes das últimas mudanças de passivas.

## Impact

- `crates/log_watcher` (`parse.rs`, `watch.rs`), `crates/build/src/live_tree.rs`, `crates/guide/src/live.rs`, `crates/domain/src/progress.rs`, `src-tauri/src/passives.rs`, mudanças pequenas em `builds.rs`, `game_log.rs`, `gear.rs`, `guide.rs`, `agent.rs`, `lib.rs`; `src/lib/TreeLive.svelte`, `BuildPanel.svelte`, 7 catálogos de i18n; `docs/install.md`, `README.md`.
- Inegociáveis: o `Client.txt` continua só leitura; nada de leitura de memória ou tela; a importação não busca URLs; os dados vindos do `Client.txt` só vão ao provedor de IA com a configuração separada de compartilhar (`ProgressPermit`), agora também com os nomes das últimas passivas alocadas ou devolvidas (nunca o nome do personagem). O texto da configuração e o inegociável do `CLAUDE.md` dizem isso. Sem dependência nova (`serde_json` passa a ser dependência normal do crate `build`).
