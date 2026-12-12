## Why

Duas ligas rodam ao mesmo tempo e o Denilson joga nas duas. O poe2scout marca várias como "current" (Forbidden Rites, Runes of Aldur e as HC delas), e com o campo **League** vazio o app pegava a primeira, sem avisar. O pedido dele é uma regra só: todo preço vem da liga selecionada em Settings, sem exceção.

## What Changes

- A lista de ligas (seletor do campo **League** e liga em branco) vem primeiro do site de trade (`/api/trade2/data/leagues`, realm `poe2`, só com o trade ligado, pelo cliente e limitador do trade), com as `economyLeagues` do poe.ninja e as ligas atuais do poe2scout como reserva, sem repetir nomes. Ordem: desafio softcore, desafio HC, Standard e Hardcore; sem ligas passadas, SSF nem privadas. Pedida quando o jogo abre (salvo se uma busca rodou nos últimos 5 min), a cada 30 min com o jogo aberto e ao abrir Settings com mais de 5 min (nada pelo timer com o jogo fechado); a falha do pedido ao trade bloqueia só a lista de ligas, nunca a de stats; a última lista boa fica em `leagues.json` para início offline. Uma linha de log por fonte (contagem ou falha).
- O campo **League** vira um seletor com a lista inteira (antes um `<input list>` com `<datalist>`, que o WebView2 filtra pelo valor digitado: com "Runes of Aldur" selecionada, só apareciam "Runes of Aldur" e "HC Runes of Aldur"), mais "Outra…" para digitar qualquer nome, que continua valendo como foi digitado.
- Liga em branco só vale quando há uma única liga softcore atual (Standard e Hardcore nunca contam); com mais de uma (Runes of Aldur e Forbidden Rites), nada é precificado e o app pede para escolher a liga em Settings (`no_league`), inclusive quando a segunda liga aparece com o app aberto.
- Trocar a liga em Settings descarta o preço do último item checado (usado pelo agente, upgrades e craft) e o resultado mostrado na aba Price.
- O Craft nunca carrega dados de outra liga quando a liga selecionada não está no índice publicado.
- O pricer só entrega um snapshot da liga selecionada, mesmo que um download iniciado antes da troca termine depois.

## Liga encerrada (2026-12-11, pedido do Denilson)

No dia do 1.0 o Settings do Denilson ainda tinha uma liga do Early Access salva; o site de trade responde 400 "Invalid query" a uma busca numa liga que não roda, e o app mostrava só isso. Decisão dele (conta como aprovada, ADR 0008): "por padrão, sempre selecionar a liga atual". O campo fica em "Liga atual (automática)" sem nome salvo; uma liga salva que o site de trade não lista mais volta para automática (salva assim), com aviso em Settings, e nunca recebe busca; uma liga no ar escolhida à mão (HC, Standard) continua valendo; "Invalid query" para uma liga fora da lista vira "o site de trade não conhece a liga".
