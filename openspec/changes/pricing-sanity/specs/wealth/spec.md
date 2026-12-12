## ADDED Requirements

### Requirement: Equipamento pelos itens equipados

O equipamento SHALL ser a soma dos preços guardados em cada item equipado (do último preço do equipamento capturado ou do F2), da liga selecionada. Trocar um item MUST NOT apagar o preço dos outros. MUST NOT usar o preço-alvo da build nem fazer requisição ao abrir o Wealth.

Código: `crates/pricing/src/wealth.rs` (`gear_value`, `run_prices`), `crates/domain/src/capture.rs`

#### Scenario: Equipamento da test20

- **WHEN** a build tem total recommended de 1182 div (botas de 900 div) e o personagem tem capacete e luvas com preço e botas sem preço
- **THEN** o equipamento do Wealth é a soma do capacete e das luvas, com "slots sem preço: 1", e nunca 1182 div

#### Scenario: Troca de um item

- **WHEN** o jogador usa "Use as my current item" num anel depois de precificar o equipamento
- **THEN** só o anel perde o preço da execução (fica com o do F2, se houver) e os outros slots mantêm os seus

#### Scenario: Mesmo item capturado de novo

- **WHEN** o jogador captura de novo o equipamento com os mesmos itens (mesmo nome, raridade e mods)
- **THEN** cada item mantém o seu preço e o Wealth não volta a "—"

#### Scenario: Preço do equipamento salvo antes desta change

- **WHEN** o último preço do equipamento capturado foi salvo antes de os preços ficarem nos itens
- **THEN** ao abrir o Wealth, os preços confiáveis dele vão para os itens que ainda não têm preço, sem requisição

### Requirement: Equipamento desconhecido

Sem nenhum slot equipado com preço, o equipamento SHALL ficar desconhecido: a view SHALL mostrar "—" com uma dica de como obter o preço, e o snapshot SHALL ficar sem valor de equipamento.

Código: `crates/pricing/src/wealth.rs` (`GearValue`), `src/lib/WealthPanel.svelte`

#### Scenario: Sem preço de nenhum item equipado

- **WHEN** nenhum slot equipado tem preço
- **THEN** a view mostra "Equipamento: —" com a dica e o snapshot fica sem valor de equipamento

### Requirement: Snapshots antigos sem o preço da build

Um snapshot salvo cujo equipamento veio do preço da build (sem `gear_source`) SHALL perder esse valor ao ser lido, mantendo a moeda.

Código: `crates/pricing/src/wealth.rs` (`GearSource`, `LeagueWealth::from_value`)

#### Scenario: Snapshot da test20

- **WHEN** o `wealth.json` tem um snapshot com equipamento de 1181,75 div vindo do preço da build
- **THEN** ao ler, o snapshot mantém a moeda e o total deixa de somar os 1181,75 div
