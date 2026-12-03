# API Python e Node.js

## Configuração do cliente

Importe Mimetism e MimetismError de mimetism. O cliente Python recebe data_dir e executable como parâmetros nomeados. O construtor Node.js recebe um objeto opcional com dataDir e executable. Caminhos relativos são resolvidos a partir do diretório atual do chamador. As chamadas são síncronas em Python e retornam promessas em Node.js, exceto launchApp. Os métodos usam o runtime Windows incluído. Erros do runtime chegam como MimetismError.

Os tipos Recipe, Layout, de modelos e de relatórios ficam em mimetism.types no Python e são exportados por mimetism no TypeScript. Os campos JSON usam snake_case nos dois SDKs. Em Node.js, use bigint para sementes acima de Number.MAX_SAFE_INTEGER e savePlan para salvar sem perda de precisão.

## Coleções e modelos

| Python | Node.js | Resultado e requisitos |
| --- | --- | --- |
| launch_app() | launchApp() | Abre o aplicativo. Retorna Popen no Python ou um AppProcess com pid e wait() no Node.js. |
| list_collections() | listCollections() | Manifestos das coleções no diretório escolhido. |
| create_collection(name, options) | createCollection(name, options) | Novo manifesto. As opções incluem setup (single, multi ou both), tasks e um mapa de seleção de telas por arranjo. Use {} para a seleção padrão. |
| collection(id) | collection(id) | Manifesto, sessões, contagens, auditoria e avisos de recuperação. |
| export_collection(id, path) | exportCollection(id, path) | Grava a coleção em JSON Lines. |
| train_mouse(id) | trainMouse(id) | Ajusta e salva o perfil. Retorna informações do modelo e auditoria. |
| mouse_model(model, layout=…) | mouseModel(model, { layout }) | Metadados do modelo e condições candidatas quando um arranjo é informado. |
| plan_mouse(model, target) | planMouse(model, target) | Uma sequência de mouse ajustada. Veja a geometria do alvo no guia de treino. |
| validate_mouse(model, layout=…, rounds=…, seed=…) | validateMouse(model, { layout, rounds, seed }) | Resultados simulados e um PlanBundle. De 1 a 50 rodadas, 5 por padrão. Usa o arranjo atual por padrão. |
| saved_inference_plans(id, layout=…) | savedInferencePlans(id, { layout }) | PlanBundle de uma execução salva. Informe um arranjo compatível para uma execução antiga sem arranjo. |

Os IDs vêm da criação ou listagem de coleções. Um ModelSource aceita {"kind":"collection","collection_id":"…"} ou {"kind":"file","path":"mouse-model.json"}. A criação de coleção e o treino adquirem a trava de escrita do diretório de dados. Feche o aplicativo que usa esse diretório antes de qualquer uma das operações.

## Planos e reprodução

| Python | Node.js | Resultado e requisitos |
| --- | --- | --- |
| layout() | layout() | Retrato das telas e dos digitalizadores do Windows. |
| cursor_position() | cursorPosition() | Posição atual do cursor em pixels físicos. |
| example_recipe() | exampleRecipe() | Receita editável para a tela principal atual. |
| plan(recipe) | plan(recipe) | Timeline de referência validada a partir de uma Recipe com semente. |
| load_plan(path) | loadPlan(path) | Lê e valida uma Timeline ou um PlanBundle. |
| save_plan(plan, path) | savePlan(plan, path) | Valida e grava uma Timeline ou um PlanBundle. |
| inspect(plan, round=…) | inspect(plan, { round }) | Lista de PlanSummary para as rodadas selecionadas. |
| dry_run(plan, round=…) | dryRun(plan, { round }) | PlaybackReport com relógio virtual. Selecione a rodada de um pacote com várias rodadas. |
| play(plan, window_title=…, round=…, cancel=…) | play(plan, { windowTitle, round, signal }) | PlaybackReport de uma janela em primeiro plano. Use threading.Event ou AbortSignal para cancelamento cooperativo. |

Os três últimos métodos aceitam um objeto Plan ou um caminho para um arquivo JSON. A seleção da rodada começa em um. Os relatórios de simulação e reprodução distinguem completed, cancelled e failed. Uma solicitação inválida ou uma precondição pode gerar um erro do SDK antes de criar um relatório.

## Perfis pessoais

Chame profile(request) em qualquer SDK para treinar, importar, exportar, consultar ou planejar com um perfil pessoal. Comandos de transferência retornam ProfileInfo com dispositivo, ID da coleção, instante do ajuste e quantidade de rodadas. Uma solicitação plan retorna uma Timeline.

[Veja os campos da solicitação de perfil](profiles.md)

## Módulos, classes, métodos e funções

### packages/python/src/mimetism/__init__.py:1 — <module>

Assinatura e localização

```python
packages/python/src/mimetism/__init__.py
```

Importações públicas do SDK Python do Mimetism.

### packages/python/src/mimetism/client.py:1 — <module>

Assinatura e localização

```python
packages/python/src/mimetism/client.py
```

Cliente Python para o executável Mimetism e seu protocolo de solicitações.

### packages/python/src/mimetism/client.py:39 — MimetismError

Assinatura e localização

```python
class MimetismError(RuntimeError)
```

O runtime Windows falhou ao iniciar, recusou uma solicitação ou retornou uma resposta inválida.

### packages/python/src/mimetism/client.py:46 — Mimetism

Assinatura e localização

```python
class Mimetism
```

Use o runtime Windows com caminhos resolvidos a partir do diretório atual do chamador.

### packages/python/src/mimetism/client.py:52 — Mimetism.__init__

Assinatura e localização

```python
__init__(self, *, data_dir: PathInput | None=None, executable: PathInput | None=None)
```

