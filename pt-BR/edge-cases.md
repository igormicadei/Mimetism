# Arranjos e compatibilidade

## Pixels físicos e escala de tela

Uma tela é descrita por limites da área de trabalho com sinal, DPI, rotação, indicação de tela principal e digitalizadores opcionais. Coordenadas negativas podem ser válidas quando um monitor fica à esquerda ou acima do principal. DPI é o valor efetivo da escala, com 96 correspondendo a 100%. Use o comando layout ou o SDK para obter as posições físicas sem derivá-las das coordenadas lógicas da interface.

O arranjo de captura registra posições, resolução, escala e contatos suportados. Cobertura e ajuste distinguem tela única de várias telas. Exercícios de mouse entre telas precisam de uma rota por limites adjacentes da área de trabalho. Contatos coordenados permanecem na mesma tela por gesto. Um perfil pode corresponder a um arranjo salvo compatível apenas quando contém condições ajustadas adequadas. Use o arranjo gravado ou um arranjo atual compatível ao gerar ou reproduzir coordenadas.

## Validação e limites dos planos

- Uma sequência permite até 100.000 eventos e no máximo 30 minutos. Os eventos ficam em ordem de t_us e usam seq a partir de zero.
- Um pressionamento deve corresponder a uma soltura. Use fases aceitas para cada contato, informe um quadro completo por atualização e encerre sem entradas pressionadas.
- Atalhos simultâneos exigem códigos de varredura físicos. Teclas Unicode carregam unidades UTF-16. O planejador de texto produz as unidades e os pares necessários.
- A geometria de telas salva, o foco da janela de destino e as permissões de entrada do Windows são importantes para reprodução real. Uma simulação verifica estrutura e agendamento independentemente do desktop.

## Fontes

- src/model.rs
- src/training.rs
- src/timeline.rs
- src/platform/win.rs
- src/platform/player.rs

