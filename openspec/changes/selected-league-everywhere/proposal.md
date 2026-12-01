## Why

Duas ligas rodam ao mesmo tempo e o Denilson joga nas duas. O poe2scout marca várias como "current" (Forbidden Rites, Runes of Aldur e as HC delas), e com o campo **League** vazio o app pegava a primeira, sem avisar. O pedido dele é uma regra só: todo preço vem da liga selecionada em Settings, sem exceção.

## What Changes

- A lista de ligas (sugestões do campo **League** e liga em branco) junta as `economyLeagues` do poe.ninja (`/poe2/api/data/index-state`, que lista as duas ligas rodando) com a do poe2scout (que pode citar só uma), sem repetir nomes e com as ligas atuais primeiro. Mesmo cliente do poe.ninja (cache de 30 min, pausa de 1 min após falha); sem poe.ninja, só a do poe2scout. Nome digitado fora da lista continua valendo, como foi digitado.
- Liga em branco só vale quando há uma única liga softcore atual (Standard e Hardcore nunca contam); com mais de uma (Runes of Aldur e Forbidden Rites), nada é precificado e o app pede para escolher a liga em Settings (`no_league`), inclusive quando a segunda liga aparece com o app aberto.
- Trocar a liga em Settings descarta o preço do último item checado (usado pelo agente, upgrades e craft) e o resultado mostrado na aba Price.
- O Craft nunca carrega dados de outra liga quando a liga selecionada não está no índice publicado.
- O pricer só entrega um snapshot da liga selecionada, mesmo que um download iniciado antes da troca termine depois.
