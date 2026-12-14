## ADDED Requirements

### Requirement: Último personagem ativo

O app SHALL guardar em `profiles.json` o último perfil ativo da liga (`last_active`). A dúvida do log tira o ativo, mas MUST NOT apagar o último ativo; esquecer o perfil ou trocar de liga SHALL apagá-lo. Ele só recebe o equipamento apertado com F2 (`gear-capture`) e MUST NOT ativar o perfil nem mostrar os dados dele no estado neutro.

Código: `ProfileStore::last_active`

#### Scenario: Login sem prova guarda o último ativo

- **WHEN** Fenrir está ativo e o log vê um login novo sem prova
- **THEN** nenhum perfil fica ativo, o overlay fica em "Qual personagem?" e Fenrir continua como último ativo

#### Scenario: Perfil esquecido

- **WHEN** o jogador esquece o perfil que era o último ativo
- **THEN** não há último ativo, e o equipamento apertado vai para o único perfil da liga, se só houver um