Configure um diretório opcional de coleções e um executável alternativo. O padrão é o runtime Windows incluído no pacote.

### packages/python/src/mimetism/client.py:65 — Mimetism._command

Assinatura e localização

```python
_command(self, *args: str) -> list[str]
```

Verifique se o executável existe no Windows antes de preparar a chamada do subprocesso.

### packages/python/src/mimetism/client.py:76 — Mimetism.launch_app

Assinatura e localização

```python
launch_app(self) -> subprocess.Popen[bytes]
```

Abra o ambiente de captura, treino de mouse e inferência. Retorne um identificador do processo sem aguardar o encerramento.

### packages/python/src/mimetism/client.py:92 — Mimetism._request

Assinatura e localização

```python
_request(self, op: str, *, cancel: Event | None=None, **params: object) -> Any
```

Envie uma solicitação de protocolo a um processo filho e decodifique o resultado. Mantenha a entrada da reprodução aberta para cancelamento.

### packages/python/src/mimetism/client.py:145 — Mimetism._play_request

Assinatura e localização

```python
_play_request(child: subprocess.Popen, payload: bytes, cancel: Event | None) -> bytes
```

Aguarde a resposta da reprodução e feche a entrada quando houver sinal de cancelamento.

### packages/python/src/mimetism/client.py:173 — Mimetism.list_collections

Assinatura e localização

```python
list_collections(self) -> list[CollectionManifest]
```

Liste os manifestos no diretório de dados configurado ou padrão do Windows.

### packages/python/src/mimetism/client.py:180 — Mimetism.create_collection

Assinatura e localização

```python
create_collection(self, name: str, options: CollectionOptions) -> CollectionManifest
```

Crie uma coleção com o nome, exercícios e arranjo de telas informados. Retorne seu manifesto.

### packages/python/src/mimetism/client.py:191 — Mimetism.collection

Assinatura e localização

```python
collection(self, collection_id: str) -> CollectionInfo
```

Leia uma coleção por ID e retorne manifesto, sessões, contagens e auditoria.

### packages/python/src/mimetism/client.py:200 — Mimetism.export_collection

Assinatura e localização

```python
export_collection(self, collection_id: str, path: PathInput) -> None
```

Grave a coleção selecionada em um arquivo JSON Lines no caminho informado.

### packages/python/src/mimetism/client.py:212 — Mimetism.profile

Assinatura e localização

```python
profile(self, request: ProfileRequest) -> ProfileInfo | Timeline
```

Treine, importe, exporte, consulte ou use um perfil pessoal de entrada.

### packages/python/src/mimetism/client.py:219 — Mimetism.train_mouse

Assinatura e localização

```python
train_mouse(self, collection_id: str) -> ModelInfo
```

Ajuste um perfil de mouse a partir da coleção, salve-o e retorne os metadados.

### packages/python/src/mimetism/client.py:228 — Mimetism.mouse_model

Assinatura e localização

```python
mouse_model(self, model: ModelSource, *, layout: Layout | None=None) -> ModelInfo
```

Leia os metadados do perfil. Ao informar um arranjo, retorne também as condições ajustadas disponíveis para ele.

### packages/python/src/mimetism/client.py:239 — Mimetism.plan_mouse

Assinatura e localização

```python
plan_mouse(self, model: ModelSource, target: MouseTarget) -> Timeline
```

Gere uma sequência de mouse ajustada a partir de um modelo e de um alvo em pixels físicos.

### packages/python/src/mimetism/client.py:248 — Mimetism.validate_mouse

Assinatura e localização

```python
validate_mouse(self, model: ModelSource, *, layout: Layout | None=None, rounds: int | None=None, seed: int | None=None) -> MouseValidation
```

Avalie de 1 a 50 rodadas com semente pelas regras do jogo e retorne resultados e planos.

### packages/python/src/mimetism/client.py:269 — Mimetism.saved_inference_plans

Assinatura e localização

```python
saved_inference_plans(self, collection_id: str, *, layout: Layout | None=None) -> PlanBundle
```

Leia as sequências de validação salvas. Informe um arranjo compatível para recuperar um relatório antigo.

### packages/python/src/mimetism/client.py:283 — Mimetism.layout

Assinatura e localização

```python
layout(self) -> Layout
```

Leia a geometria, a escala e os recursos de toque das telas atuais do Windows.

### packages/python/src/mimetism/client.py:290 — Mimetism.cursor_position

Assinatura e localização

```python
cursor_position(self) -> Point
```

Leia a posição do cursor em pixels físicos com sinal.

### packages/python/src/mimetism/client.py:297 — Mimetism.example_recipe

Assinatura e localização

```python
example_recipe(self) -> Recipe
```

Crie uma receita de referência editável para a tela principal atual.

### packages/python/src/mimetism/client.py:304 — Mimetism.plan

Assinatura e localização

```python
plan(self, recipe: Recipe) -> Timeline
```

Gere uma sequência validada a partir de uma receita ordenada com semente.

### packages/python/src/mimetism/client.py:311 — Mimetism.load_plan

Assinatura e localização

```python
load_plan(self, path: PathInput) -> Plan
```

Leia e valide uma sequência ou um pacote de um arquivo JSON.

### packages/python/src/mimetism/client.py:318 — Mimetism.save_plan

Assinatura e localização

```python
save_plan(self, plan: Plan, path: PathInput) -> None
```

Valide e grave uma sequência de eventos ou um pacote em arquivo JSON.

### packages/python/src/mimetism/client.py:325 — Mimetism.inspect

Assinatura e localização

```python
inspect(self, plan: Plan | PathInput, *, round: int | None=None) -> list[PlanSummary]
```

