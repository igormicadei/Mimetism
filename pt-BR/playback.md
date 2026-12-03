# Reproduzir um plano no Windows

## Reproduza em uma janela de teste identificada

1. Prepare a janela de teste com controles nas coordenadas do plano. Use o mesmo nível de integridade do Windows que o runtime.
2. Faça uma simulação primeiro. Inicie play com o título exato da janela. Coloque-a em primeiro plano em até 12 segundos e mantenha o foco.
3. Leia o relatório e confira o estado ou os logs do aplicativo de destino. Para parar, mude o foco ou pressione Ctrl+C no console anexado. Chamadores dos SDKs podem sinalizar cancelamento.

Substitua pelo título exato da sua janela local de teste

```powershell
$app = '.\target\release\mimetism.exe'
& $app dry-run plan.json | Out-Host
& $app play plan.json --window-title 'My test window' --report playback.json | Out-Host
```

Para pacotes com várias rodadas, adicione --round N. Planos com coordenadas exigem um arranjo atual compatível. A reprodução nativa usa injeção de teclado, mouse e toque do Windows. Mantenha o foco no destino até o final da execução. O Mimetism tenta soltar entradas ainda pressionadas após interrupção ou falha.

## Interprete um relatório de envio

status é completed, cancelled ou failed. Cada envio registra seq, planned_us, attempted_us, finished_us e accepted. cleanup lista tentativas de soltura e eventuais erros. Accepted indica que o backend aceitou o envio. Use o estado do aplicativo de destino para verificar se um controle realmente mudou.

## Fontes

- src/platform/player.rs
- src/scheduler.rs
- src/commands.rs
- src/sdk.rs

