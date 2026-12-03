# Primeiros passos

## Gere um plano pela CLI

1. Compile o executável de release conforme a página Instalação.
2. Gere uma receita de exemplo para a tela principal e edite-a se quiser.
3. Crie um plano, inspecione os eventos por dispositivo e execute a simulação com o relógio virtual.

Comece na raiz do repositório Mimetism

```powershell
$app = '.\target\release\mimetism.exe'
& $app example recipe.json | Out-Host
& $app plan recipe.json plan.json | Out-Host
& $app inspect plan.json | Out-Host
& $app dry-run plan.json --report dry-run.json | Out-Host
```

Uma simulação concluída gera um relatório de envio sem injetar entradas no sistema. Com a mesma semente, receita e versão do gerador, os tempos e a ordem dos eventos são reproduzíveis.

## Gere um plano de teclado com um SDK

Planeje e verifique texto exato com o SDK Python

```python
from mimetism import Mimetism

client = Mimetism()
plan = client.plan({
    "seed": 42,
    "actions": [
        {"action": "type_text", "text": "Olá, Mimetism!", "mistakes": False},
    ],
})
assert client.dry_run(plan)["status"] == "completed"
client.save_plan(plan, "typing-plan.json")
```

Planeje e verifique texto exato com o SDK Node.js

```typescript
import { Mimetism, type Recipe } from "mimetism";

const client = new Mimetism();
const recipe: Recipe = {
  seed: 42,
  actions: [{ action: "type_text", text: "Olá, Mimetism!", mistakes: false }],
};
const plan = await client.plan(recipe);
const report = await client.dryRun(plan);
if (report.status !== "completed") throw new Error(report.error);
await client.savePlan(plan, "typing-plan.json");
```

[Reproduza um plano salvo em uma janela de teste](playback.md)

## Fontes

- src/commands.rs
- src/planner.rs
- tests/sdk_python.py
- tests/sdk_node.mjs