Resuma todos os planos da entrada ou selecione um pelo número de rodada a partir de um.

### packages/python/src/mimetism/client.py:334 — Mimetism.dry_run

Assinatura e localização

```python
dry_run(self, plan: Plan | PathInput, *, round: int | None=None) -> PlaybackReport
```

Execute uma sequência com relógio virtual e retorne o relatório sem enviar entradas ao desktop.

### packages/python/src/mimetism/client.py:343 — Mimetism.play

Assinatura e localização

```python
play(self, plan: Plan | PathInput, *, window_title: str, round: int | None=None, cancel: Event | None=None) -> PlaybackReport
```

Envie uma sequência à janela Windows identificada em primeiro plano. Sinalize cancelamento para parar e tentar soltar entradas ativas.

### packages/python/src/mimetism/client.py:364 — _plan_source

Assinatura e localização

```python
_plan_source(plan: Plan | PathInput) -> Plan | str
```

Passe um plano em memória ou converta um valor de caminho em texto.

### packages/python/src/mimetism/types.py:1 — <module>

Assinatura e localização

```python
packages/python/src/mimetism/types.py
```

Contratos públicos de receitas, arranjos, eventos, coleções e modelos compartilhados com o runtime.

### packages/python/src/mimetism/types.py:40 — Point

Assinatura e localização

```python
class Point(TypedDict)
```

Uma posição no desktop em pixels físicos com sinal.

### packages/python/src/mimetism/types.py:49 — Rect

Assinatura e localização

```python
class Rect(TypedDict)
```

Limites em pixels físicos com bordas direita e inferior exclusivas.

### packages/python/src/mimetism/types.py:60 — Digitizer

Assinatura e localização

```python
class Digitizer(TypedDict)
```

Mapeamento do digitalizador em HIMETRIC e coordenadas do desktop com sua capacidade de contatos simultâneos.

### packages/python/src/mimetism/types.py:71 — Display

Assinatura e localização

```python
class Display(TypedDict)
```

Geometria, DPI, rotação, frequência e digitalizadores de uma tela do Windows.

### packages/python/src/mimetism/types.py:86 — Layout

Assinatura e localização

```python
class Layout(TypedDict)
```

Retrato do arranjo com a contagem de saídas do Windows e a geometria de cada tela.

### packages/python/src/mimetism/types.py:95 — ScanKey

Assinatura e localização

```python
class ScanKey(TypedDict)
```

Um código de varredura físico do Windows com indicador opcional de tecla estendida.

### packages/python/src/mimetism/types.py:105 — UnicodeKey

Assinatura e localização

```python
class UnicodeKey(TypedDict)
```

Uma unidade UTF-16 enviada como evento de tecla Unicode no Windows.

### packages/python/src/mimetism/types.py:117 — Correction

Assinatura e localização

```python
class Correction(TypedDict)
```

Uma inserção e correção programadas após um deslocamento em pontos de código Unicode.

### packages/python/src/mimetism/types.py:127 — Park

Assinatura e localização

```python
class Park(TypedDict)
```

Afaste o cursor do alvo clicado em direção a outro retângulo.

### packages/python/src/mimetism/types.py:136 — Settle

Assinatura e localização

```python
class Settle(TypedDict)
```

Selecione um pequeno deslocamento após o clique ou desative o movimento posterior.

### packages/python/src/mimetism/types.py:144 — Click

Assinatura e localização

```python
class Click(TypedDict)
```

Aproxime-se de um retângulo e clique, dê clique duplo ou segure o botão selecionado.

### packages/python/src/mimetism/types.py:157 — Wait

Assinatura e localização

```python
class Wait(TypedDict)
```

Pause os eventos seguintes da receita por uma duração em milissegundos.

### packages/python/src/mimetism/types.py:166 — MouseMove

Assinatura e localização

```python
class MouseMove(TypedDict)
```

Aproxime-se de um retângulo a partir da posição planejada do cursor.

### packages/python/src/mimetism/types.py:186 — MousePress

Assinatura e localização

```python
class MousePress(TypedDict)
```

Agende um pressionamento ou uma soltura do botão de mouse indicado.

### packages/python/src/mimetism/types.py:196 — Scroll

Assinatura e localização

```python
class Scroll(TypedDict)
```

Emita incrementos de roda com sinal, opcionalmente após mover para um alvo.

### packages/python/src/mimetism/types.py:208 — KeyTap

Assinatura e localização

```python
class KeyTap(TypedDict)
```

Pressione e solte um código de varredura ou unidade Unicode com duração opcional.

### packages/python/src/mimetism/types.py:218 — KeyPress

Assinatura e localização

```python
class KeyPress(TypedDict)
```

Agende um evento de pressão ou soltura para a tecla indicada.

### packages/python/src/mimetism/types.py:228 — Chord

Assinatura e localização

```python
class Chord(TypedDict)
```

Pressione teclas físicas em ordem e solte-as na ordem inversa.

### packages/python/src/mimetism/types.py:238 — TypeText

Assinatura e localização

```python
class TypeText(TypedDict)
```

Envie texto Unicode temporizado com erros e correções opcionais com semente ou roteiro.

### packages/python/src/mimetism/types.py:252 — TouchTap

Assinatura e localização

```python
class TouchTap(TypedDict)
```

Planeje um ou dois toques em um ponto físico da tela.

### packages/python/src/mimetism/types.py:275 — TwoFinger

Assinatura e localização

```python
class TwoFinger(TypedDict)
```

Desloque, redimensione ou gire um par de contatos durante o período informado.

### packages/python/src/mimetism/types.py:306 — Recipe

Assinatura e localização

```python
class Recipe(TypedDict)
```

