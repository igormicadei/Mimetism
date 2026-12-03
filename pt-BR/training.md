# Ajustar e testar um modelo de mouse

## Train model

1. Selecione uma coleção salva e abra Train model. Escolha Train fresh depois de registrar exercícios de mouse bem-sucedidos.
2. Confira as amostras gravadas e ajustadas, a trajetória do mouse e os tempos em dados reservados quando disponíveis. Grave mais amostras para condições com baixa cobertura.

![Painel Train model com contagens, trajetória e tempos de validação](../assets/train.png)

Train model mostra quantas amostras foram usadas no ajuste e os erros de tempo em milissegundos para as amostras reservadas.

O treino em CPU audita os fluxos de eventos e ajusta rodadas de mouse reconhecidas. O perfil estima o tempo de aproximação pela distância e pelo tamanho do alvo, adapta trajetórias capturadas e sorteia tempos de pressionamento, soltura, rolagem e movimento após o clique quando houver registro. O arquivo mouse-model.json fica na coleção. O ajuste usa estatística e modelos de trajetórias, sem CUDA.

Quando é possível separar as sessões, o treinador avalia os tempos da sessão mais recente usando dados anteriores e depois refaz o ajuste com as rodadas bem-sucedidas aproveitáveis. Os tempos entre sinal e ação, de movimento e de pressão do botão são erros absolutos médios em milissegundos. Leia os erros junto com o número de aproximações pontuadas. A cobertura por arranjo e exercício determina onde o ajuste pode ser usado.

[Treine do zero, importe, exporte ou refine um perfil](profiles.md)

## Inference tests

1. Na mesma coleção, abra Inference tests e escolha Run 5 tests quando houver um exercício ajustado compatível com o arranjo atual de telas.
2. Observe o marcador turquesa enquanto o adaptador aplica eventos temporizados dentro do jogo. Confira os resultados reconhecidos e as ações aplicadas.
3. Escolha Export plans… para salvar a execução mais recente como um pacote de planos. Execute um novo teste se um relatório antigo estiver sem o arranjo de telas original.

![Painel de inferência com os controles Run 5 tests e Export plans](../assets/inference.png)

Run 5 tests fica disponível quando um exercício ajustado corresponde ao arranjo atual.

O adaptador avalia a execução com as regras do jogo e salva mouse-validation.json. Ele não envia eventos a outros programas nem entra na contagem de amostras humanas. Para verificar de ponta a ponta, use a reprodução no desktop e confira o estado do aplicativo de destino.

Ajuste e valide a coleção mais recente sem abrir o ambiente

```powershell
Start-Process -FilePath '.\target\release\mimetism.exe' -ArgumentList '--train-mouse' -Wait -WindowStyle Hidden
```

## Gere um plano ajustado com um SDK

Escolha uma MouseTask ajustada para a condição das telas aplicável. Informe um ponto de partida e um retângulo de destino em pixels físicos com sinal. Para arrastar, informe drag_source. Para rolar, informe list com row_px, max_offset_px e o índice item a partir de zero. Passe um arranjo salvo para planejar em outro ambiente ou use o arranjo atual do Windows. A origem do modelo pode ser uma coleção ou um arquivo mouse-model.json independente.

Substitua o arquivo de modelo e o alvo por valores locais compatíveis

```python
from mimetism import Mimetism

client = Mimetism()
plan = client.plan_mouse(
    {"kind": "file", "path": "mouse-model.json"},
    {
        "task": "point",
        "seed": 42,
        "start": client.cursor_position(),
        "target": {"left": 400, "top": 240, "right": 460, "bottom": 280},
    },
)
client.save_plan(plan, "mouse-plan.json")
```

[Veja a referência de métodos de coleções e modelos](api.md)

## Fontes

- src/training.rs
- src/platform/trainer.rs
- src/platform/replay.rs
- src/sdk.rs

