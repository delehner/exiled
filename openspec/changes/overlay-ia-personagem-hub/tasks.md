## 0. Base compartilhada (passo 0, um agente, antes do paralelo)

- [x] 0.1 Tokens (`--fs-body`… `--fs-num-xl`, `--gap-*`, `--tap`, `--btn-primary-h`, cores de estado) e primitivas `.x-*` em `src/theme.css`; texto secundário mais claro
- [x] 0.2 Ícones Lucide inline: `src/lib/ui/lucide.ts` + `src/lib/ui/LucideIcon.svelte`; licenças ISC (Lucide) e MIT (Feather) no `NOTICE`; `docs/dependencies.md`
- [x] 0.3 Rotas: `src/lib/routes.ts` (cinco abas, sub-abas de Personagem, sub-telas, `normalize` das rotas antigas, `activeTab`, `telemetryView`) + `src/lib/nav.svelte.ts` (`navigate`, `openTab`, `back`); `src/lib/routes.test.mjs`
- [x] 0.4 Desfazer: `src/lib/undo.svelte.ts` (`offerUndo`, `runUndo`, `dismissUndo`, `holdUndo`, 8 s, um por vez) + `src/lib/ui/UndoToast.svelte`, montado pela casca
- [x] 0.5 Casca em `src/App.svelte`: cabeçalho com "IA" e "Voltar" nas sub-telas, sem engrenagem; barra de cinco abas; faixa do personagem (`src/lib/shell/CharacterStrip.svelte`, `Emblem.svelte`) ligada ao armazenamento de perfis, no lugar da pílula e da linha do log (`CharacterPicker.svelte` removido)
- [x] 0.6 Telas-stub, uma por aba, montando as views atuais: `src/lib/tabs/CharacterTab.svelte` (sub-abas; `BuildPanel` em Resumo/Build/Equip., "Craftar" em Equip., `UpgradesPanel` em Melhorias; só a escolha sem personagem), `PriceTab.svelte` (a view de preço que estava no `App.svelte`), `GuideTab.svelte`, `WealthTab.svelte`, `SettingsTab.svelte`
- [x] 0.7 Chaves `shell.*`, `strip.*`, `undo.*` nos 7 catálogos e um bloco marcado por bloco (A, B, C) no fim de cada catálogo
- [x] 0.8 Preview (`design/preview/main.ts`: `view=character&sub=…`, `undo=1`; mocks por bloco em `design/preview/mock/chunk-*.ts`), `scripts/monkey.mjs` com as cinco abas, as sub-abas e as sub-telas agrupadas por bloco; `npm test` por glob (`scripts/*.test.mjs`, `src/**/*.test.mjs`)

## A. Casca + Personagem

Arquivos do bloco A (só ele edita): `src/App.svelte`, `src/lib/shell/**`, `src/lib/tabs/CharacterTab.svelte`, `src/lib/BuildPanel.svelte`, `BuildChip.svelte`, `BuildCostPanel.svelte`, `BuildEditsList.svelte`, `BuildExportActions.svelte`, `CapturePanel.svelte`, `CharacterChoices.svelte`, `GearCompare.svelte`, `SlotGrid.svelte`, `SlotCompare.svelte`, `StatBullet.svelte`, `StackedBar.svelte`, `stackedBar.ts`, `TreeLive.svelte`, `UpgradesPanel.svelte`, `VendorSearch.svelte`, `FilterPanel.svelte`, `filter.ts`, `TelemetryToggle.svelte`, `UpdateBanner.svelte`, `gear.svelte.ts`, `logCharacter.ts`, `buildLink.ts`, `pickerState.svelte.ts`, `classes.ts`, `sentence.ts` (e os `*.test.mjs` deles), arquivos novos em `src/lib/character/`, `design/preview/main.ts`, `design/preview/mock/fixtures.ts`, `design/preview/mock/chunk-character.ts`, o grupo A do `scripts/monkey.mjs`; nos catálogos, o bloco `char.*` e as chaves existentes `app.*`, `character.*`, `build.*`, `cost.*`, `gear.*`, `edits.*`, `upgrades.*`, `filter.*`, `slotGrid.*`, `compare.*`, `cmp.*`, `vendor.*`, `telemetry.*`, `shell.*`, `strip.*` (exceto as `app.*` do Preço, que são do bloco B).