Lista de ações com semente e campos opcionais de arranjo de telas e posição inicial do cursor.

### packages/python/src/mimetism/types.py:317 — Contact

Assinatura e localização

```python
class Contact(TypedDict)
```

ID e fase de um contato com posição, área opcional, pressão e orientação.

### packages/python/src/mimetism/types.py:330 — EventKind

Assinatura e localização

```python
class EventKind(TypedDict)
```

Dados do evento de mouse, teclado ou quadro completo de toque.

### packages/python/src/mimetism/types.py:345 — Event

Assinatura e localização

```python
class Event(EventKind)
```

Um evento com tempo em microssegundos e índice de sequência a partir de zero.

### packages/python/src/mimetism/types.py:359 — Generator

Assinatura e localização

```python
class Generator(TypedDict)
```

Origem de uma sequência de referência ou de um perfil ajustado.

### packages/python/src/mimetism/types.py:372 — Timeline

Assinatura e localização

```python
class Timeline(TypedDict)
```

Sequência versionada de eventos com semente, origem e retrato opcional das telas.

### packages/python/src/mimetism/types.py:384 — PlanBundle

Assinatura e localização

```python
class PlanBundle(TypedDict)
```

Contêiner versionado de uma ou mais sequências independentes.

### packages/python/src/mimetism/types.py:396 — PlanSummary

Assinatura e localização

```python
class PlanSummary(TypedDict)
```

Totais de eventos, duração, semente e origem de uma sequência.

### packages/python/src/mimetism/types.py:411 — Dispatch

Assinatura e localização

```python
class Dispatch(TypedDict)
```

Resultado de envio com tempos planejado, tentado e finalizado em microssegundos.

### packages/python/src/mimetism/types.py:423 — Cleanup

Assinatura e localização

```python
class Cleanup(TypedDict)
```

Soltura tentada ao encerrar uma execução, com aceitação e erro opcional.

### packages/python/src/mimetism/types.py:433 — PlaybackReport

Assinatura e localização

```python
class PlaybackReport(TypedDict)
```

Estado da execução, tempo decorrido, tempos de envio e resultados de limpeza.

### packages/python/src/mimetism/types.py:445 — CollectionOptions

Assinatura e localização

```python
class CollectionOptions(TypedDict)
```

Arranjo alvo, nomes dos exercícios e seleção opcional de telas por arranjo.

### packages/python/src/mimetism/types.py:455 — CollectionManifest

Assinatura e localização

```python
class CollectionManifest(TypedDict)
```

ID da coleção, instante de criação, opções de captura e versões de armazenamento.

### packages/python/src/mimetism/types.py:468 — CaptureSession

Assinatura e localização

```python
class CaptureSession(TypedDict)
```

Metadados da sessão com a origem do contador de desempenho do Windows e o retrato das telas.

### packages/python/src/mimetism/types.py:485 — Audit

Assinatura e localização

```python
class Audit(TypedDict)
```

Contagens para auditar candidatas ao ajuste, amostras bem-sucedidas, erros, exclusões e movimentos após cliques.

### packages/python/src/mimetism/types.py:502 — CollectionInfo

Assinatura e localização

```python
class CollectionInfo(TypedDict)
```

Manifesto, sessões de captura, totais aproveitáveis e reconhecidos e avisos de recuperação.

### packages/python/src/mimetism/types.py:516 — CollectionModel

Assinatura e localização

```python
class CollectionModel(TypedDict)
```

Selecione um modelo ajustado pelo ID da coleção.

### packages/python/src/mimetism/types.py:525 — ModelFile

Assinatura e localização

```python
class ModelFile(TypedDict)
```

Selecione um arquivo JSON independente de modelo ajustado.

### packages/python/src/mimetism/types.py:537 — Holdout

Assinatura e localização

```python
class Holdout(TypedDict)
```

Contagem de aproximações avaliadas, erros absolutos médios em milissegundos e trajetórias comparadas.

### packages/python/src/mimetism/types.py:553 — ModelInfo

Assinatura e localização

```python
class ModelInfo(TypedDict)
```

Origem do perfil ajustado, auditoria, métricas de validação e dados do arranjo salvo.

### packages/python/src/mimetism/types.py:568 — ScrollList

Assinatura e localização

```python
class ScrollList(TypedDict)
```

Índice do item de rolagem, altura da linha e deslocamento máximo em pixels físicos.

### packages/python/src/mimetism/types.py:578 — MouseTarget

Assinatura e localização

```python
class MouseTarget(TypedDict)
```

Exercício de mouse ajustado, semente, início, alvo e geometria ou tempo do exercício.

### packages/python/src/mimetism/types.py:596 — ValidationRound

Assinatura e localização

```python
class ValidationRound(TypedDict)
```

Resultado das regras do jogo e contagens de eventos de uma rodada simulada.

### packages/python/src/mimetism/types.py:608 — MouseValidation

Assinatura e localização

```python
class MouseValidation(TypedDict)
```

Arranjo, instante do modelo, resultados por rodada e pacote de planos gerado.

### packages/python/src/mimetism/types.py:619 — _ProfileOptions

Assinatura e localização

```python
class _ProfileOptions(TypedDict)
```

Dispositivo do perfil e diretório opcional de coleções.

### packages/python/src/mimetism/types.py:628 — TrainProfile

Assinatura e localização

```python
class TrainProfile(_ProfileOptions)
```

Treine com uma coleção e um perfil base opcional.

### packages/python/src/mimetism/types.py:638 — ImportProfile

Assinatura e localização

```python
class ImportProfile(_ProfileOptions)
```

Instale um perfil salvo em uma coleção.

### packages/python/src/mimetism/types.py:648 — ExportProfile

