## ADDED Requirements

### Requirement: Escolha com um clique do personagem conhecido

Enquanto o log não nomear o personagem, o overlay SHALL oferecer, ao lado do link de classe e nível, um botão por personagem com equipamento salvo (classe e nível) que define classe e nível como a escolha manual, sem digitar; a escolha manual MUST continuar sendo substituída assim que o log nomear o personagem.

Código: `src/App.svelte`, `src/lib/gear.svelte.ts`

#### Scenario: Personagem conhecido

- **WHEN** o log não nomeia o personagem e há um personagem salvo Deadeye nível 87
- **THEN** o overlay mostra o botão "Deadeye · Level 87" e, ao clicar, a linha mostra nível 87 e Deadeye
