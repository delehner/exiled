## Context

Redesenho do overlay aprovado pelo Denilson sobre os mockups v2 (dez/2026). A auditoria (dez/2026) e os mockups ficam fora do repositório, na máquina dele (`~/.cache/exiled-ux/report.md`, `proposed-v2/*.png`, HTML em `mockups-v2/`); este documento guarda o que o código precisa: a arquitetura de informação, os tokens, os contratos compartilhados e o que cada tela mostra. A arquitetura de informação é a do relatório; o v2 muda o visual (texto maior, menos palavras, estado por ícone).

A implementação é feita em quatro passos para três agentes trabalharem em paralelo sem conflito de merge: o **passo 0** cria os contratos e telas-stub que montam as views atuais (o app continua funcionando, nada regride) e os **blocos A, B e C** preenchem cada um as suas telas, só nos arquivos deles.

## Goals / Non-Goals

**Goals**

- Cinco abas, faixa do personagem, "IA" no cabeçalho, desfazer, escala tipográfica e ícones como contrato único para todas as telas.
- Cada bloco dono de um conjunto fechado de arquivos e de um namespace de i18n.
- Nenhum comportamento perdido: escolha do personagem (estado neutro), guia interativo, preço, riqueza, craft, assistente e filtro seguem acessíveis em toda etapa.

**Non-Goals**

- Mudar o Rust, os comandos ou os eventos (só a UI muda).
- Mudar os inegociáveis (um Ctrl+C por aperto, navegar sem ação de servidor, rodapé de não afiliação).
- Arte da GGG (ícones de item e moeda seguem vindo do backend como hoje, em `GameIcon`; os ícones de interface são Lucide).
- Mudar por dentro o Craft (`CraftPanel`, `CraftSources`) e o assistente (`AgentPanel`): só o ponto de entrada muda.

## Decisions

### Arquitetura de informação

```
┌ cabeçalho: [logo | Voltar] EXILED  (dica F3)  [IA]  [×]
├ faixa: (emblema+anel nível) Nome  [Ascendência] [Liga]      [Trocar]
├ abas: Personagem · Preço · Guia · Riqueza · Ajustes   (ícone 24 px + rótulo 14 px)
├ conteúdo (rola)
│   avisos globais (atalho ocupado, atualização, Copy the item, captura em andamento)
│   tela da aba (src/lib/tabs/<Aba>Tab.svelte) ou sub-tela (craft, IA, filtro)
│   rodapé de não afiliação
└ aviso de desfazer (absoluto, rodapé do painel)
```

- Rotas (`src/lib/routes.ts`, estado em `src/lib/nav.svelte.ts`): `{ view: "character", tab?: "summary"|"build"|"gear"|"upgrades", slot?, compare? }`, `{ view: "price" }`, `{ view: "guide", stepId? }`, `{ view: "wealth" }`, `{ view: "settings", section?: "general"|"hotkeys"|"ingame"|"privacy"|"assistant"|"about" }` e as sub-telas `{ view: "craft", target? }`, `{ view: "agent", prompt? }`, `{ view: "filter" }`.
- `navigate()` aceita ainda `{ view: "build" }` e `{ view: "upgrades", slot?, compare? }` (`LegacyRoute`) e os converte (`normalize`); assim os painéis atuais e os eventos do Rust não mudam.
- A aba acesa (`activeTab`) de uma sub-tela é a da última rota de aba no histórico (craft vindo do Preço acende Preço); sem histórico, craft e filtro acendem Personagem e a IA acende Preço.
- "Voltar" aparece no lugar do logo só em sub-telas. Um novo F2 continua mostrando Preço e limpando o histórico.
- Telemetria de uso: `telemetryView(route)` mantém os nomes de `AppView` (Personagem → `build`, Melhorias → `upgrades`), sem mudar o Rust nem a allowlist de eventos.

### Tokens (em `src/theme.css`, `:root`, em rem para escalar com "Tamanho do texto")

| Token | Valor | Uso |
|---|---|---|
| `--fs-body` | 1rem (16 px) | todo texto corrido, rótulos, campos |
| `--fs-secondary` | 0.875rem (14 px) | a linha secundária rara, rótulos das abas |
| `--fs-label` | 1.0625rem (17 px) | rótulo de linha, texto do aviso |
| `--fs-heading` | 1.25rem (20 px) | título de cartão, nome do personagem |
| `--fs-title` | 1.375rem (22 px) | o título da tela |
| `--fs-num-sm` / `--fs-num` / `--fs-num-lg` / `--fs-num-xl` | 28 / 34 / 40 / 56 px | números-chave |
| `--gap-1`…`--gap-5` | 4 / 8 / 12 / 16 / 24 px | espaçamento |
| `--screen-pad` | 14 px | margem do conteúdo |
| `--tap` | 44 px | altura mínima de controle que importa |
| `--btn-primary-h` | 52 px | o botão principal da tela |
| `--chip-h`, `--badge-h` | 36 / 28 px | chips e badges |
| `--header-h`, `--tabbar-h` | 50 / 62 px | casca |
| `--good`, `--amber`, `--red` (+ `-bg`), `--gold-bg`, `--toast-bg` | | estado por cor |

