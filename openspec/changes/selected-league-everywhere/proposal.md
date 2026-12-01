## Why

Duas ligas rodam ao mesmo tempo e o Denilson joga nas duas. O poe2scout marca várias como "current" (Forbidden Rites, Runes of Aldur e as HC delas), e com o campo **League** vazio o app pegava a primeira, sem avisar. O pedido dele é uma regra só: todo preço vem da liga selecionada em Settings, sem exceção.

## What Changes

- Liga em branco só vale quando o poe2scout aponta uma única liga softcore atual; com mais de uma, nada é precificado e o app pede para escolher a liga em Settings (`no_league`).
- Trocar a liga em Settings descarta o preço do último item checado (usado pelo agente, upgrades e craft) e o resultado mostrado na aba Price.
- O Craft nunca carrega dados de outra liga quando a liga selecionada não está no índice publicado.
- O pricer só entrega um snapshot da liga selecionada, mesmo que um download iniciado antes da troca termine depois.
