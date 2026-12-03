# Perguntas frequentes

## Preciso de dados de treino?

Receitas com semente funcionam sem coleção. Para ajustar um modelo de mouse, reúna amostras bem-sucedidas dos exercícios e arranjos que deseja usar. Avalie o ajuste com tempos de validação e novas rodadas de inferência.

## Preciso de uma tela sensível ao toque?

A captura de toque exige um digitalizador compatível. É possível planejar e simular gestos a partir de um arranjo de telas sem dados de toque. O envio real depende da injeção de toque do Windows e do tratamento de gestos no aplicativo de destino.

## A reprodução emula um dispositivo USB ou serial?

O backend Windows atual usa APIs nativas de entrada por software. Use a sequência JSON com tempos para consumir os eventos em um backend próprio.

## Fontes

- src/planner.rs
- src/training.rs
- src/platform/player.rs