Assinatura e localização

```python
class ExportProfile(_ProfileOptions)
```

Grave o perfil escolhido em um arquivo portátil.

### packages/python/src/mimetism/types.py:658 — InspectProfile

Assinatura e localização

```python
class InspectProfile(_ProfileOptions)
```

Consulte os metadados do perfil escolhido.

### packages/python/src/mimetism/types.py:667 — PlanProfile

Assinatura e localização

```python
class PlanProfile(_ProfileOptions)
```

Planeje com um perfil de teclado ou toque.

### packages/python/src/mimetism/types.py:680 — ProfileInfo

Assinatura e localização

```python
class ProfileInfo(TypedDict)
```

Dispositivo, origem, tempo de ajuste e quantidade de rodadas do perfil.

### packages/typescript/src/index.ts:1 — <module>

Assinatura e localização

```text
<module>
```

Cliente Node.js para planejamento, gestão de capturas, validação de modelos e reprodução no Windows.

### packages/typescript/src/index.ts:27 — encode

Assinatura e localização

```text
function encode(value: unknown): string
```

Converta a solicitação em JSON preservando inteiros grandes e rejeitando números não finitos.

### packages/typescript/src/index.ts:44 — decode

Assinatura e localização

```text
function decode(text: string): unknown
```

Decodifique literais inteiros além do limite seguro do JavaScript como bigint.

### packages/typescript/src/index.ts:58 — MimetismError

Assinatura e localização

```text
export class MimetismError extends Error
```

O runtime Windows falhou ao iniciar, recusou uma solicitação ou retornou uma resposta inválida.

### packages/typescript/src/index.ts:63 — MimetismError.constructor

Assinatura e localização

```text
constructor(message: string, options?: ErrorOptions)
```

Crie um erro do SDK e preserve uma causa subjacente opcional.

### packages/typescript/src/index.ts:73 — ClientOptions

Assinatura e localização

```text
export interface ClientOptions
```

Substituições opcionais para o executável nativo e o diretório raiz de coleções.

### packages/typescript/src/index.ts:78 — RoundOptions

Assinatura e localização

```text
export interface RoundOptions
```

Seleção opcional a partir de um em um pacote de planos.

### packages/typescript/src/index.ts:83 — PlaybackSignal

Assinatura e localização

```text
export interface PlaybackSignal
```

Ganchos compatíveis com AbortSignal para cancelamento cooperativo da reprodução.

### packages/typescript/src/index.ts:89 — PlaybackSignal.addEventListener

Assinatura e localização

```text
addEventListener(type: "abort", listener: () => void, options?: { once?: boolean }): void
```

Cadastre ou remova o ouvinte de um sinal opcional de cancelamento da reprodução.

### packages/typescript/src/index.ts:94 — PlaybackSignal.removeEventListener

Assinatura e localização

```text
removeEventListener(type: "abort", listener: () => void): void
```

Cadastre ou remova o ouvinte de um sinal opcional de cancelamento da reprodução.

### packages/typescript/src/index.ts:100 — PlayOptions

Assinatura e localização

```text
export interface PlayOptions extends RoundOptions
```

Título da janela em primeiro plano, rodada opcional e sinal opcional de cancelamento.

### packages/typescript/src/index.ts:105 — ValidationOptions

Assinatura e localização

```text
export interface ValidationOptions
```

Arranjo, tamanho do lote e semente opcionais para validar o ajuste de mouse.

### packages/typescript/src/index.ts:110 — AppProcess

Assinatura e localização

```text
export interface AppProcess
```

ID do processo e espera assíncrona para o ambiente aberto.

### packages/typescript/src/index.ts:116 — AppProcess.wait

Assinatura e localização

```text
wait(): Promise<number | null>
```

Aguarde o fim do ambiente e retorne seu código de saída ou null se encerrado por sinal.

### packages/typescript/src/index.ts:123 — Response

Assinatura e localização

```text
type Response<T> =
  | { protocol_version: number; ok: true; result: T }
  | { protocol_version: number; ok: false; error: string }
```

Envelope interno de uma resposta do protocolo nativo com resultado ou erro.

### packages/typescript/src/index.ts:131 — Mimetism

Assinatura e localização

```text
export class Mimetism
```

Use o runtime Windows com caminhos resolvidos a partir do diretório atual do chamador.

### packages/typescript/src/index.ts:139 — Mimetism.constructor

Assinatura e localização

```text
constructor(options: ClientOptions = {})
```

Configure um diretório opcional de coleções e um executável alternativo. O padrão é o runtime Windows incluído no pacote.

### packages/typescript/src/index.ts:150 — Mimetism.command

Assinatura e localização

```text
private command(): string
```

Verifique se o executável existe no Windows antes de preparar a chamada do subprocesso.

### packages/typescript/src/index.ts:162 — Mimetism.launchApp

Assinatura e localização

```text
launchApp(): AppProcess
```

Abra o ambiente de captura, treino de mouse e inferência. Retorne um identificador do processo sem aguardar o encerramento.

### packages/typescript/src/index.ts:176 — Mimetism.launchApp.wait

Assinatura e localização

```text
async wait()
```

Aguarde o fim do ambiente e retorne seu código de saída ou null se encerrado por sinal.

### packages/typescript/src/index.ts:191 — Mimetism.request

Assinatura e localização

```text
private async request<T>(op: string, params: Record<string, unknown> = {}, signal?: PlaybackSignal): Promise<T>
```

Envie uma solicitação de protocolo a um processo filho e decodifique o resultado. Mantenha a entrada da reprodução aberta para cancelamento.

### packages/typescript/src/index.ts:204 — Mimetism.request.cancel

Assinatura e localização