O texto secundário ficou mais claro (`--text`, `--text-2`, `--text-muted`), como nos mockups. Os tokens antigos (`--fs-xs`… `--ui-*`) continuam, para as telas ainda não redesenhadas.

Primitivas (`@layer base`, prefixo `x-`, nunca colidem com as classes antigas): `.x-btn` (o botão principal, 52 px, dourado), `.x-chip` (ação secundária em pílula, 36 px; 44 px quando é o alvo principal de toque), `.x-badge` (+ `.good` `.amber` `.red` `.gold`), `.x-card` (+ `.hot`), `.x-cap` (sobretítulo em caixa alta), `.x-title`, `.x-num`, `.x-hero`, `.x-sec`, `.x-good` `.x-amber` `.x-red`, `.x-seg` (controle segmentado; o ligado leva `aria-current="page"` ou `aria-pressed="true"`), `.x-tile` (+ `.empty`), `.x-row`, `.x-between`.

### Ícones

`src/lib/ui/LucideIcon.svelte` (`name`, `size` = 20, `stroke` = 2, `label?`) desenha o SVG de `src/lib/ui/lucide.ts` (cópia da marcação de lucide-static 1.90.0, ~60 ícones). Ícone novo: copiar os filhos do `<svg>` da mesma versão para o mapa; nunca um pacote npm. O `src/lib/Icon.svelte` antigo continua para as telas ainda não redesenhadas. Mapa de slots dos mockups: arma `bow-arrow`, segunda mão `shield`, elmo `crown`, corpo `shirt`, amuleto `gem`, anéis `circle-dot`, luvas `hand`, cinto `minus`, botas `footprints`.

### Desfazer

`src/lib/undo.svelte.ts`: `offerUndo(message, undo, { icon?, ms?, commit? })` mostra "<message> [Desfazer]" por `UNDO_MS` (8 s). Em geral a ação já foi feita antes da oferta e `undo` a reverte (pode ser assíncrona; falha vai para o console e o aviso fecha). Quando o backend não sabe reverter (esquecer um perfil apaga o equipamento dele em `forget_character`; recomeçar o guia), a tela não faz a ação: passa-a como `commit`, que roda uma vez quando o aviso expira, é fechado ou é substituído, e nunca depois de "Desfazer" (aí `undo` só restaura a tela). Assim o desfazer não precisa de comando novo no Rust. Um aviso por vez: uma oferta nova substitui a anterior (que é concluída). `runUndo()`, `dismissUndo(id?)`, `holdUndo(bool, "pointer"|"focus")` (pausa enquanto o ponteiro ou o foco estão no aviso), estado em `undoState`. `src/lib/ui/UndoToast.svelte` é montado uma vez pela casca.

### Faixa do personagem

`src/lib/shell/CharacterStrip.svelte` lê o armazenamento de perfis (`gear.info`, `activeProfile`), recebe `logStatus` e usa o mesmo `CharacterChoices` da pílula antiga (`picker.open`). `src/lib/shell/Emblem.svelte`: monograma (duas letras da ascendência, senão do nome; `monogram()`), anel = nível/100, nível num badge; tom brasa sem personagem.

### Telas por aba (mockups v2)

