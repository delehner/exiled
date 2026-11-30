## ADDED Requirements

### Requirement: Perfil totalmente local

As estratégias de craft do jogador SHALL ficar num perfil local, num arquivo no diretório de configuração do app. O perfil MUST NOT ser enviado a servidor nenhum, e a feature MUST NOT exigir backend nem conta.

Código: `src-tauri/` (planejado; caminho exato incerto: ainda não definido)

#### Scenario: Salvar uma estratégia

- **WHEN** o jogador salva uma estratégia
- **THEN** ela fica no arquivo do perfil no diretório de configuração do app e nenhuma requisição de rede acontece

#### Scenario: Reinício

- **WHEN** o app é reiniciado
- **THEN** as estratégias salvas continuam no perfil

### Requirement: Compartilhar por texto copiável

Exportar uma estratégia SHALL gerar um código de texto copiável, como o código do PoB; importar SHALL aceitar um código colado pelo jogador, validá-lo contra os dados da liga e salvá-lo no perfil. Código inválido SHALL ser recusado com o motivo, sem alterar o perfil. O app MUST NOT ler o clipboard para importar; o jogador cola o texto.

Código: `crates/crafting/` (planejado; formato incerto: a issue não define)

#### Scenario: Ida e volta

- **WHEN** o jogador exporta uma estratégia e importa o mesmo código em outra máquina
- **THEN** a estratégia importada é igual à exportada

#### Scenario: Código inválido

- **WHEN** o jogador cola um texto que não é um código de estratégia válido
- **THEN** a importação é recusada com o motivo e o perfil não muda

### Requirement: Estratégias do jogador no otimizador

O otimizador de crafting SHALL avaliar as estratégias do perfil junto com as da biblioteca embutida, pelos mesmos critérios (custo esperado, p50/p90, chance dentro do orçamento), com probabilidades rotuladas como estimativa e regras de crafting vindas de dados, nunca do código.

Código: `crates/crafting/src/strategies/` (planejado, branch `agent/72-crafting-strategies`)

#### Scenario: Estratégia própria mais barata

- **WHEN** uma estratégia do perfil tem custo esperado menor que as embutidas para o alvo
- **THEN** ela aparece primeiro no ranking, marcada como do jogador
