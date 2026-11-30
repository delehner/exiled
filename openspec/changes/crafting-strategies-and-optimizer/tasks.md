## 1. Operações como dados

- [x] 1.1 Omens como modificadores (`only_affix`, `set_count`, remover o de menor nível ou só de um tipo, `fill_first`, `require_tag`, `reroll_choices`) em `src/data.rs`
- [x] 1.2 Desecration, fracturing, foresight (Hinekora's Lock) e limites de crafted/desecrated
- [x] 1.3 Métodos com ilvl máximo e tags exigidas (bones)
- [x] 1.4 Alloys como métodos de remover um mod e adicionar um garantido (template junto com Perfect Essence)

## 2. Biblioteca de estratégias

- [x] 2.1 Templates achados pelo efeito, não pelo nome (`src/strategies/mod.rs`): transmute/regal/exalt com e sem omens, essence spam, essence + exalt com omens, essência em dois estágios, alchemy/annul/exalt, chaos spam/whittling/erasure, Perfect Essence e alloys, annul/re-exalt com omen, exalts de tier alto, finalizar com desecration, fracture e construir, slams com Hinekora's Lock, comprar base parcial e terminar
- [x] 2.2 Notas de modelagem por template e itens pulados com motivo

## 3. Otimizador e MDP

- [x] 3.1 `Engine::optimize` com orçamento, moedas disponíveis, bases parciais, top N, simulação com semente e orçamento de tempo (`src/strategies/optimize.rs`)
- [x] 3.2 Solver de MDP com iteração de valor e ponto fixo do valor de recomeço (`src/mdp.rs`, `src/strategies/policy.rs`)
- [x] 3.3 Política em itens concretos e, acima de `policy_max_states`, no MDP lumped de `Engine::mdp` (só com os métodos que o modelo lumped segue)
- [x] 3.4 Limites de 1 crafted e 1 desecrated e caps por classe (joias 2+2) aplicados pelo motor a partir de `Dataset.limits`, `ItemClass.rarities` e `ModDef.kind` (o importador, change `crafting-data-importer`, precisa preenchê-los)

## 4. Fechamento

- [x] 4.1 Resolver o merge com o motor revisado do PR #70: operações novas como variantes à parte (`AddSpecial`, `RemoveSpecial`, `Fracture`, `Foresee`), que o modelo lumped recusa (`TooLarge` → itens concretos ou simulação)
- [x] 4.2 Verificações (`cargo fmt`, `clippy`, `test`) e PR em draft
- [x] 4.3 Correções da revisão do PR #75: limite de instruções ao desenrolar `repeat`, alvo inalcançável no MDP sem custo finito enorme, ações grátis e convergência, tiers por base nos templates, salvamento validado, contagens limitadas a 16 e sorteio simples sem alvo
- [ ] 4.4 Arquivar esta change