- **Personagem, sem personagem**: "Quem é você?"; o personagem visto no log num cartão grande (emblema 104 px, nome, ascendência, liga, "no jogo agora") com o botão principal "Jogar com <nome>"; os outros perfis em blocos (emblema, nome) e "Novo".
- **Trocar**: o ativo marcado "Ativo"; o escolhido destacado; arquivar com o ícone de arquivo e o aviso "Arquivado [Desfazer]"; botão principal "Trocar para <nome>".
- **Personagem › Resumo**: cartão "Próxima melhoria" (ícone do slot, nome do slot, badge comprar/craftar, ganho em verde 34 px, custo com orbe) com o botão principal "Ver anúncios"; "Equipamento" com x/10 e o total; grade dos 10 slots no formato do inventário (preço em cada um, barra de cor do estado, vazios tracejados com "+").
- **Personagem › Melhorias**: orçamento ("até 2 div", "cabe 82%"), lista numerada por ganho por div (slot, comprar/craftar, ganho, custo), o total e o que cabe, "Craftar o <slot>" e "Busca do vendedor".
- **Preço › resultado**: nome, base, iLvl; o preço em destaque (56 px) com a faixa (mín, mediana, máx) e a confiança; veredito "Melhor que <slot> +0,4"; botão principal "Ver anúncios · N"; ações rotuladas Filtros, Craftar, Usar no <slot>.
- **Preço › vazio**: "Mouse no item + F2" com o desenho da tecla; "Recentes" (nome, preço), um clique reabre.
- **Guia**: atos com anel de progresso, "N feitas"; cartão "Você está aqui" com linhas clicáveis (chefe, waypoint, passiva); as próximas 3 zonas (WP, opcional); botão principal "Zona concluída".
- **Riqueza**: escopo "Liga / <personagem>"; total 40 px com variação de 7 dias; gráfico; só as moedas que ele tem e o equipamento, na mesma unidade; botão principal "Contar moedas".
- **Ajustes**: grade 3×2 de seções no topo, com ícone e rótulo (Geral, Atalhos, No jogo, Privacidade, IA, Sobre), como no mockup; Geral com Liga primeiro, Idioma, Moeda, Texto, Abrir com o Windows, Log do jogo; Atalhos com cada atalho e a tecla, e o grupo "Com F2" (Abrir anúncios, Somar na Riqueza).

### Divisão em blocos

- **A · Casca + Personagem**: dona de `App.svelte`, `src/lib/shell/`, `CharacterTab.svelte` e dos painéis de personagem; a telemetria sai do rodapé (só a primeira execução e Ajustes › Privacidade).
- **B · Preço + Riqueza**: `PriceTab.svelte`, `WealthTab.svelte` e os painéis deles.
- **C · Guia + Ajustes**: `GuideTab.svelte`, `SettingsTab.svelte` e os painéis deles.

A lista exata de arquivos de cada bloco está em `tasks.md`. Contratos compartilhados (tokens e primitivas do `theme.css`, `LucideIcon`/`lucide.ts`, `undo.svelte.ts`/`UndoToast`, `routes.ts`/`nav.svelte.ts`, a faixa) só mudam por acréscimo; quem precisar mudar um contrato faz isso numa change à parte, depois dos três blocos. Ícone novo em `lucide.ts` é acréscimo (uma linha em ordem alfabética). Chaves de i18n: cada bloco escreve só no seu bloco marcado no fim de cada catálogo (`// ── char.* (chunk A…`, `price.*, wealth.*` (B), `guide.*, settings.*` (C)) e nas chaves existentes do seu namespace.

### Decisões para os blocos

- **Itens recentes do Preço (B.4):** o Rust guarda um só `last_check`. Um resultado reaberto da lista de recentes mostra o preço guardado; as ações que leem `last_check` (Craftar, Comparar, "Usar no <slot>", perguntar à IA) ficam desabilitadas nele, com a dica "aperte F2 de novo no item". Um comando para trocar o `last_check` fica para uma change à parte.
- **Voltar:** só as sub-telas têm "Voltar". "Comparar com o meu <slot>" no Preço abre Personagem › Melhorias, que é aba: o jogador volta pela aba Preço (o resultado continua lá). Aceito pelo design aprovado.
- **`open-build`** (clique num ícone de slot do inventário) abre Personagem › Equip.
- **Telemetria:** o arquivo `TelemetryToggle.svelte` é do bloco A (tira do rodapé, pergunta só na primeira execução); o bloco C só o monta em Ajustes › Privacidade, sem editá-lo.
- **Docs** (`CLAUDE.md` Layout, `docs/install.md`): atualizados no fecho (F.3), não nos blocos.
- **Status do log:** a faixa mostra nível, classe e zona (com o nível de área na dica) do perfil ativo; delta em `specs/game-log`.

## Risks / Trade-offs

- Três telas da aba Personagem montam o mesmo `BuildPanel` no passo 0 (uma instância só, mantida entre Resumo, Build e Equip.). → O bloco A separa os pedaços.
- `{@html}` no `LucideIcon` desenha marcação fixa do próprio repositório, nunca texto de fora. → O mapa é `as const` e só aceita nomes conhecidos.
- Texto maior em 520 px aperta rótulos traduzidos (abas em ru, es). → Rótulos curtos, reticências com o texto completo no `title`, e o monkey com `?locale=pseudo` e larguras de 360 a 920 px.