```text
const cancel = () => void
```

Feche a entrada do processo filho para solicitar limpeza e encerramento da reprodução.

### packages/typescript/src/index.ts:241 — Mimetism.listCollections

Assinatura e localização

```text
listCollections(): Promise<CollectionManifest[]>
```

Liste os manifestos no diretório de dados configurado ou padrão do Windows.

### packages/typescript/src/index.ts:249 — Mimetism.createCollection

Assinatura e localização

```text
createCollection(name: string, options: CollectionOptions): Promise<CollectionManifest>
```

Crie uma coleção com o nome, exercícios e arranjo de telas informados. Retorne seu manifesto.

### packages/typescript/src/index.ts:257 — Mimetism.collection

Assinatura e localização

```text
collection(collectionId: string): Promise<CollectionInfo>
```

Leia uma coleção por ID e retorne manifesto, sessões, contagens e auditoria.

### packages/typescript/src/index.ts:265 — Mimetism.exportCollection

Assinatura e localização

```text
exportCollection(collectionId: string, path: string): Promise<void>
```

Grave a coleção selecionada em um arquivo JSON Lines no caminho informado.

### packages/typescript/src/index.ts:273 — Mimetism.profile

Assinatura e localização

```text
profile(request: ProfileRequest): Promise<ProfileInfo | Timeline>
```

Treine, importe, exporte, consulte ou use um perfil pessoal de entrada.

### packages/typescript/src/index.ts:281 — Mimetism.trainMouse

Assinatura e localização

```text
trainMouse(collectionId: string): Promise<ModelInfo>
```

Ajuste um perfil de mouse a partir da coleção, salve-o e retorne os metadados.

### packages/typescript/src/index.ts:289 — Mimetism.mouseModel

Assinatura e localização

```text
mouseModel(model: ModelSource, options: { layout?: Layout } = {}): Promise<ModelInfo>
```

Leia os metadados do perfil. Ao informar um arranjo, retorne também as condições ajustadas disponíveis para ele.

### packages/typescript/src/index.ts:297 — Mimetism.planMouse

Assinatura e localização

```text
planMouse(model: ModelSource, target: MouseTarget): Promise<Timeline>
```

Gere uma sequência de mouse ajustada a partir de um modelo e de um alvo em pixels físicos.

### packages/typescript/src/index.ts:305 — Mimetism.validateMouse

Assinatura e localização

```text
validateMouse(model: ModelSource, options: ValidationOptions = {}): Promise<MouseValidation>
```

Avalie de 1 a 50 rodadas com semente pelas regras do jogo e retorne resultados e planos.

### packages/typescript/src/index.ts:313 — Mimetism.savedInferencePlans

Assinatura e localização

```text
savedInferencePlans(collectionId: string, options: { layout?: Layout } = {}): Promise<PlanBundle>
```

Leia as sequências de validação salvas. Informe um arranjo compatível para recuperar um relatório antigo.

### packages/typescript/src/index.ts:323 — Mimetism.layout

Assinatura e localização

```text
layout(): Promise<Layout>
```

Leia a geometria, a escala e os recursos de toque das telas atuais do Windows.

### packages/typescript/src/index.ts:328 — Mimetism.cursorPosition

Assinatura e localização

```text
cursorPosition(): Promise<Point>
```

Leia a posição do cursor em pixels físicos com sinal.

### packages/typescript/src/index.ts:333 — Mimetism.exampleRecipe

Assinatura e localização

```text
exampleRecipe(): Promise<Recipe>
```

Crie uma receita de referência editável para a tela principal atual.

### packages/typescript/src/index.ts:338 — Mimetism.plan

Assinatura e localização

```text
plan(recipe: Recipe): Promise<Timeline>
```

Gere uma sequência validada a partir de uma receita ordenada com semente.

### packages/typescript/src/index.ts:343 — Mimetism.loadPlan

Assinatura e localização

```text
loadPlan(path: string): Promise<Plan>
```

Leia e valide uma sequência ou um pacote de um arquivo JSON.

### packages/typescript/src/index.ts:348 — Mimetism.savePlan

Assinatura e localização

```text
savePlan(plan: Plan, path: string): Promise<void>
```

Valide e grave uma sequência de eventos ou um pacote em arquivo JSON.

### packages/typescript/src/index.ts:354 — Mimetism.inspect

Assinatura e localização

```text
inspect(plan: PlanSource, options: RoundOptions = {}): Promise<PlanSummary[]>
```

Resuma todos os planos da entrada ou selecione um pelo número de rodada a partir de um.

### packages/typescript/src/index.ts:362 — Mimetism.dryRun

Assinatura e localização

```text
dryRun(plan: PlanSource, options: RoundOptions = {}): Promise<PlaybackReport>
```

Execute uma sequência com relógio virtual e retorne o relatório sem enviar entradas ao desktop.

### packages/typescript/src/index.ts:370 — Mimetism.play

Assinatura e localização

```text
play(plan: PlanSource, options: PlayOptions): Promise<PlaybackReport>
```

Envie uma sequência à janela Windows identificada em primeiro plano. Sinalize cancelamento para parar e tentar soltar entradas ativas.

### packages/typescript/src/types.ts:1 — <module>

Assinatura e localização

```text
<module>
```

Contratos públicos de receitas, arranjos, eventos, coleções e modelos compartilhados com o runtime.

### packages/typescript/src/types.ts:10 — Seed

Assinatura e localização

```text
export type Seed = number | bigint
```

Uma semente sem sinal de 64 bits. Use bigint acima de Number.MAX_SAFE_INTEGER.

### packages/typescript/src/types.ts:15 — MouseButton

Assinatura e localização

