## Why

A auditoria de UX do overlay (dezembro de 2026) achou sete abas mais a engrenagem, quatro delas sobre o mesmo assunto (o equipamento do personagem: Build, Melhorias, Craft e Guia), a identidade do personagem contraditória ("Fenrir Nível 87" no chip e "NÍVEL ?" na linha do log, build de outro personagem aparecendo), ações só com ícone, remoções sem desfazer e texto pequeno demais (13 px) para ler durante o jogo. O Denilson aprovou os mockups v2 do redesenho ("v2 is much better, approve it and we'll adjust bit by bit"); pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- **Cinco abas** no lugar de sete mais a engrenagem: **Personagem** (sub-abas Resumo, Build, Equip. e Melhorias), **Preço**, **Guia**, **Riqueza** e **Ajustes**. O Craft deixa de ser aba: vira uma ação ("Craftar") de Equip., de Melhorias e do Preço, e abre como sub-tela com "Voltar". O filtro de loot continua sub-tela de Melhorias.
- **Assistente no cabeçalho**: o botão "IA" abre o assistente como sub-tela; a aba Assistente some. O botão de engrenagem some (Ajustes é aba).
- **Faixa do personagem** fixa sob o cabeçalho, em toda aba: emblema com anel de nível, nome, chip da ascendência, chip da liga e "Trocar". Sem personagem ativo, a faixa fica cor de brasa ("Sem personagem") com "Escolher". Ela substitui a pílula "Trocar personagem" e a linha de status do log (nível, classe, zona, nome); problemas do log (arquivo não achado, erro) continuam avisados logo abaixo dela.
- **Desfazer**: toda remoção ou edição do jogador mostra um aviso "<o que aconteceu> [Desfazer]" por 8 s, um por vez, no rodapé do painel.
- **Escala tipográfica** nova: corpo ≥ 16 px, secundário ≥ 14 px (raro), números-chave de 28 a 56 px; um botão principal por tela, com ≥ 44 px de altura; pouco texto, estado por ícone, cor e badge; linguagem escura e dourada.
- **Ícones** Lucide (ISC, alguns derivados do Feather, MIT) copiados como SVG para `src/lib/ui/lucide.ts`, sem pacote npm novo; atribuição no `NOTICE`. Nenhuma arte da GGG.
- **Telas por aba** redesenhadas conforme os mockups v2 (ver `design.md`): Personagem (escolha explícita do personagem, próxima melhoria, equipamento, mudanças na build com desfazer), Preço (veredito "Melhor que o seu <slot>", 4 ações rotuladas, vazio com F2 e itens recentes), Guia ("Você está aqui" com linhas clicáveis, Campanha / Níveis da build), Riqueza (escopo e unidade rotulados, só as moedas que o jogador tem) e Ajustes (navegação lateral rotulada, Liga em primeiro).
- **Isolamento por personagem**: build, equipamento, melhorias, guia e riqueza por personagem só aparecem com um personagem ativo; sem ele, a tela de escolha, nunca dados de outro personagem.
- As rotas antigas (`build`, `upgrades`) continuam aceitas e caem no lugar delas dentro de Personagem, para os eventos do Rust (`open-build`, `open-guide`, `open-settings`) e os painéis atuais seguirem funcionando. A telemetria de uso mantém os nomes de view que já conhece (`AppView`).

Implementação em quatro passos: o passo 0 (esta base: contratos, casca, faixa, desfazer, tokens, ícones, rotas, chaves de i18n e telas-stub que montam as views atuais) e três blocos em paralelo, A (Casca + Personagem), B (Preço + Riqueza) e C (Guia + Ajustes), listados em `tasks.md`.

## Capabilities

### Modified Capabilities

- `overlay-shell`: as rotas da UI passam a ser cinco abas, sub-abas de Personagem e sub-telas; novos requisitos de faixa do personagem, assistente no cabeçalho, desfazer, escala tipográfica, ícones, telas por aba e isolamento por personagem.

## Impact

- UI: `src/App.svelte`, `src/lib/nav.svelte.ts` + `src/lib/routes.ts`, `src/theme.css` (tokens e primitivas `x-*`), novos `src/lib/shell/` (faixa, emblema), `src/lib/tabs/` (uma tela por aba), `src/lib/ui/LucideIcon.svelte` + `lucide.ts`, `src/lib/ui/UndoToast.svelte` + `src/lib/undo.svelte.ts`, os painéis de cada aba nos blocos A, B e C, os 7 catálogos de i18n, `design/preview/main.ts`, `scripts/monkey.mjs`.
- Sem mudança no Rust nem nos comandos; sem dependência nova (os ícones são arquivos do app, como a fonte Cinzel; `docs/dependencies.md` registra). `NOTICE` ganha a licença do Lucide e do Feather e passa a ir no instalador (`bundle.resources` do `tauri.conf.json`), já que o minificador tira o comentário de licença do bundle.
- Inegociáveis intactos: navegar nunca dispara ação de servidor; o "Desfazer" só desfaz no app; o rodapé de não afiliação continua em toda tela; nenhuma arte da GGG.
