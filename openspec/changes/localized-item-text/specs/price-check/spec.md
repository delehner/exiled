## ADDED Requirements

### Requirement: Item de outro idioma

Sem o dicionário do idioma do texto, o app SHALL baixá-lo do nosso site e ler de novo o mesmo texto, sem novo Ctrl+C nem nova leitura da área de transferência. Item do cliente Tencent SHALL dar `CheckEvent::UnsupportedLanguage`; outro idioma sem dicionário disponível SHALL dar `CheckEvent::UnknownLanguage`.

Código: `src-tauri/src/lib.rs` (`price_check`), `src-tauri/src/item_text.rs` (`ItemText::parse`, `fetch_for`), `src/App.svelte`

#### Scenario: Primeiro item em português

- **WHEN** o jogador aperta F2 num item do cliente em português e o dicionário ainda não está no cache
- **THEN** o app baixa o dicionário pt-BR, lê de novo o mesmo texto e mostra o preço, com um só Ctrl+C

#### Scenario: Cliente Tencent

- **WHEN** o item copiado é do cliente Tencent
- **THEN** o overlay diz que o cliente da China continental (Tencent) não é suportado no 1.0
