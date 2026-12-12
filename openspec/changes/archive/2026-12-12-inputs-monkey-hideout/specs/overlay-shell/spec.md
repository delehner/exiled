## ADDED Requirements

### Requirement: Campos numéricos só com números

Todo campo numérico do overlay SHALL usar o `NumberField`: só dígitos, separador decimal onde há casas e menos só onde o mínimo é negativo, venha o texto de digitação, colar, arrastar ou IME. O valor MUST ser finito e dentro da faixa do campo, ou vazio (nulo, 0 ou o anterior, conforme o campo). NaN MUST NOT chegar ao Rust, e os comandos SHALL recusar número fora da faixa.

Código: `src/lib/ui/NumberField.svelte`, `src/lib/numberInput.ts`, comandos em `src-tauri/src/`

#### Scenario: Texto num campo de contagem

- **WHEN** o jogador digita ou cola "0dsadasd" na contagem de Chaos Orb da Riqueza
- **THEN** o campo fica com "0", e "Adicionar registro" envia só números inteiros de 0 a 1.000.000.000

#### Scenario: Número absurdo

- **WHEN** o jogador digita "1e309", "NaN" ou "-5" no orçamento do Craft
- **THEN** só os dígitos ficam, o valor é limitado de 0 a 10.000.000 e o Rust recusa qualquer orçamento não finito ou fora dessa faixa

#### Scenario: Campo esvaziado

- **WHEN** o jogador apaga a faixa do trade nas Configurações e sai do campo
- **THEN** o campo volta ao valor anterior e nada é salvo

#### Scenario: Separador do idioma ao digitar

- **WHEN** o idioma é pt-BR e o jogador digita "12.5" (ou "12,5") no orçamento do Craft, ou "1.500"
- **THEN** o valor é 12,5 (ou 1,5) e o campo mostra "12,5": ao digitar, o primeiro "." ou "," é a vírgula decimal em qualquer idioma, os seguintes são ignorados, casas além das permitidas são cortadas e nunca viram dígitos inteiros; num campo de inteiros, "1.500" é 1500

#### Scenario: Colar com separador

- **WHEN** o jogador cola "1.375", "1,375" ou "12.5" num campo com casas decimais, em qualquer idioma
- **THEN** o valor é 1,375 ou 12,5: um separador sozinho é sempre a vírgula decimal; agrupamento só quando não há ambiguidade ("1.000.000", ou os dois tipos como em "1.500,25" e "1,500.25", em que o último é decimal); o pior caso é 1000 → 1, visível, nunca 1000× em silêncio; colar ".25" depois de "1500" dá 1500,25

#### Scenario: Colar num campo de inteiros

- **WHEN** o jogador cola "1.500" ou "2,5" num campo de inteiros
- **THEN** o valor é 1500 ou 2 (a fração é cortada) e o campo avisa como leu o texto colado, também para leitores de tela

#### Scenario: Colar um sinal de menos no meio

- **WHEN** o jogador cola "-5" depois de "12"
- **THEN** o campo continua "12", a colagem é ignorada e o campo avisa

#### Scenario: Valor fora da faixa vindo de fora

- **WHEN** um valor carregado está fora da faixa do campo
- **THEN** o campo mostra o valor ajustado com uma dica ("Ajustado de X para Y", na dica e no `aria-describedby`), não em silêncio

### Requirement: Confirmação de ações destrutivas

As ações destrutivas (build, registro da Riqueza, memória do inventário, personagem, chave da API) SHALL pedir confirmação no botão: o primeiro clique o troca por "Remover?" com ✓ Confirmar e ✕ Cancelar. ✓ SHALL executar na hora, sem estado pendente. ✕, Esc, clique fora ou cerca de 5 s SHALL cancelar sem executar nada.

Código: `src/lib/ui/ConfirmAction.svelte` e os painéis que o usam

#### Scenario: Remover a build

- **WHEN** o jogador clica na lixeira da build e depois em ✓ Confirmar
- **THEN** o `clear_build` é chamado uma vez, na hora, e a build some

#### Scenario: Cancelar

- **WHEN** o jogador clica na lixeira de um registro da Riqueza e aperta Esc, clica em ✕ ou fora da linha
- **THEN** a lixeira volta e o `delete_wealth_snapshot` não é chamado

#### Scenario: Sem resposta

- **WHEN** o jogador clica na lixeira e não responde por cerca de 5 s
- **THEN** a pergunta some e nada é apagado

#### Scenario: Esquecer o personagem

- **WHEN** o jogador confirma "esquecer" o personagem e depois escolhe um personagem no log
- **THEN** o `forget_character` já rodou na hora e a escolha não desfaz nada

### Requirement: Monkey test da prévia

O repositório SHALL ter `npm run monkey`: cada tela da prévia (`design/preview`) em Chromium headless, com cliques, lixo digitado e colado, teclas e redimensionamento por N iterações com semente. Ele MUST falhar com erro de console, aviso do Svelte ou exceção; "NaN", "undefined" ou "[object Object]" visível; página mais larga que a janela; campo numérico inválido após o blur; confirmação que não cancela.

Código: `scripts/monkey.mjs`, `.github/workflows/monkey.yml`

#### Scenario: Lixo num campo numérico

- **WHEN** o monkey cola "NaN" num campo numérico e sai dele
- **THEN** o campo fica vazio ou com um número, senão o monkey falha

#### Scenario: Sair pelo tray

- **WHEN** o jogador escolhe Sair no tray
- **THEN** o app fecha na hora, sem esperar o overlay (não há ação pendente)

#### Scenario: CI

- **WHEN** um PR fora de draft muda o frontend, a prévia ou o script
- **THEN** o CI roda o monkey num job curto

#### Scenario: Falha reproduzível

- **WHEN** o monkey acha um problema com a semente 7
- **THEN** ele imprime a tela, os últimos passos e o comando `MONKEY_SEED=7 ... npm run monkey` que repete a mesma sequência