- [x] A.1 Personagem sem personagem: "Quem é você?" com o personagem do log em destaque ("Jogar com <nome>", emblema 104 px, "no jogo agora"), os perfis em blocos e "Novo"; nada de build de outro personagem
- [x] A.2 "Trocar": ativo marcado "Ativo", escolhido destacado, arquivar com `offerUndo(…, { commit: forget })` (adiado: `forget_character` não tem volta), botão principal "Trocar para <nome>"
- [x] A.3 Resumo: cartão "Próxima melhoria" com "Ver anúncios"; "Equipamento" x/10 com total; grade dos 10 slots no formato do inventário com preço e barra de estado
- [x] A.4 Build e Equip. separados (`open-build` já abre Equip.) (cada pedaço do `BuildPanel` na sua sub-aba); "Craftar" de um slot abre o craft com o alvo do slot
- [x] A.5 Melhorias: lista numerada por ganho por div no orçamento, total, "Craftar o <slot>", busca do vendedor com "Copiar"; filtro de loot como sub-tela
- [x] A.6 "Suas mudanças na build" com desfazer por linha e `offerUndo` em toda remoção ou edição da build e do equipamento
- [x] A.7 Telemetria fora do rodapé: pergunta só na primeira execução (`TelemetryToggle.svelte` é do A; o C só o monta em Ajustes › Privacidade)
- [x] A.8 Preview e monkey das telas novas; textos nos 7 catálogos

## B. Preço + Riqueza

Arquivos do bloco B (só ele edita): `src/lib/tabs/PriceTab.svelte`, `src/lib/tabs/WealthTab.svelte`, `src/lib/ItemHub.svelte`, `KindActions.svelte`, `PriceHero.svelte`, `PricePin.svelte`, `ConfidenceBar.svelte`, `ListingStrip.svelte`, `ListingsList.svelte` (o `CraftPanel` também o usa: manter as props), `TradeFilterEditor.svelte`, `WealthStack.svelte`, `WealthPanel.svelte`, `itemHubStore.svelte.ts`, `listingText.ts`, `searchResult.ts`, `searchError.ts`, `wealthScope.ts` (e os `*.test.mjs` deles), arquivos novos em `src/lib/price/` e `src/lib/wealth/`, `design/preview/mock/chunk-priceWealth.ts`, o grupo B do `scripts/monkey.mjs`; nos catálogos, o bloco `price.*, wealth.*` e as chaves existentes `hub.*`, `quote.*`, `trade.*`, `kind.*`, `pin.*`, `verdict.*`, `wealth.*`, `money.*`, `range.*`, `bar.*`, e as chaves do Preço que ainda moram em `app.*` (`app.price.*`, `app.item.*`, `app.askPrompt`, `app.askAssistant`, `app.compareTo`, `app.compareToMy`, `app.itemActions`).

- [x] B.1 Resultado: nome, base, iLvl; preço em destaque (56 px) com faixa e confiança; liga numa linha
- [x] B.2 Veredito "Melhor que <slot> +ganho" (ou pior/igual) para a build ativa, com o porquê
- [x] B.3 Botão principal "Ver anúncios · N"; ações rotuladas Filtros, Craftar, "Usar no <slot>"; mod fora da busca com "incluir"
- [x] B.4 Preço vazio: "Mouse no item + F2" e os itens recentes, que reabrem o resultado guardado sem nova busca; num resultado reaberto, as ações que leem `last_check` ficam desabilitadas (ver design.md)
- [x] B.5 Riqueza: escopo rotulado (Liga / <personagem>, sem personagem só Liga), unidade rotulada, total com variação de 7 dias, gráfico, só as moedas que ele tem + "Adicionar moeda", tudo numa unidade, botão principal "Contar moedas"
- [x] B.6 `offerUndo` ao remover moeda ou contagem
- [x] B.7 Preview e monkey das telas novas; textos nos 7 catálogos

## C. Guia + Ajustes