```text
export type MouseButton = "left" | "right" | "middle"
```

Botões esquerdo, direito e do meio aceitos para mouse.

### packages/typescript/src/types.ts:20 — MouseTask

Assinatura e localização

```text
export type MouseTask = "point" | "read" | "double" | "hold" | "drag" | "scroll_vertical" | "scroll_horizontal"
```

Identificadores de exercícios de mouse aceitos por perfis ajustados.

### packages/typescript/src/types.ts:25 — CollectionTask

Assinatura e localização

```text
export type CollectionTask = MouseTask
  | "copy_english" | "copy_portuguese" | "edit" | "tap" | "double_tap" | "touch_hold"
  | "touch_drag" | "swipe" | "pan" | "pinch" | "spread" | "rotate_left" | "rotate_right"
  | "two_finger_pan" | "transform" | "multi_tap" | "multi_swipe" | "edge_swipe" | "dropdown"
  | "focus_and_type"
```

Exercícios selecionáveis de mouse, digitação, toque e entradas mistas.

### packages/typescript/src/types.ts:35 — Point

Assinatura e localização

```text
export interface Point
```

Uma posição no desktop em pixels físicos com sinal.

### packages/typescript/src/types.ts:40 — Rect

Assinatura e localização

```text
export interface Rect
```

Limites em pixels físicos com bordas direita e inferior exclusivas.

### packages/typescript/src/types.ts:45 — Digitizer

Assinatura e localização

```text
export interface Digitizer
```

Mapeamento do digitalizador em HIMETRIC e coordenadas do desktop com sua capacidade de contatos simultâneos.

### packages/typescript/src/types.ts:50 — Display

Assinatura e localização

```text
export interface Display
```

Geometria, DPI, rotação, frequência e digitalizadores de uma tela do Windows.

### packages/typescript/src/types.ts:64 — Layout

Assinatura e localização

```text
export interface Layout
```

Retrato do arranjo com a contagem de saídas do Windows e a geometria de cada tela.

### packages/typescript/src/types.ts:70 — ScanKey

Assinatura e localização

```text
export type ScanKey = { mode: "scan"; code: number; extended?: boolean }
```

Um código de varredura físico do Windows com indicador opcional de tecla estendida.

### packages/typescript/src/types.ts:75 — Key

Assinatura e localização

```text
export type Key = ScanKey | { mode: "unicode"; unit: number }
```

Um código de varredura físico ou uma unidade de código UTF-16.

### packages/typescript/src/types.ts:80 — Follow

Assinatura e localização

```text
export type Follow = { mode: "off" | "settle" } | { mode: "park"; target: Rect }
```

Movimento opcional após o clique, incluindo um deslocamento curto ou alvo de repouso.

### packages/typescript/src/types.ts:85 — Correction

Assinatura e localização

```text
export interface Correction
```

Uma inserção e correção programadas após um deslocamento em pontos de código Unicode.

### packages/typescript/src/types.ts:91 — Action

Assinatura e localização

```text
export type Action =
  | { action: "wait"; ms: number }
  | { action: "mouse_move"; target: Rect }
  | { action: "click"; target: Rect; button?: MouseButton; count?: 1 | 2; hold_ms?: number; follow?: Follow }
  | { action: "mouse_drag"; from: Rect; to: Rect; button?: MouseButton }
  | { action: "mouse_button"; button: MouseButton; down: boolean }
  | { action: "scroll"; delta: number; target?: Rect | null; horizontal?: boolean; pulses?: number }
  | { action: "key_tap"; key: Key; hold_ms?: number }
  | { action: "key_press"; key: Key; down: boolean }
  | { action: "chord"; keys: ScanKey[]; hold_ms?: number }
  | {
      action: "type_text"; text: string; mistakes?: boolean; correction?: Correction;
      keyboard_layout?: "us" | "abnt2" | "azerty";
      language?: "en" | "pt-BR" | "fr";
      mistake_characters?: "any" | "letters" | "numbers";
    }
  | { action: "touch_tap"; point: Point; count?: 1 | 2; hold_ms?: number }
  | { action: "touch_stroke"; from: Point; to: Point; duration_ms: number; flick?: boolean }
  | {
      action: "two_finger"; center: Point; span_px: number; duration_ms: number;
      translation?: Point; scale?: number; degrees?: number;
    }
```

Uma ação de receita identificada com geometria ou tempos específicos do tipo.

### packages/typescript/src/types.ts:118 — Recipe

Assinatura e localização

```text
export interface Recipe
```

Lista de ações com semente e campos opcionais de arranjo de telas e posição inicial do cursor.

### packages/typescript/src/types.ts:124 — Contact

Assinatura e localização

```text
export interface Contact
```

ID e fase de um contato com posição, área opcional, pressão e orientação.

### packages/typescript/src/types.ts:136 — EventKind

Assinatura e localização

```text
export type EventKind =
  | { kind: "mouse_move"; point: Point }
  | { kind: "mouse_button"; button: MouseButton; down: boolean }
  | { kind: "mouse_wheel"; delta: number; horizontal: boolean }
  | { kind: "key"; key: Key; down: boolean }
  | { kind: "touch_frame"; contacts: Contact[] }
```

Dados do evento de mouse, teclado ou quadro completo de toque.

### packages/typescript/src/types.ts:146 — Event

Assinatura e localização

```text
export type Event = EventKind & { t_us: number; seq: number }
```

Um evento com tempo em microssegundos e índice de sequência a partir de zero.

### packages/typescript/src/types.ts:151 — MouseCondition

Assinatura e localização

```text
export interface MouseCondition
```

Exercício de mouse ajustado e índices das telas de origem e destino.

### packages/typescript/src/types.ts:156 — Generator

