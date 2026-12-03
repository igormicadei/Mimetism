# Solução de problemas

## Problemas de coleta e treino

| Sintoma | O que verificar |
| --- | --- |
| O diretório de dados já está aberto | Feche o aplicativo ou gravador simultâneo que usa esse diretório e confira a permissão de escrita. Use outro diretório para manter coleções independentes. |
| Exercício de toque indisponível | Selecione uma tela com digitalizador no Windows e contatos simultâneos suficientes. |
| A cobertura não termina | Abra Coverage. Complete regiões, gestos reconhecidos e cruzamentos que faltam em cada configuração ativa. Rodadas de prática e interrompidas ficam fora das contagens. |
| Nenhum exercício ajustado ou pontuação de tempo | Confira as amostras excluídas e o arranjo atual. Grave outra sessão de aproximações bem-sucedidas e refaça o ajuste para avaliar os tempos. |

## Problemas de planejamento e reprodução

| Sintoma | O que verificar |
| --- | --- |
| Runtime ausente ou plataforma incompatível | Instale o artefato Windows x64 com o runtime incluído. Se usar outro executável, confira o caminho e a compatibilidade. |
| Geometria inválida ou entrada pressionada | Confira as coordenadas físicas com sinal. Associe cada pressão à soltura e inclua quadros completos de toque. Tente dry-run novamente. |
| A janela não entrou em primeiro plano | Copie o título exato e foque a janela em até 12 segundos. Verifique se o aplicativo e o Mimetism têm o mesmo nível de integridade. |
| Arranjo de telas incompatível | Confira posições, resolução, escala e rotação. Exporte o arranjo novamente e gere o plano. |
| Número inteiro inseguro em Node.js | Use bigint para sementes grandes e loadPlan ou savePlan para preservá-las em arquivos JSON. |

## Fontes

- src/sdk.rs
- src/storage.rs
- src/platform/mod.rs
- src/platform/player.rs
- src/training.rs
- packages/typescript/src/index.ts

