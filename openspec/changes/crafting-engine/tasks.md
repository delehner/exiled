## 1. Modelo de dados

- [x] 1.1 `Dataset` JSON com `schema_version` 1, validado por `Engine::new` com mensagem de erro (`src/data.rs`)
- [x] 1.2 Efeitos genéricos `set_rarity`, `add_random`, `remove_random`, `reroll_values`, `add_guaranteed`
- [x] 1.3 Tiers re-ranqueados por base

## 2. Motor

- [x] 2.1 Pool elegível (ilvl, afixo livre, exclusividade de grupo, pesos por tag) e `step`/`step_all` exatos
- [x] 2.2 Limite de 100 mil resultados por passo, com fallback para 10 mil sorteios com semente
- [x] 2.3 Estados agrupados relativos ao alvo para pools reais (`src/lumped.rs`) e `Engine::mdp`

## 3. Estratégias, avaliação e guia

- [x] 3.1 Árvore de estratégia serializável e as três estratégias prontas (`src/strategy.rs`)
- [x] 3.2 Avaliação exata com orçamento de estados e profundidade; Monte Carlo com SplitMix64 próprio, orçamento de passos/tempo e cancelamento
- [x] 3.3 Guia gerado da árvore (`src/guide.rs`)

## 4. Pesos e inferência

- [x] 4.1 Pesos dos dados, uniformes, `weights.json` e posterior de Dirichlet, com `Confidence` (`src/weights.rs`)
- [x] 4.2 `Engine::infer` com verossimilhança e posterior (`src/infer.rs`)

## 5. Fechamento

- [x] 5.1 Testes com dados sintéticos e pool gerado de 2.600 mods (`tests/review.rs`)
- [ ] 5.2 Revisão final e merge do PR #70
- [ ] 5.3 Arquivar esta change e mover a spec para `openspec/specs/crafting-engine/`
