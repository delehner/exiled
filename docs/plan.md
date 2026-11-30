# Overlay para Path of Exile 2 — Plano do Projeto

Documento de partida do projeto (escrito pelo Denilson, 2026-11-29). Descreve o objetivo, as restrições, a arquitetura sugerida e a ordem de construção. Decisões tomadas depois ficam em [`adr/`](adr/).

## 1. Objetivo

Um overlay de desktop para Path of Exile 2 que une três coisas que hoje vivem em ferramentas separadas:

1. **Comparação de preços** de itens (price check).
2. **Guia de build** que acompanha o personagem da campanha ao endgame, incluindo o **custo estimado da build**.
3. **Guia de crafting** que compara o preço de comprar um item com o custo esperado de craftá-lo e gera o passo a passo do craft.
4. **Agente LLM** (provedor agnóstico, com chave do próprio usuário) que responde perguntas usando os três módulos acima como ferramentas.

Modelo de distribuição: **gratuito, sustentado por Patreon** (seção 9).

O diferencial é a integração: o price check conhece o build, e o build conhece os preços.

## 2. Restrições inegociáveis (política da GGG)

O overlay é estritamente **read-only**. Qualquer feature que viole os pontos abaixo está fora do escopo.

- **Uma ação por tecla pressionada.** Nenhuma hotkey pode disparar mais de uma ação no servidor do jogo.
- **Um único Ctrl+C como input sintético.** O único input que o overlay envia ao jogo é um Ctrl+C, só quando o jogador aperta a hotkey de price check, só com a opção "Copy the item for me" ligada (padrão) e a janela do Path of Exile 2 em primeiro plano, seguido de uma leitura do clipboard. Nada de repetição, timers, outras teclas, cliques ou movimento do mouse ([ADR 0007](adr/0007-one-key-price-check.md); regras de macro da GGG: invocação manual, uma função fixa, uma ação no jogo).
- **Não mover o cursor** nem clicar pelo jogador.
- **Não ler a memória** do processo do jogo.
- **Não modificar arquivos** do cliente.
- **Não exibir informação que o jogo não mostra** ao jogador (ex.: revelar mapa).
- **Clipboard, tela e logs:** tela e clipboard só uma vez por tecla pressionada; logs só com o usuário ciente do que é lido. A leitura contínua do `Client.txt` é permitida, desde que nunca dispare entrada no jogo, seja só leitura e o usuário possa ligar/desligar ([pesquisa](research/policies-and-data-sources.md#1-ggg-third-party-policy-reading-clienttxt)).
- **Não fazer engenharia reversa** de endpoints fora da documentação oficial.
- **Não embutir credenciais** no código nem nos binários distribuídos.
- Exibir aviso visível de que o projeto **não é afiliado nem endossado pela Grinding Gear Games**.
- User-Agent identificável nas chamadas às APIs da GGG.
- A GGG não certifica nenhuma ferramenta como permitida; manter distância da zona cinzenta.

Referências:
- Política de terceiros: https://www.pathofexile.com/developer/docs#policy
- Guia da comunidade sobre macros: https://www.pathofexile.com/forum/view-thread/2077975

## 3. Fontes de dados permitidas

| Fonte | O que fornece | Observações |
|---|---|---|
| Clipboard (Ctrl+C sobre o item) | Texto completo do item | Base de todo o price check |
| `Client.txt` (log do jogo) | Zona atual, level up, mortes, whispers | Leitura contínua permitida, só leitura e com o usuário ciente (seção 2) |
| poe2scout | Preços agregados de currency e únicos | **Fonte única de preços agregados** ([ADR 0004](adr/0004-minimal-external-dependencies.md)). O poe.ninja não é usado ([pesquisa](research/policies-and-data-sources.md#2-price-sources-poe2scout-and-poeninja)) |
| API de trade do PoE 2 | Listagens e preços de itens raros | Não documentada oficialmente; a política proíbe engenharia reversa de endpoints. Ferramentas existentes a usam, mas é risco. Tratar como **opcional e isolada** atrás de uma interface, com rate limit rigoroso |
| API oficial com OAuth | Personagens e equipamento | **Indisponível por ora:** a GGG não está aceitando novos registros de aplicação. Reavaliar periodicamente |
| RePoE / PoE2DB | Bases, mods, tiers, grupos de mods | Dados extraídos do jogo |
| Path of Building (fork PoE 2) | Definição do build: árvore, gemas, itens | Importar por código/arquivo; não reimplementar cálculo de DPS |

## 4. Stack sugerida

- **Tauri** (backend Rust + UI web): leve, com janela transparente, always-on-top e click-through.
- **UI:** framework web à escolha (React, Vue ou Svelte). *Decidido: Svelte 5 + Vite (ADR 0001).*
- **Armazenamento local:** SQLite para cache de preços, builds importados e histórico.
- **Regras de crafting em arquivos de dados** (JSON/TOML), nunca no código: o crafting muda a cada liga.

Notas:
- O jogo deve rodar em "Windowed Fullscreen"; overlays comuns não aparecem sobre fullscreen exclusivo.
- Evitar Overwolf.
- Referência de código para estudar: Exiled Exchange 2 (Electron, fork do Awakened PoE Trade) e Sidekick.

## 5. Arquitetura (módulos)

```
src-tauri/
  overlay/        janela, hotkeys globais, click-through, foco
  clipboard/      captura do texto do item (um Ctrl+C enviado pela hotkey, ADR 0007)
  item_parser/    texto do item -> estrutura tipada (base, raridade, ilvl, mods, tiers)
  log_watcher/    tail do Client.txt -> eventos (zona, level, morte)
  pricing/        clientes de trade e agregadores, cache, rate limiter
  build/          importação do PoB, modelo do build, progresso
  crafting/       regras, probabilidades, custo esperado, gerador de guia
  storage/        SQLite
src/              UI do overlay
data/             bases, mods, pesos estimados, regras de crafting por liga
```

*Decidido: o `item_parser` vive em `crates/item_parser`, lib pura fora do `src-tauri` (ADR 0001).* *O `build` (importação do PoB) segue o mesmo padrão em `crates/build`, e o `log_watcher` em `crates/log_watcher`.* *Integração entre as features (escopo do 1.0): tipos compartilhados em `crates/domain`, ferramentas tipadas do agente e navegação entre views ([`architecture.md`](architecture.md), [ADR 0009](adr/0009-shared-domain-layer-and-agent-tools.md)).*

O **`item_parser` é a fundação**: preço, build e crafting dependem todos do mesmo modelo de item. Modelar bem e cobrir com testes usando textos reais de itens.

## 6. Funcionalidades por fase

### Fase 1 — Price check (MVP)
- Janela transparente + hotkey global.
- Hotkey → captura do clipboard → `item_parser` → consulta de preço.
  - *Feito: price check com uma tecla (F2 por padrão, [ADR 0008](adr/0008-default-hotkeys-off-gameplay-keys.md)): com o mouse sobre o item e o jogo em primeiro plano, o overlay envia um Ctrl+C e lê o clipboard uma vez ([ADR 0007](adr/0007-one-key-price-check.md)). Hotkeys configuráveis nas configurações (price check, mostrar/esconder overlay, click-through), validadas em `crates/hotkey` contra os controles padrão do PoE 2.*
- Currency e únicos: preço agregado (poe2scout, fonte única).
- Raros: query no trade por mods, com faixa de ±% configurável.
- Rate limiter que respeita os headers da API + cache local.

**Pronto quando:** checar um item no jogo mostra uma faixa de preço em poucos segundos sem estourar rate limit.

### Fase 2 — Guia de build e custo da build
- Importar build do Path of Building (PoE 2).
- `log_watcher` detecta nível e zona; o overlay mostra só o próximo passo (nós da árvore, troca de gemas, itens-alvo).
  - *Feito: `crates/log_watcher` (tail do `Client.txt` só leitura, eventos de level up, zona e nível da área) e a configuração "Read game log (Client.txt)", desligada por padrão; ligada, o overlay mostra nível e zona numa linha de status. Formatos das linhas vindos de ferramentas da comunidade, com fixture sintética; falta conferir com uma captura real. Morte e whispers ficam para depois.*
- No endgame: checklist (resistências, ascendências, upgrades pendentes).
- **Custo da build:** para cada slot, busca no trade pelos mods exigidos.
  - Usar a mediana das 10–20 listagens mais baratas (resiste a price fixing).
  - Três níveis: orçamento, recomendado, ideal.
  - Ordenar upgrades por ganho por divine gasto.

**Pronto quando:** um build importado gera um roteiro por nível e um custo total com detalhamento por slot.

*Feito (issue #32):* importação do código do PoB na view Build do overlay (classe, ascendência, nível, grupos de skill com a principal, itens por slot; só o código é salvo, em `build.json`) e custo da build em `crates/pricing/src/build_cost.rs`: três níveis por slot (orçamento: só os mods principais, até 3, mínimo 70%; recomendado: todos os mods, mínimo 90%; ideal: todos, mínimo 110%), mediana das 10 listagens mais baratas, únicos pelo poe2scout, total e detalhamento por slot. As buscas só rodam no clique em "Price this build", uma de cada vez pelo rate limiter, canceláveis e em cache por 30 minutos ([ADR 0006](adr/0006-build-cost-searches-on-click.md)). Faltam o roteiro por nível (depende do `log_watcher`), o checklist de endgame, a ordenação de upgrades por ganho por divine e as joias da árvore.

### Fase 3 — Integração preço + build
- No price check, comparar o item com o que o build pede e com o equipado.
- Sugerir upgrades por slot dentro de um orçamento.
- Preencher a busca de trade com os stats prioritários do build.
- Equipamento atual: Ctrl+C manual em cada peça (API com OAuth indisponível por ora).

### Fase 4 — Comprar vs. craftar e guia de crafting
1. Definir o item-alvo: base + mods + tiers mínimos (vem do build).
2. **Preço de compra:** trade.
3. **Custo de craft:** preço da base + custo esperado das currencies, com preços ao vivo.
4. Comparar e exibir também o **risco** (variância), não só a média.
5. **Gerar o guia:** passos legíveis com pontos de decisão ("se sair X, pare; senão, continue com Y").

Ordem de implementação dos métodos:
- Primeiro os simples: essências, exalt, regal.
- Depois os complexos: omens, desecration (o recombinator está desativado desde o 0.5.0; entra só se voltar).

**Início:** 30/11/2026, por decisão do Denilson ("as formas de crafting não mudam, o jogo só adiciona"). O motor é construído sobre as mecânicas atuais (0.5.5); as mudanças do 1.0 (Reforging etc.) entram como dados depois das notas do patch.

**Pesos dos mods:** não estão nos arquivos do jogo (todos 1 ou 0). As probabilidades usam peso uniforme dentro do conjunto de mods elegíveis (base, item level, nível mínimo da currency, grupo), sempre rotuladas como estimativa; um `weights.json` opcional, com dados observados por nós, pode refinar depois. Fontes, licença, mecânicas e esquema de dados: [pesquisa](research/crafting-data.md).

**Pronto quando:** para um item-alvo, o overlay mostra "comprar por ~X" vs. "craftar por ~Y (faixa A–B)" e um roteiro de craft.

*Em andamento (issue #57):* motor em `crates/crafting`, começado antes das notas do 1.0 por decisão do Denilson (30/11/2026); as regras ficam em dados, então o 1.0 muda `data/`, não o motor. Feito: modelo de dados agnóstico à fonte (tiers, grupos, ilvl, pesos por tag, currencies como efeitos genéricos, essências), pool elegível e chances exatas de um passo por método, estratégias com regras de parada (transmute/augment → regal → exalt, spam de essência, chaos), P(acerto) por tentativa, tentativas e custo esperados com desvio padrão, Monte Carlo com semente (p10/p50/p90), guia gerado da mesma árvore, pesos plugáveis com confiança por chance e inferência do método a partir do item antes/depois (base para o modo de craft, #68). Testado só com dados sintéticos. Issue #72: métodos complexos como dados (omens como modificadores de operação, desecration com revelação, fracturing, Hinekora's Lock, limite de 1 mod crafted e 1 desecrated, caps de joia, alloys), biblioteca de estratégias montada pelo efeito (omens direcionados, essências em um e dois estágios, alchemy/annul/exalt, chaos com Whittling/Erasure, Perfect Essence, exalts de tier alto, desecration, fracture, Hinekora, comprar base parcial e terminar), otimizador que ordena tudo por custo esperado (p50/p90, chance dentro do orçamento, risco) e política ótima por MDP para comparar. Dados reais (issue #71): `cargo xtask crafting-data` gera `data/<liga>/` do export do RePoE fixado (Forbidden Rites, jogo 0.5.5.10: 1.711 mods regulares e 241 desecrated em 1.887 bases e 31 classes, ~2,2 MB) com regras e currencies escritas à mão com fonte; por decisão do Denilson os dados derivados do jogo não entram no repositório: são publicados como pacotes versionados em `updates/crafting-data/` do site e baixados, verificados (SHA-256) e guardados em cache pelo app, com o fixture sintético como reserva. O loader monta o `Dataset` com limites, caps por classe e mods desecrated, e `Engine::from_parsed` liga o `item_parser` ao motor. Essências feitas (30/11/2026, autorizado pelo Denilson): extraídas das tabelas do jogo da versão fixada (`cargo xtask crafting-data --essences fetch`, com o `pathofexile-dat` fixado por lockfile e SHA-256 das tabelas no `league.json`), só as essências comuns (Lesser a Perfect; corrompidas e Verisium Alloys de fora até a mecânica ser confirmada), publicadas pelos builds de dados do `release.yml` e do `data.yml`; uma linha marcada crafted que só uma essência dá (ex.: Onslaught da Perfect Essence of Haste na besta) entra no alvo e é planejada por ela. Faltam: ligar o `pricing` e o download ao app, a UI (comprar vs. craftar), o Reforging do 1.0 e as mecânicas sem regra documentada (Homogenising, Catalysing, Sanctification, Vaal, Putrefaction).

### Fase 5 — Agente LLM (provedor agnóstico)

O agente conversa e decide o que consultar; o código determinístico faz as contas. Só entra depois que as ferramentas das fases 1–4 existirem.

**Casos de uso**
- Perguntas em linguagem natural ("qual o upgrade mais barato pro meu peitoral?").
- Texto → busca estruturada de itens.
- Explicar o guia de craft gerado pelo motor e responder dúvidas.
- Avaliar se um item serve ao build, com justificativa.
- Sugerir alternativas quando o orçamento não alcança.

**Onde não usar LLM**
- Probabilidades, custo esperado e preços: sempre do código e das APIs.
- Price check por hotkey: precisa ser instantâneo.
- Conhecimento do jogo "de cabeça": injetar dados de `data/` ou expor como ferramenta.

**Arquitetura**
1. **Ferramentas:** cada módulo expõe funções tipadas com schema JSON (`buscar_preco`, `custo_do_build`, `caminho_de_craft`, `comparar_com_equipado`). Todas somente leitura; nenhuma envia input ao jogo.
2. **`LlmProvider`:** interface que normaliza tool calling entre Anthropic, OpenAI, Google e Ollama. Avaliar um crate Rust multi-provedor antes de escrever do zero. Começar com um provedor e deixar a interface pronta para os demais.
3. **Loop do agente:** mensagem → modelo → chamadas de ferramenta → resultados → resposta, com limite de iterações.
4. **Contexto automático:** build ativo, nível, zona, último item checado, dados do patch.
5. **Regra no prompt de sistema:** todo número vem de ferramenta; o modelo nunca estima.
6. **Testes:** conjunto fixo de perguntas com as chamadas de ferramenta esperadas, rodado a cada troca de modelo.
7. **UI:** painel de chat por hotkey, streaming, fonte de cada número visível.

**Autenticação: apenas chave de API (BYOK)**
- O usuário cola a própria chave de cada provedor; Ollama local não precisa de chave.
- Onboarding guiado: botão que abre a página de chaves do provedor + campo para colar.
- Chaves guardadas no cofre do sistema (Windows Credential Manager via keyring), nunca em arquivo de texto.
- **Não usar login OAuth para consumir assinaturas de consumidor** (Google AI Pro, ChatGPT, Claude). No caso do Gemini, isso viola os termos da Google e já causou suspensão de contas.

**Dois níveis de modelo, definidos em arquivo de config**
- *Rápido* (texto → query, classificação, respostas curtas): modelos pequenos, ex. Claude Haiku, GPT Luna, Gemini Flash-Lite.
- *Raciocínio* (adaptar build, explicar craft, decidir upgrades): modelos intermediários, ex. Claude Sonnet, GPT Sol, Gemini 4.
- *Local* (opcional): modelo com tool calling via Ollama; disputa VRAM com o jogo.
- Nomes e preços de modelos mudam a cada poucos meses: nunca fixar no código; confirmar nas páginas oficiais.

**Pronto quando:** uma pergunta sobre upgrade ou craft retorna resposta com números vindos das ferramentas, funcionando com pelo menos dois provedores.

## 7. Limitação conhecida: pesos dos mods

O cliente do PoE 2 não expõe os pesos dos modificadores, ao contrário do PoE 1. Consequências:

- Toda probabilidade de craft é **estimativa**, calculada com dados próprios: dados do jogo (bases, mods, tiers, grupos de mods) e peso uniforme dentro de cada grupo de mods. O Craft of Exile não é usado ([ADR 0004](adr/0004-minimal-external-dependencies.md); sem licença pública para os pesos, ver [pesquisa](research/policies-and-data-sources.md#4-crafting-engines-and-mod-weights)).
- Alguns sistemas (ex.: desecration) não têm pesos conhecidos.
- A UI deve mostrar **faixas** e deixar claro que são estimativas.
- Os pesos ficam em `data/`, versionados por liga, fáceis de atualizar.
- Passos determinísticos sempre que o resultado não depender de sorteio.

O motor de craft é nosso. O **pyoe2-craftpath** (Rust) pode servir de referência de algoritmo, mas não entra como dependência ([ADR 0004](adr/0004-minimal-external-dependencies.md)): a versão publicada (0.5.1) foi testada no patch 0.4.0 e está parada ([pesquisa](research/policies-and-data-sources.md#4-crafting-engines-and-mod-weights)).

## 8. Fora do escopo

- Reimplementar o cálculo de DPS do Path of Building (comparar stats e pesos, não dano simulado).
- Qualquer automação de gameplay.
- Leitura de tela/OCR para agir no jogo.

## 9. Distribuição e sustentação

**Decisão: gratuito, sustentado por Patreon.**

- Todas as funcionalidades livres para todos; sem paywall. A política da GGG diz que, como regra geral, a propriedade intelectual dela não pode gerar receita comercial, e doações são o padrão do ecossistema.
- Recompensas do Patreon que não bloqueiam funcionalidade: nome nos créditos, cargo no Discord, voto no roadmap, bastidores do desenvolvimento.
- Sem custo de LLM para o projeto: cada usuário usa a própria chave (BYOK).
- Considerar código aberto: a comunidade desconfia de overlays fechados, e transparência sobre o que o app lê e envia é argumento de adoção. *Decidido: privado agora, abrir depois do MVP.*
- Aviso de não afiliação com a GGG no app e na página do Patreon.
- Se um dia surgir a ideia de plano pago, consultar a GGG por escrito antes.

## 10. Pontos a verificar no início

- [x] Texto original da política da GGG sobre leitura de clipboard: "Reading from the screen or clipboard may only be performed once per manual key press". O Ctrl+C enviado pela hotkey de price check segue as regras de macro (invocação manual, uma função fixa, uma ação no jogo; [ADR 0007](adr/0007-one-key-price-check.md)). Para logs, a única regra é "You may only read this information as long as the user is aware of what you are doing with that data": `log_watcher` contínuo permitido, só leitura, sem disparar entrada no jogo, com opção de ligar/desligar ([pesquisa](research/policies-and-data-sources.md#1-ggg-third-party-policy-reading-clienttxt)).
- [x] Termos de uso do poe2scout e do poe.ninja para consumo por apps: poe2scout tem API pública, sem termos nem rate limit publicados, e pede `User-Agent` com contato; poe.ninja só tolera os endpoints de economia documentados, bloqueia abuso e não tem SLA (página não lida direto); o poe.ninja não é usado, poe2scout é a fonte única ([pesquisa](research/policies-and-data-sources.md#2-price-sources-poe2scout-and-poeninja)).
- [x] Decidir se a API de trade entra, e sob quais limites: entra opcional, desligada por padrão e isolada atrás de uma interface; uma busca + um fetch por tecla, rate limit pelos headers, sem credenciais nem cookies ([ADR 0002](adr/0002-trade-api-optional.md)).
- [x] Status do registro de apps OAuth na GGG: continua fechado em 29/11/2026 ("We are currently unable to process new applications."); reavaliar depois do 1.0 ([pesquisa](research/policies-and-data-sources.md#3-ggg-oauth-app-registration)).
- [x] Formato de exportação do Path of Building para PoE 2: XML `<PathOfBuilding2>` comprimido com zlib e codificado em base64 URL-safe; árvore em `<Tree><Spec nodes>`, gemas em `<Skills><SkillSet><Skill><Gem>`, itens em `<Items><Item>` (texto no formato próprio do PoB, não o do Ctrl+C) e `<ItemSet><Slot>`. Lido pelo `crates/build`; detalhes, fontes e perguntas em aberto em [`research/pob-poe2-format.md`](research/pob-poe2-format.md). Falta um código real exportado como fixture.
- [x] APIs públicas do poe2scout e poe.ninja para PoE 2: endpoints do poe2scout em `api.poe2scout.com/openapi/v1.json` (realm `poe2`, liga atual Forbidden Rites); poe.ninja em `/poe2/api/economy/...` ([pesquisa](research/policies-and-data-sources.md#2-price-sources-poe2scout-and-poeninja)).
- [x] Formato atual do texto de item (Ctrl+C e Ctrl+Alt+C), coberto por fixtures.
- [ ] Formato do `Client.txt` do PoE 2: o `log_watcher` reconhece `: <nome> (<classe>) is now level N`, `: You have entered <área>.`, `[SCENE] Set Source [<área>]` e `Generating level N area "<id>" with seed S` (cliente em inglês), a partir de ferramentas da comunidade e com fixture sintética. Falta uma captura real (nomes trocados) para confirmar.
- [x] Licença e estado do pyoe2-craftpath: MIT, última versão 0.5.1 (dez/2025), testado no patch 0.4.0, parado na linha publicada; serve de referência de algoritmo, não como dependência. O Craft of Exile não é usado ([ADR 0004](adr/0004-minimal-external-dependencies.md)) ([pesquisa](research/policies-and-data-sources.md#4-crafting-engines-and-mod-weights)).
- [x] Mecânicas de crafting do patch/liga atual: 0.5.5 (Forbidden Rites) sem mudanças de crafting; o 1.0 sai em 11/12/2026 com Reforging. A Fase 4 começou em 30/11/2026 por decisão do Denilson, sobre as mecânicas atuais; o 1.0 entra como dados depois das notas ([pesquisa](research/policies-and-data-sources.md#5-crafting-mechanics-current-patch-for-phase-4), [dados e mecânicas](research/crafting-data.md)).

## 11. Primeiro passo no Claude Code

1. Criar o projeto Tauri com a janela de overlay (transparente, always-on-top, click-through alternável).
2. Registrar uma hotkey global que lê o clipboard.
3. Implementar o `item_parser` com testes a partir de textos reais de itens. *Feito no primeiro PR.*
4. Só então ligar o primeiro cliente de preços.

## Recursos

- Lista de ferramentas e APIs da comunidade: https://poe2db.tw/Tools
- Discord de desenvolvimento de ferramentas (#tooldev-general): https://discord.gg/pathofexile
- Wiki do PoE 2: https://www.poe2wiki.net
