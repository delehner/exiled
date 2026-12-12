## 1. Política

- [x] 1.1 `mdp`: simulação por tentativas (árvore de ações e resultados, custo total por contagem geométrica de falhas), `Solution` com p10/p50/p90, 19 percentis e a árvore
- [x] 1.2 `flow::policy`: caminho que mais leva ao alvo, ramos por resultado, ramos raros em "outros casos", limite de passos
- [x] 1.3 `optimize`: política com fluxo, percentis, chance por tentativa e aviso de aproximado; simulação dentro do orçamento de tempo
- [x] 1.4 Testes: custos dos passos somam a média da política; ramos raros; percentis; tempo do planejador na crossbow real

## 2. Tela

- [x] 2.1 Fluxo da política no diagrama (rótulo do resultado e da chance em cada ramo, "outros casos")
- [x] 2.2 Planos muito mais caros atrás de um botão; preço não incluído dito uma vez; risco desconhecido oculto
- [x] 2.3 Aviso de dados antigos com a data (`DataOrigin::Stale.since`), detalhe técnico só no log
- [x] 2.4 Textos nos 7 catálogos; mock do preview com a política como melhor plano

## 3. Verificação

- [x] 3.1 `cargo fmt`, clippy (Linux e Windows), `cargo test --workspace --exclude exiled`, `npm run check && npm run build && npm test`, `openspec validate --all --strict`
- [x] 3.2 Capturas em pt-BR em tamanho normal
