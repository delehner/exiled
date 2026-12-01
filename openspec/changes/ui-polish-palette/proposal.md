## Why

Teste do instalador pelo Denilson: o log do jogo (`Client.txt`) não nomeia o personagem depois do login (conferido: só a linha de subida de nível o faz), então a linha do overlay ficava em "Nível ? / Personagem ?" por horas, e digitar classe e nível era trabalhoso quando o app já conhece os personagens. Também: os três totais de tier iguais, com slots sem preço, pareciam um erro, e o verde vivo do total da build ficava fora da paleta.

## What Changes

- Linha do log: com o personagem desconhecido, o overlay oferece um botão por personagem já conhecido (equipamento salvo) que preenche classe e nível com um clique; digitar continua possível.
- Custo da build: quando os três totais são iguais e há slots sem preço, uma nota explica que só os únicos têm preço e que os tiers se separam depois.
- Paleta: os tokens de estado (`--success`, `--caution`, `--info`) passam a tons discretos da paleta ouro/pedra; o significado continua em texto e glifos, nunca só na cor.
- Riqueza: cartões da grade de moedas com a mesma largura e campos de número com largura fixa.

## Impact

Só a UI (`src/App.svelte`, `src/theme.css`, painéis de custo e de riqueza, textos i18n). Nenhum comando, evento nem dado novo; nada do log sai da máquina.