Arquivos do bloco C (só ele edita): `src/lib/tabs/GuideTab.svelte`, `src/lib/tabs/SettingsTab.svelte`, `src/lib/GuidePanel.svelte`, `CampaignStep.svelte`, `activeGuide.ts` (a janela do guia, `GuidePill`, também o usa: manter a API), `SettingsPanel.svelte` (dividido em `src/lib/settings/General.svelte`, `Hotkeys.svelte`, `InGame.svelte`, `Privacy.svelte`, `Assistant.svelte`, `About.svelte`), `HotkeyField.svelte`, `InventoryKeyField.svelte`, `inventoryKey.ts`, `AssistantSettings.svelte`, `TelemetryTerms.svelte`, `Setting.svelte`, `UpdateCheck.svelte`, `leagues.ts` (e os `*.test.mjs` deles), arquivos novos em `src/lib/guide/` e `src/lib/settings/`, `design/preview/mock/chunk-guideSettings.ts`, `design/preview/mock/activeGuide.ts`, o grupo C do `scripts/monkey.mjs`; nos catálogos, o bloco `guide.*, settings.*` e as chaves existentes `guide.*`, `activeGuide.*`, `settings.*`, `hotkey.*`, `assistant.*`, `terms.*`, `update.*`.

- [x] C.1 Guia: Campanha / Níveis da build (abre em Níveis quando a campanha acabou); atos com anel de progresso e "N feitas"
- [x] C.2 Cartão "Você está aqui" com linhas inteiras clicáveis (marcar e desmarcar), botão principal "Zona concluída", as 3 próximas zonas, concluídas recolhidas
- [x] C.3 "Recomeçar o guia" com `offerUndo(…, { commit })` (adiado); os (i) trocados por texto curto
- [x] C.4 Ajustes: grade 3×2 de seções com ícone e rótulo (Geral, Atalhos, No jogo, Privacidade, IA, Sobre) ligada a `route.section`
- [x] C.5 Geral com Liga primeiro; Atalhos com o que cada um faz e a tecla, grupo "Com F2"; "Restaurar padrões" por seção
- [x] C.6 Privacidade junta a telemetria e os "envia dados"; "Tudo salva na hora"
- [x] C.7 Preview e monkey das telas novas; textos nos 7 catálogos
- [x] C.8 Desfazer do guia preso ao personagem da ação (`src/lib/guide/undoBinding.ts`); Níveis da build sem personagem mostra só a escolha

## G. Varredura v2: todas as telas

A exigência "as telas redesenhadas" (spec delta `overlay-shell`, "Escala tipográfica e controles" e "Ícones de interface") passa a cobrir as telas que ficaram de fora de A, B e C: Craft, os filtros, anúncios e pinos do Preço, o filtro de loot, o resto de Personagem, Guia e Ajustes, a IA e as janelas do jogo. Auditoria e plano: 71 telas, 29 no padrão, 29 parciais, 13 fora. G.0 vem antes; G.1, G.2 e G.3 correm em paralelo sem dividir arquivo.

Arquivos de cada bloco (só ele edita):

- G.0: `src/lib/ui/Chip.svelte`, `IconAction.svelte`, `ConfirmAction.svelte`, `Row.svelte`, `EmptyState.svelte`, `Section.svelte`, `NumberField.svelte`, `lucide.ts`; `src/lib/Hint.svelte`, `InfoTip.svelte`, `InfoPanel.svelte`, `BigNumber.svelte`, `UnitSelect.svelte`, `Money.svelte`; os arquivos e marcadores de G.1–G.3 abaixo (vazios).
- G.1 (Craft): `CraftPanel`, `CraftPlanView`, `CraftFlow`, `CraftCompare`, `CraftCostChart`, `CraftEffects`, `CraftGroupEditor`, `CraftCustom`, `CraftSources`, `CraftIcon`, `RangeBar` (`.svelte`), `craft*.ts` e testes, `design/preview/mock/sweep-craft.ts`, o grupo `sweep 1` do `scripts/monkey.mjs`, o bloco `sweep 1` dos catálogos e as chaves `craft.*`. Usa `ListingsList` sem mudar as props.
- G.2 (Preço por dentro, filtro de loot, janelas do jogo): `TradeFilterEditor`, `ListingsList` (props mantidas), `ListingStrip`, `KindActions`, `PricePin`, `FilterPanel`, `Hud`, `GuidePill` (`.svelte`), `hud.ts` e testes, `design/preview/mock/sweep-price.ts`, o grupo `sweep 2`, o bloco `sweep 2` e as chaves `trade.*`, `quote.*`, `kind.*`, `pin.*`, `filter.*`, `hud.*`.
- G.3 (Personagem, Guia, Ajustes e IA): `BuildCostPanel`, `CapturePanel`, `GearCompare`, `BuildPanel`, `TreeLive`, `UpgradesPanel`, `VendorSearch`, `SlotCompare`, `StatBullet`, `UpdateBanner`, `TelemetryToggle`, `TelemetryTerms`, `settings/Privacy`, `settings/Assistant`, `AssistantSettings`, `AgentPanel`, `GuidePanel`, `tabs/GuideTab` (`.svelte`) e testes, `design/preview/mock/sweep-rest.ts`, o grupo `sweep 3`, o bloco `sweep 3` e as chaves `cost.*`, `gear.*`, `compare.*`, `cmp.*`, `vendor.*`, `upgrades.*`, `telemetry.*`, `terms.*`, `update.*`, `assistant.*`, `agent.*`, `guide.*`.

