# Recursos de entrada

## Captura, planejamento e modelos ajustados

| Entrada | Exercícios de captura | Planos gerados |
| --- | --- | --- |
| Mouse | Apontar e clicar, clicar e ler, clique duplo, segurar, arrastar e soltar, roda vertical e horizontal. | Receitas com semente e planos de mouse ajustados. Ambos permitem movimento após o clique. |
| Teclado | Copiar frases em inglês ou português e corrigir texto preparado. | Digitação Unicode com semente, ações por código de varredura, atalhos simultâneos e erros opcionais com correção. |
| Toque | Toque, toque duplo, pressão prolongada, arrastar e soltar, deslize rápido, deslocamento, gesto de borda e exercícios de dois ou três dedos. | Toques, traços, deslizes rápidos e combinações de pinça, expansão, rotação e deslocamento com dois dedos. Sequências personalizadas aceitam contatos adicionais dentro dos limites do backend. |
| Misto | Seleção em lista suspensa e exercícios de focar e digitar. | As sequências combinam mouse, teclado e toque na ordem fornecida pelo chamador. O chamador informa a geometria dos alvos e as esperas. |

O ajuste integrado cobre entradas de mouse. As capturas de teclado e toque podem ser analisadas e exportadas, e as receitas geradas usam comportamentos de referência com semente para esses dispositivos. A proposta de design descreve uma futura API genérica de descoberta ou seleção em listas suspensas.

## Fontes

- src/model.rs
- src/planner.rs
- src/planner/typing.rs
- src/training.rs
- src/platform/game.rs

