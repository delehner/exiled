## ADDED Requirements

### Requirement: Explicações em dicas, privacidade visível

O overlay SHALL mostrar como texto visível só rótulos curtos, números e chips; frases explicativas SHALL ficar numa dica acessível (botão ou rótulo focável ligado por `aria-describedby`, aberta por toque, foco ou mouse e fechada por Esc). O aviso do que uma configuração lê ou envia MUST continuar visível, em uma linha, com os detalhes na dica.

Código: `src/lib/Hint.svelte`, `src/lib/Setting.svelte`, `src/lib/SettingsPanel.svelte`, `src/lib/AssistantSettings.svelte`

#### Scenario: Configuração que envia dados

- **WHEN** o usuário abre as configurações
- **THEN** "Precificar raros pelo site de trade" mostra a linha "Envia: busca do item ao site de trade · só no seu clique" e a explicação completa só na dica

#### Scenario: Dica pelo teclado

- **WHEN** o foco chega ao botão (i) e o usuário aperta Esc com a dica aberta
- **THEN** a dica fecha e o foco continua no botão
