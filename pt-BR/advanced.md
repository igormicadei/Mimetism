# Receitas e gestos

## Campos e ações da receita

Defina seed como um inteiro sem sinal de 64 bits e actions como uma lista ordenada de 1 a 256 passos. O campo layout contém o arranjo de telas para planos com coordenadas. Defina mouse_start como a posição inicial para movimentos do mouse em direção a um alvo. Insira wait entre passos quando o aplicativo de destino precisar de tempo para se atualizar.

| Ação | Campos e comportamento |
| --- | --- |
| wait | ms adiciona uma pausa em milissegundos. |
| mouse_move | target é um retângulo. O planejador varia a aproximação conforme a distância e o tamanho. |
| click | target com button opcional (left por padrão), count (1 ou 2), hold_ms e follow. Os modos de follow são off, settle para um pequeno deslocamento ou park com um retângulo de destino. |
| mouse_drag / mouse_button | O arraste usa retângulos from e to e um button opcional. Uma ação de botão avulsa usa button e down. |
| scroll | delta não nulo com sinal por pulso. target, horizontal e pulses (1 a 32) são opcionais. O incremento padrão da roda no Windows é de 120 unidades. |
| key_tap / key_press | Informe key e hold_ms opcional para um toque, ou key e down para pressionar ou soltar separadamente. |
| chord | De duas a oito teclas físicas por código de varredura em keys, com hold_ms opcional. As teclas são soltas em ordem inversa. |
| type_text | text com mistakes, correction, keyboard_layout, mistake_characters e language opcionais. |
| touch_tap | point, count opcional (1 ou 2) e hold_ms opcional. |
| touch_stroke | Pontos from e to, duration_ms e flick opcional. |
| two_finger | center, span_px, duration_ms e translation, scale e degrees opcionais. Escala abaixo de 1 fecha a pinça, acima de 1 expande. Graus positivos giram no sentido horário nas coordenadas da tela. |

Use pixels físicos da área de trabalho com sinal. As bordas direita e inferior do retângulo são exclusivas. Os contatos de um gesto de toque devem ficar na mesma tela. Para combinar dispositivos, defina a ordem das ações. Por exemplo, clique em um campo conhecido, aguarde o foco e digite.

## Controle os erros de digitação

| Configuração | Comportamento |
| --- | --- |
| mistakes: false | Texto exato com tempos variáveis, mesmo quando correction existe. |
| mistakes: true | Erros e correções com semente. Uma correction explícita tem precedência sobre erros automáticos. |
| mistakes omitido | Texto exato por padrão. Uma correction fornecida ainda é aplicada. |
| keyboard_layout | us (padrão), abnt2 ou azerty francês tradicional. O planejador usa teclas próximas e relações com Shift, como = no lugar de +. |
| mistake_characters | any (padrão), letters ou numbers. Numbers limita o erro a dígitos ASCII. O filtro também valida caracteres errados no roteiro. |
| language | en, pt-BR ou fr ativa uma pequena lista interna de palavras próximas. Omita para usar apenas erros de teclas e omissões. |

Erros automáticos incluem substituição por tecla próxima ou teclas pressionadas em sobreposição, Shift ausente ou excedente, caracteres omitidos e substituição por palavra próxima quando ativada. O planejador pode continuar digitando antes de pausar e apagar com Backspace. A pausa adicional da correção é de 140–380 ms para erros de tecla, 260–650 ms para omissões e 380–900 ms para substituições de palavras. Textos curtos podem terminar sem erros para a semente escolhida.

Experimente erros com semente em um campo de dígitos ASCII

```json
{
  "seed": 7,
  "actions": [
    {
      "action": "type_text",
      "text": "734900182674509123",
      "mistakes": true,
      "keyboard_layout": "abnt2",
      "mistake_characters": "numbers"
    }
  ]
}
```

Exemplo de erro com correção programada

```json
{
  "after_chars": 4,
  "wrong_ascii": "zx",
  "pause_ms": 350
}
```

after_chars conta pontos de código Unicode no texto esperado. wrong_ascii aceita de 1 a 12 caracteres ASCII imprimíveis sem espaços. O planejador os insere, aguarda, apaga com Backspace e retoma a digitação. Use um campo que aceite entradas Unicode e Backspace para observar o texto final esperado.

## Fontes

- src/planner.rs
- src/planner/typing.rs
- src/timeline.rs
- tests/timeline.rs

