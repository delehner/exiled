## Decisões

- **Rota da hotkey.** `price_check` chama `capture::item_text` uma vez por aperto, como sempre; o resultado entra em `domain::capture::route_press`, que chama a leitura exatamente uma vez e entrega o item à sessão de captura (se houver) ou à view do item. Em captura, nada mais acontece com o item (sem `last_check`, sem telemetria, sem riqueza).
- **Equipamento atual sobre a build.** `Build::with_equipment` troca os itens dos slots capturados na build importada (ou monta uma build só com o equipamento, sem código do PoB). Slots pulados num percurso completo ficam vazios. Assim Build, preço, Upgrades, Craft e Guia leem o mesmo dado. O preço da build é guardado por hash do código mais as impressões do equipamento, nunca mostrado para outro equipamento.
- **Efeito sobre Upgrades.** O alvo de cada slot é derivado do item do slot; com equipamento capturado, o alvo é o item que o personagem usa hoje.
- **Personagem.** A chave é nome + classe do log. Depois de um login o log não nomeia o personagem (change `character-switch`): o jogador escolhe um salvo ou digita nome e classe. Quando o log nomeia um personagem com captura salva, ela é ativada; quando nomeia um sem captura, o equipamento do anterior sai da build. Se o nome bate e a classe mudou (ascensão), vale o mesmo registro.
- **Sem atualização automática.** O app não detecta a abertura do painel; a interface diz isso e mostra a idade de cada slot.
- **Árvore de passivas.** Não há leitura do jogo. Reaproveita-se a importação do PoB.

## Decisões de campanha (pesquisa no `Client.txt`, só leitura, sem nomes)

- O log traz as falas de NPC como `[INFO Client <pid>] <NPC>: <fala>` (texto no idioma do cliente, também falas de chefe e de ambiente).
- Não há linha de escolha de diálogo, de recompensa de missão, de bênção permanente nem de julgamento de ascendência. Só a cena (`[SCENE] Set Source [<zona>]`, entrada na Provação dos Sekhemas) e o chat de jogadores aparecem.
- Há linhas `Successfully allocated passive skill id: <id>, name: <nome>` e `Successfully unallocated ...` para a árvore de personagem e do atlas. É um sinal só da sessão (não traz o histórico) e fica fora desta change.
- Conclusão: o parser de decisões não foi construído; inferir decisões de falas de NPC dependeria de texto localizado e instável.
