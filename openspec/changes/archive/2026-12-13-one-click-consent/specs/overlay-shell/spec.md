## ADDED Requirements

### Requirement: Primeira execução pergunta a telemetria numa tela própria

Na primeira execução, o overlay SHALL mostrar a tela de consentimento de um clique (spec `usage-telemetry`, "Consentimento de um clique") sobre o conteúdo, no lugar da antiga pergunta no fim da tela, que MUST NOT existir mais. A resposta SHALL ser lembrada nesta máquina (uma resposta à pergunta antiga conta), e a telemetria SHALL continuar em Ajustes › Privacidade, com um toggle por tipo.

Código: `src/App.svelte`, `src/lib/ConsentScreen.svelte`, `src/lib/consent.ts`

#### Scenario: Ajustes depois do Agora não

- **WHEN** o jogador aperta "Agora não" e abre Ajustes › Privacidade
- **THEN** a telemetria aparece desligada, com o toggle que abre os termos com um toggle por tipo

#### Scenario: Já respondeu a pergunta antiga

- **WHEN** quem respondeu a pergunta antiga ("Agora não") atualiza para esta versão, com a telemetria desligada
- **THEN** a tela de consentimento não aparece