Assinatura e localização

```text
export type Generator =
  | { kind: "baseline"; version: number }
  | { kind: "timing_profile"; version: number; device: InputDevice; trained_unix_ms: number }
  | {
      kind: "mouse_model"; version: number; trained_unix_ms: number;
      fitted_layout_key: string; condition: MouseCondition;
    }
```

Origem de uma sequência de referência ou de um perfil ajustado.

### packages/typescript/src/types.ts:168 — Timeline

Assinatura e localização

```text
export interface Timeline
```

Sequência versionada de eventos com semente, origem e retrato opcional das telas.

### packages/typescript/src/types.ts:173 — PlanBundle

Assinatura e localização

```text
export interface PlanBundle
```

Contêiner versionado de uma ou mais sequências independentes.

### packages/typescript/src/types.ts:178 — Plan

Assinatura e localização

```text
export type Plan = Timeline | PlanBundle
```

Uma sequência validada ou um pacote de sequências.

### packages/typescript/src/types.ts:183 — PlanSource

Assinatura e localização

```text
export type PlanSource = Plan | string
```

Um plano em memória ou o caminho de um arquivo de plano JSON.

### packages/typescript/src/types.ts:188 — PlanSummary

Assinatura e localização

```text
export interface PlanSummary
```

Totais de eventos, duração, semente e origem de uma sequência.

### packages/typescript/src/types.ts:203 — Dispatch

Assinatura e localização

```text
export interface Dispatch
```

Resultado de envio com tempos planejado, tentado e finalizado em microssegundos.

### packages/typescript/src/types.ts:214 — Cleanup

Assinatura e localização

```text
export interface Cleanup
```

Soltura tentada ao encerrar uma execução, com aceitação e erro opcional.

### packages/typescript/src/types.ts:219 — PlaybackReport

Assinatura e localização

```text
export interface PlaybackReport
```

Estado da execução, tempo decorrido, tempos de envio e resultados de limpeza.

### packages/typescript/src/types.ts:231 — CollectionOptions

Assinatura e localização

```text
export interface CollectionOptions
```

Arranjo alvo, nomes dos exercícios e seleção opcional de telas por arranjo.

### packages/typescript/src/types.ts:240 — CollectionManifest

Assinatura e localização

```text
export interface CollectionManifest
```

ID da coleção, instante de criação, opções de captura e versões de armazenamento.

### packages/typescript/src/types.ts:252 — CaptureSession

Assinatura e localização

```text
export interface CaptureSession
```

Metadados da sessão com a origem do contador de desempenho do Windows e o retrato das telas.

### packages/typescript/src/types.ts:268 — Audit

Assinatura e localização

```text
export interface Audit
```

Contagens para auditar candidatas ao ajuste, amostras bem-sucedidas, erros, exclusões e movimentos após cliques.

### packages/typescript/src/types.ts:284 — CollectionInfo

Assinatura e localização

```text
export interface CollectionInfo
```

Manifesto, sessões de captura, totais aproveitáveis e reconhecidos e avisos de recuperação.

### packages/typescript/src/types.ts:297 — ModelSource

Assinatura e localização

```text
export type ModelSource = { kind: "collection"; collection_id: string } | { kind: "file"; path: string }
```

Um modelo indicado pelo ID da coleção ou pelo caminho de um JSON independente.

### packages/typescript/src/types.ts:302 — Holdout

Assinatura e localização

```text
export interface Holdout
```

Contagem de aproximações avaliadas, erros absolutos médios em milissegundos e trajetórias comparadas.

### packages/typescript/src/types.ts:317 — ModelInfo

Assinatura e localização

```text
export interface ModelInfo
```

Origem do perfil ajustado, auditoria, métricas de validação e dados do arranjo salvo.

### packages/typescript/src/types.ts:331 — ScrollList

Assinatura e localização

```text
export interface ScrollList
```

Índice do item de rolagem, altura da linha e deslocamento máximo em pixels físicos.

### packages/typescript/src/types.ts:336 — MouseTarget

Assinatura e localização

```text
export interface MouseTarget
```

Exercício de mouse ajustado, semente, início, alvo e geometria ou tempo do exercício.

### packages/typescript/src/types.ts:353 — ValidationRound

Assinatura e localização

```text
export interface ValidationRound
```

Resultado das regras do jogo e contagens de eventos de uma rodada simulada.

### packages/typescript/src/types.ts:364 — MouseValidation

Assinatura e localização

```text
export interface MouseValidation
```

Arranjo, instante do modelo, resultados por rodada e pacote de planos gerado.

### packages/typescript/src/types.ts:376 — InputDevice

Assinatura e localização

```text
export type InputDevice = "mouse" | "keyboard" | "touch"
```

Dispositivo representado pelo perfil pessoal.

### packages/typescript/src/types.ts:382 — ProfileRequest

Assinatura e localização

```text
export type ProfileRequest = { device: InputDevice; data_dir?: string } & (
  | { action: "train"; collection_id: string; base?: ModelSource }
  | { action: "import"; collection_id: string; path: string }
  | { action: "export"; model: ModelSource; path: string }
  | { action: "inspect"; model: ModelSource }
  | { action: "plan"; model: ModelSource; recipe: Recipe }
)
```

Operação de perfil para treinar, importar, exportar, consultar ou planejar.

### packages/typescript/src/types.ts:394 — ProfileInfo

Assinatura e localização

```text
export interface ProfileInfo
```

Metadados e quantidade de rodadas do perfil ajustado.

## Fontes

- packages/python/src/mimetism/client.py
- packages/python/src/mimetism/types.py
- packages/typescript/src/index.ts
- packages/typescript/src/types.ts
- src/sdk.rs

