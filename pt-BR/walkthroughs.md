# Capturar dados

## Crie ou retome uma coleção

1. Abra Collect data. Em Collection, selecione New collection ou uma coleção existente. Use Full screen ou F11 para ampliar o painel.
2. Para uma nova coleção, escolha Single display, Multiple displays ou Both setups. Use os botões de grupos para alterar a seleção e clique nas linhas individuais para ajustar os exercícios e as telas.
3. Escolha Practice para três rodadas que ficam fora da contagem. Escolha Start level ou Resume collection para salvar rodadas.
4. Leia a instrução ao lado do alvo e interaja no seu ritmo habitual. Na prática de apontar, deixe o cursor sobre o marcador inicial até aparecer o próximo sinal.

![Prática de apontar em tela cheia com marcador inicial](../assets/practice.png)

A arena de prática coloca a instrução perto do alvo e mantém Pause no canto superior direito.

## Pratique os grupos de exercícios

- Mouse. Siga a instrução junto ao alvo para clicar, ler, dar um clique duplo ou segurar. Arraste o bloco até o contorno ou use a roda indicada para encontrar o item solicitado. Depois de clicar, mova ou descanse a mão como faria normalmente.
- Digitação. Copie ou edite a frase e envie. As correções naturais são registradas durante a rodada.
- Toque. Use a quantidade de dedos indicada nos toques, pressões, arrastes, deslizes, pinças, rotações ou transformações. A tela ativa precisa reconhecer contatos simultâneos suficientes.
- Entradas mistas. Selecione a opção solicitada na lista suspensa ou use o dispositivo indicado para focar o campo antes de digitar.

## Verifique a cobertura, pare e continue depois

1. Veja no painel de progresso e em Coverage quais exercícios e regiões ainda faltam. Cada nível contém 20 rodadas aproveitáveis quando ainda há desafios suficientes.
2. Pressione Esc ou escolha Pause durante uma rodada para voltar ao painel. Escolha Save and exit e abra a mesma coleção quando quiser continuar.
3. Escolha Finish quando disponível para parar ao atingir a meta inicial de calibração ou continue coletando. Use Export para gerar uma cópia em JSON Lines e Data folder para localizar os arquivos. Delete remove permanentemente a coleção selecionada após a confirmação.

A meta de cobertura depende dos exercícios e da disposição das telas. Point and click prevê 150 rodadas aproveitáveis em tela única, 60 em cada tela selecionada em um arranjo com vários monitores e 30 para cada cruzamento elegível por direção. Um cruzamento também exige 20 rodadas reconhecidas. As zonas dos exercícios de apontar e tocar abrangem o centro, as bordas e os cantos. O toque é limitado à área do digitalizador e ao número de contatos suportados.

Rodadas aproveitáveis e reconhecidas são contadas separadamente. Um erro devidamente capturado pode contribuir para a cobertura, mas fica fora da cota de rodadas reconhecidas. Rodadas de prática e interrompidas ficam fora das contagens. Disposição, limites, DPI e rotação influenciam a cobertura. Para gravar a outra parte de uma coleção Both setups, configure no Windows o arranjo desejado.

## Dados da coleção e tempos

O caminho padrão das coleções é %LOCALAPPDATA%\\Mimetism\\Collections. Se a nova pasta não existir, uma pasta antiga HumanInteraction é usada quando disponível. Mude o diretório raiz com --data-dir, data_dir no Python ou dataDir no Node.js. Mantenha apenas um gravador por diretório raiz e faça uma cópia da coleção antes de excluí-la ou compartilhar dados.

O manifesto armazena os exercícios e a configuração escolhidos. Arquivos de sessão armazenam a origem do relógio, a geometria das telas e as configurações de entrada. Os arquivos JSON Lines de cada rodada contêm o sinal, o resultado e os eventos ordenados, incluindo dados de dispositivos e edições de texto durante os exercícios. A captura se limita à rodada ativa nas janelas do jogo. O tempo do sinal é uma estimativa baseada no envio da pintura da interface. Movimento bruto e posição em pixels do cursor são campos separados.

## Fontes

- src/platform/mod.rs
- src/platform/paint.rs
- src/platform/paint/dashboard.rs
- src/platform/game.rs
- src/model.rs
- src/storage.rs

