# Treine e compartilhe perfis pessoais

## Obtenha o aplicativo de treino para Windows

1. Baixe o ZIP para Windows x64 no GitHub Releases e extraia. Abra mimetism.exe para coletar dados e treinar nesse desktop Windows.
2. Para compilar localmente, clone o repositório e use Rust com as ferramentas Windows MSVC. Escolha o comando abaixo para abrir o aplicativo ou gerar o mesmo arquivo portátil.

[Baixe a versão mais recente para Windows](https://github.com/igormicadei/Mimetism/releases/latest)

Compile e abra o aplicativo

```powershell
cargo build --release --locked
.\target\release\mimetism.exe
```

Gere o arquivo portátil para Windows e o checksum SHA-256

```powershell
python scripts/build_windows_release.py
```

## Comece com uma nova coleção de dados

1. Em Collect data, escolha New collection e selecione os exercícios de mouse, digitação ou toque relevantes. Inicie um nível para salvar a coleção e gravar rodadas ou retome-a depois.
2. Abra Train model e escolha Mouse, Keyboard ou Touch em Profile. Selecione Train fresh após pelo menos três rodadas bem-sucedidas com tempos aproveitáveis para o dispositivo.
3. Confira a contagem de rodadas ajustadas e os tempos. Escolha Export profile para salvar o modelo como JSON portátil.

![Painel de perfil de teclado com tempos ajustados e os controles Train fresh, Fine-tune, Import profile e Export profile](../assets/profiles.png)

O seletor e as ações de treino ficam na mesma página para todos os dispositivos.

## Importe e refine um perfil existente

1. Selecione a coleção de destino e o dispositivo. Escolha Import profile e abra um JSON compatível. O perfil fica disponível imediatamente na coleção.
2. Grave novas rodadas para o mesmo dispositivo nessa coleção. Volte a Train model e escolha Fine-tune para adicionar as novas rodadas bem-sucedidas ao perfil ativo.
3. Exporte o perfil atualizado para compartilhar ou transferir. Train fresh ajusta apenas a coleção selecionada e substitui o perfil ativo desse dispositivo.

Perfis atuais registram identificadores de rodadas ajustadas e ignoram repetições no refinamento. Perfis de mouse antigos não têm esses identificadores. Refine um perfil de mouse antigo usando uma nova coleção separada ou use Train fresh para reajustar sua coleção original.

## O que cada perfil carrega

| Dispositivo | Arquivo e comportamento ajustado |
| --- | --- |
| Mouse | mouse-model.json. Reaproveita o modelo de trajetórias existente, incluindo reação, percurso, botões, roda e movimento após clicar. Arranjos e exercícios diferentes mantêm condições de ajuste separadas. |
| Teclado | keyboard-profile.json. Aprende o tempo do sinal à primeira tecla, duração da pressão, intervalos entre teclas e pausas após espaços. A receita continua controlando a permissão de erros de digitação. |
| Toque | touch-profile.json. Aprende tempo de reação, duração do contato, espaçamento entre toques duplos e intervalos entre quadros com exercícios bem-sucedidos. A receita informa a geometria e os tempos explícitos dos gestos. |

Arquivos de perfil contêm parâmetros derivados do modelo e identificadores de rodadas. Use a exportação separada da coleção para transferir amostras brutas. Os testes animados em Inference tests são para modelos de mouse. Use um plano com perfil de teclado ou toque e dry_run para inspecionar os tempos.

## Use perfis portáteis no motor

A operação profile aceita as ações train, import, export, inspect e plan. Selecione mouse, keyboard ou touch em device. Para train e import, informe collection_id. Para inspect, export e plan, forneça model como referência a um arquivo ou ID de coleção. Export e import também recebem path. Omita base para treinar do zero ou informe uma referência a arquivo ou coleção para refinar. data_dir permite usar outra pasta de coleções.

Exemplo para refinar um perfil de teclado

```json
{
  "action": "train",
  "device": "keyboard",
  "collection_id": "<collection UUID>",
  "base": {
    "kind": "file",
    "path": "keyboard-profile.json"
  }
}
```

Envie uma solicitação salva de perfil e grave o resultado

```powershell
.\mimetism.exe profile request.json result.json | Out-Host
```

Gere um plano temporizado de teclado a partir de um arquivo portátil

```json
{
  "action": "plan",
  "device": "keyboard",
  "model": {
    "kind": "file",
    "path": "keyboard-profile.json"
  },
  "recipe": {
    "seed": 21,
    "actions": [
      {
        "action": "type_text",
        "text": "Hello",
        "mistakes": false
      }
    ]
  }
}
```

A mesma solicitação pode ser enviada a Mimetism.profile no Python e Node.js ou à ferramenta profile do MCP no argumento request. As chamadas retornam metadados ou uma Timeline para plan. Para inferência de mouse, use a operação plan_mouse com uma coleção importada ou um mouse-model.json exportado.

[Referência dos métodos em Python e Node.js](api.md)

[Configuração do cliente MCP](mcp.md)

## Fontes

- README.md
- src/profile_store.rs
- src/profiles.rs
- src/training.rs
- src/planner.rs
- src/platform/trainer.rs
- src/platform/paint/dashboard.rs
- src/commands.rs
- src/sdk.rs
- src/mcp.rs
- scripts/build_windows_release.py
- tests/test_profiles.py
- tests/test_profile_app.py