Ninguém de G mexe em Rust, `src-tauri/`, `crates/`, `theme.css` (só G.0), `App.svelte`, `ItemHub.svelte`, `nav.svelte.ts` ou `routes.ts`.

- [x] G.0 Primitivas compartilhadas no padrão v2: `Chip` com o visual de `.x-badge` (arredondado, sem caixa alta, tons good/amber/red/gold, ícone Lucide no lugar do glifo); `IconAction`, `ConfirmAction`, `Row` e `EmptyState` com `LucideIcon` (os nomes antigos mapeados) e alvo de toque `--chip-h`; `Hint`, `InfoTip`, `InfoPanel`, `BigNumber`, `UnitSelect`, `NumberField` e `Section` nos tokens novos; ícones Lucide que G.1–G.3 vão usar; um mock, um grupo do monkey e um bloco por catálogo para cada bloco; as 29 telas já no padrão sem piora
- [x] G.1 Craft no padrão v2 (escolher, alvo e plano, item personalizado, espaço da build, moedas, grupo de mods): origens e espaços da build em tiles, cabeçalho com nome e badges, mods do alvo em linhas com toggle, "Ajustes do plano" recolhido com um único "Planejar" de 52 px, comprar ou craftar em dois tiles com número grande, planos em cards recolhidos e passos do fluxo fechados até o clique; textos em inglês que sobravam traduzidos
- [x] G.2 Filtros e anúncios do Preço, gema e pilha, filtro de loot no padrão v2; janelas do jogo alinhadas nos ícones e tokens (tamanho conforme a decisão do Denilson: compactas, texto de 13–14 px, sem janela maior): filtros da busca sem rolagem lateral em 520 px (um mod por linha com chave e mín./máx. embaixo, raridade e corrompido em `.x-seg`, um `.x-btn` "Buscar de novo", "Restaurar" como `.x-chip`); anúncios no visual de Recentes (preço grande, status e compra instantânea em `.x-badge`, um `.x-chip` por anúncio, dois mods e "+N mais"); gema, pino de preço e filtro de loot com `Row` + `Toggle`, `.x-seg` e um só `.x-btn` "Salvar filtro"; mini HUD, ícones do inventário, toasts (`--toast-bg` e ícone), calibração e janela do guia com ícones Lucide no lugar dos glifos
- [x] G.3 Equip. (custo, captura, comparar), habilidades da build, Melhorias (Como, Vendedor), banner de atualização, telemetria e termos, IA (Ajustes e assistente), Guia (sem personagem, Níveis) no padrão v2: total do custo como o de Riqueza (`--fs-num-xl`), tiers em `.x-seg`, legenda em badges e um só botão primário (só antes do primeiro preço; "Precificar de novo" e "Capturar de novo" viram chips); captura com controles de passo em chips de 44 px com rótulo; comparar em cartões com ícone do slot e badges; habilidades em chips; "Como" e Vendedor com chips, `.x-seg` e linhas com interruptor; banner como linha de cartão; telemetria, termos (uma linha por tipo, texto completo em "Ler os termos") e IA no padrão das linhas de Privacidade; o assistente sem chave mostra um estado vazio que leva a Ajustes › IA; o aviso sem personagem do Guia num cartão; "Equipamento para o nível" com ícone do slot, barra e ações com rótulo

## Fecho (depois de A, B, C e G)

- [ ] F.1 Capturas do preview das cinco abas nos 7 idiomas e em `?locale=pseudo` a 480 px
- [ ] F.2 Atualizar `CLAUDE.md` (Layout: faixa, abas, parâmetros do preview) e `docs/install.md` (abas e a pílula antiga)
- [ ] F.3 Arquivar a change (`openspec archive`), atualizando `openspec/specs/overlay-shell/spec.md`
