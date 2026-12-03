# Integração em Rust

## Use o runtime no mesmo processo

Adicione o crate de uma cópia local como dependência Cargo por caminho. Os módulos públicos são model, planner, timeline e scheduler. A coleta no Windows, o treino de perfis e o envio de entradas ficam no executável e são expostos pelo aplicativo ou pela ponte dos SDKs.

Adicione a biblioteca Rust e o leitor JSON

```toml
[dependencies]
mimetism = { path = "../Mimetism" }
serde_json = "1"
```

Gere e simule uma sequência no mesmo processo

```rust
use mimetism::{planner, scheduler};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let recipe: planner::Recipe = serde_json::from_str(
        r#"{"seed":42,"actions":[{"action":"type_text","text":"Hello"}]}"#,
    )?;
    let plan = planner::plan(&recipe)?;
    let report = scheduler::dry_run(&plan)?;
    assert_eq!(report.status, scheduler::Status::Completed);
    Ok(())
}
```

Use model::Layout, Display, Digitizer, Point e Rect para geometria. planner::plan(&Recipe) retorna uma Timeline validada. PlanFile desserializa uma Timeline ou um pacote. Use plans ou select para inspecionar e select_one para executar. Use Timeline::validate antes de consumir eventos montados manualmente.

## Implemente um backend de execução

scheduler::play recebe uma Timeline, um Backend, um Clock e uma função de cancelamento. Implemente Clock::now_us e wait_us usando tempo monotônico em microssegundos. Backend::prepare pode validar o destino antes do agendamento. Backend::check pode identificar falhas durante esperas e antes do envio. Backend::dispatch deve aceitar o evento por completo em caso de sucesso. Em caso de erro, a aceita??o deve ser at?mica. Backend::release cuida da limpeza e por padrão chama dispatch.

O agendador valida o estado das entradas, acompanha pressões e contatos aceitos e registra tentativas de soltura quando a execução para. Mantenha o direcionamento específico do aplicativo e as verificações de resultado no backend ou na estrutura de teste. cargo doc --no-deps --open lista os tipos Rust públicos e as assinaturas exatas da cópia atual.

## Fontes

- Cargo.toml
- src/lib.rs
- src/planner.rs
- src/timeline.rs
- src/scheduler.rs
- tests/timeline.rs

