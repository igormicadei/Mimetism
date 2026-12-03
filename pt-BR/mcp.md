# Servidor MCP para agentes

## Instale pelo GitHub

O servidor MCP do Mimetism usa stdio local padrão. Ele roda na sessão Windows do programa hospedeiro. A descoberta de ferramentas fornece schemas de argumentos e descreve quais chamadas afetam arquivos ou o desktop.

1. Instale a versão estável atual do Rust com a toolchain Windows MSVC, as ferramentas de compilação C++ do Visual Studio e o Git.
2. Execute o comando Cargo abaixo. Ele instala um mimetism.exe com suporte a MCP no diretório de binários do Cargo.
3. Registre mimetism mcp no cliente MCP. Coloque o diretório de binários do Cargo no PATH do cliente ou informe o caminho absoluto para mimetism.exe.

Instale o runtime Windows com suporte a MCP

```powershell
cargo install --locked --git https://github.com/igormicadei/Mimetism.git --branch main --bin mimetism --features mcp
```

Em uma cópia do código-fonte, execute cargo build --release --locked --features mcp e aponte o hospedeiro para target/release/mimetism.exe. Se já instalou uma compilação sem MCP, use --force em cargo install para substituí-la.

## Registre o servidor em um cliente MCP

Escolha o comando do seu cliente de terminal

```powershell
codex mcp add mimetism -- mimetism mcp
claude mcp add --transport stdio mimetism -- mimetism mcp
```

Para clientes que usam uma configuração mcpServers

```json
{
  "mcpServers": {
    "mimetism": {
      "command": "mimetism",
      "args": [
        "mcp"
      ]
    }
  }
}
```

No VS Code, adicione ao mcp.json do usuário ou do workspace

```json
{
  "servers": {
    "mimetism": {
      "type": "stdio",
      "command": "mimetism",
      "args": [
        "mcp"
      ]
    }
  }
}
```

Recarregue o cliente e confirme que o servidor oferece plan, dry_run e as outras ferramentas Mimetism. O método padrão de descoberta é tools/list. Para escolher um diretório de captura compartilhado, acrescente --data-dir e seu caminho após mcp. Ferramentas que recebem data_dir podem escolher outro diretório em uma chamada. Na ausência desse parâmetro, vale a pasta de coleções padrão do Windows.

[Copie a configuração genérica do repositório](https://github.com/igormicadei/Mimetism/blob/main/integrations/mcp/mcp.json)

## Gere e instale um pacote MCP Bundle

1. Clone o repositório no Windows x64 e instale os requisitos de compilação Rust e o Python 3.11 ou posterior.
2. Execute o script de empacotamento a partir da raiz do repositório. Ele compila o runtime e grava um arquivo .mcpb em dist.
3. Abra o arquivo em um hospedeiro compatível com MCP Bundle, como o Claude Desktop com instalação de extensões habilitada. O manifesto aponta para o executável Windows incluído no pacote.

Gere o pacote MCP Bundle para Windows x64

```powershell
python scripts/build_mcp_bundle.py
```

[Veja o manifesto do MCP Bundle no GitHub](https://github.com/igormicadei/Mimetism/blob/main/integrations/mcp/manifest.json)

## Faça uma simulação

1. Chame plan com uma receita e uma semente. O exemplo abaixo cria digitação Unicode com tempos e mistakes definido como false.
2. Leia structuredContent.result da resposta ou interprete o bloco de texto JSON equivalente em clientes que usam resultados textuais.
3. Passe a sequência no parâmetro plan de dry_run. Um relatório concluído contém os campos dispatches e cleanup. Use inspect para contagens e duração, ou save_plan para gravar em disco.

Parâmetros de tools/call do MCP para um plano de teclado

```json
{
  "name": "plan",
  "arguments": {
    "recipe": {
      "seed": 42,
      "actions": [
        {
          "action": "type_text",
          "text": "Hello from Mimetism!",
          "mistakes": false
        }
      ]
    }
  }
}
```

Clientes MCP que usam valores number do JavaScript representam sementes com precisão até 9007199254740991. Use um plano JSON salvo para passar uma semente de largura total por arquivo quando o hospedeiro não puder preservar inteiros JSON grandes.

[Ações de receitas e opções de digitação](advanced.md)

## Ferramentas e efeitos

| Ferramentas | Comportamento |
| --- | --- |
| layout, cursor_position, example_recipe | Leia o arranjo atual de telas, a posição física do ponteiro ou uma receita para a tela principal. |
| plan, inspect, dry_run | Gere uma sequência de referência, resuma um plano ou simule o envio com um relógio virtual. Use o número de rodada a partir de um para simular um plano de um pacote. |
| load_plan, save_plan | Leia ou grave uma sequência JSON ou pacote de planos local. A gravação pode substituir um arquivo de destino. |
| launch_app | Abra o ambiente Windows e retorne o ID do processo. Use o aplicativo para completar exercícios de captura. |
| list_collections, create_collection, collection, export_collection | Liste ou crie coleções, inspecione sessões e qualidade da captura ou grave uma exportação. A exportação pode conter entradas gravadas e edições de texto. |
| train_mouse, mouse_model | Ajuste um perfil de mouse de uma coleção ou inspecione condições ajustadas e estatísticas de validação. O treino pode substituir mouse-model.json. |
| plan_mouse, validate_mouse, saved_inference_plans | Planeje uma tarefa de mouse ajustada, pontue rodadas simuladas ou carregue um pacote de inferência salvo. As referências de modelo aceitam um ID de coleção ou um arquivo independente conforme a ferramenta. |
| play | Envie entradas reais de mouse, teclado ou toque à janela Windows indicada em primeiro plano. Retorna um relatório de envio. |
| profile | Treine do zero ou refine um perfil de mouse, teclado ou toque. Importe, exporte, consulte ou planeje a partir de um arquivo ou coleção compatível. |

Os caminhos se referem a arquivos no computador Windows que executa o servidor MCP. Caminhos relativos usam o diretório de trabalho do processo servidor. O hospedeiro recebe o resultado estruturado do runtime ou um resultado de ferramenta com isError e uma mensagem. A trava de escrita do diretório de dados do aplicativo se aplica à criação de coleções e ao ajuste de modelos.

[Estruturas compartilhadas de coleções, modelos e planos](api.md)

[Treino e troca de perfis](profiles.md)

## Execute um plano em uma janela de teste

Chame play com uma sequência ou arquivo de plano e o window_title exato. Coloque a janela de teste visível em primeiro plano em até 12 segundos. Planos posicionais usam o arranjo salvo e exigem telas compatíveis. O servidor executa uma reprodução real por vez. O cancelamento, a perda de foco e a desconexão do hospedeiro interrompem os próximos envios e acionam a soltura de entradas pelo runtime.

[Requisitos de reprodução e campos do relatório](playback.md)

## Verifique a integração

Gere e teste o pacote MCP Bundle e suas ferramentas stdio

```powershell
python tests/test_mcp.py
```

O teste usa arquivos descartáveis e dados sintéticos de mouse. Ele verifica descoberta, planos com semente, chamadas de coleção e modelo e cancelamento de uma chamada play pendente.

## Fontes

- Cargo.toml
- Cargo.lock
- src/commands.rs
- src/mcp.rs
- src/sdk.rs
- integrations/mcp/manifest.json
- integrations/mcp/mcp.json
- scripts/build_mcp_bundle.py
- tests/test_mcp.py

