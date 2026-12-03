# Referência da CLI e do JSON

## Comandos

| Invocação | Comportamento |
| --- | --- |
| mimetism.exe [--data-dir DIRECTORY] | Abre o ambiente de trabalho, opcionalmente com outro diretório de dados. |
| mimetism.exe [--data-dir DIRECTORY] --train-mouse | Ajusta a coleção mais recente e executa validação com semente no jogo sem abrir o ambiente. |
| mimetism.exe layout OUTPUT.json | Grava o arranjo atual do Windows. |
| mimetism.exe example RECIPE.json | Grava um exemplo editável para a tela principal. |
| mimetism.exe plan RECIPE.json OUTPUT.json | Grava uma sequência de referência validada. |
| mimetism.exe inspect PLAN.json [--round N] | Imprime uma lista JSON de resumos. Sem número de rodada, o pacote inclui todos os planos. |
| mimetism.exe dry-run PLAN.json [--round N] [--report REPORT.json] | Grava um relatório com relógio virtual no arquivo ou na saída padrão. Selecione uma rodada em um pacote com várias rodadas. |
| mimetism.exe play PLAN.json --window-title TITLE [--round N] [--report REPORT.json] | Reproduz uma rodada com entradas nativas do Windows e gera um relatório de envio. |
| mimetism.exe mcp [--data-dir DIRECTORY] | Executa o servidor MCP stdio no Windows quando compilado com o recurso mcp. |
| mimetism.exe --help | Mostra a sintaxe dos comandos. |
| mimetism.exe profile REQUEST.json [OUTPUT.json] | Executa um comando JSON de perfil como treino, importação, exportação ou planejamento. |

Ao usar o executável de subsistema gráfico em scripts PowerShell, encaminhe a saída para Out-Host para aguardar a conclusão antes do próximo comando. Use um arquivo de relatório para saída estruturada. O comando play retorna um código de falha quando o relatório indica que a execução não foi concluída.

[Configuração e referência de ferramentas MCP](mcp.md)

[Exemplos de comandos de perfil](profiles.md)

## Estrutura de sequência e eventos

Uma sequência contém schema_version (1), generator, seed, events e, opcionalmente, layout. O gerador é baseline com sua versão ou mouse_model com sua versão, horário de treino, chave do arranjo ajustado e condição de exercício. Um pacote tem bundle_version (1) e uma lista plans não vazia.

| Tipo de evento | Campos |
| --- | --- |
| mouse_move | point em pixels físicos da área de trabalho. |
| mouse_button | button e down. |
| mouse_wheel | delta e horizontal. |
| key | key e down. key pode ser {mode:"scan", code, extended?} ou {mode:"unicode", unit}. |
| touch_frame | contacts com id, phase e point, mais os opcionais area, pressure e orientation. Inclua todos os contatos ativos e em encerramento. |

Cada evento combina kind e seus campos com t_us relativo ao início e seq para ordenar empates. O formato de captura é um fluxo JSON Lines de metadados da rodada e eventos observados. Use Export plans na inferência para obter um pacote reproduzível.

## Fontes

- src/commands.rs
- src/platform/mod.rs
- src/platform/replay.rs
- src/timeline.rs
- src/storage.rs

