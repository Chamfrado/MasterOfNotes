# Revisão da primeira experiência (UX) — v0.4.0

T-022-04 (SPEC-022), Agente 5, 2026-12-06, sobre `main @ ede881c`. Este relatório é a entrada do T-022-05 (Agente 3).

O app foi percorrido como alguém que nunca viu karaokê com pontuação. O caminho seguiu a ordem de uso: instalar → primeira execução → microfone → biblioteca → referência → cantar → resultado → fila → YouTube → TV → ajustes.

## Método e evidência (Lei 17)

- ✅ **Leitura das telas:**
  - telas em `apps/desktop/src/screens/`: Home, Library, SongDetails, Reference, Player, Result, Mic, LatencyProbe, LeakTest, Queue, Modes, NewSession, Settings;
  - TV em `src/tv/`: remote, TvApp;
  - `src/components/youtube.tsx` e `src/mobile/MobileApp.tsx`;
  - textos do Rust em `live.rs`;
  - capturas do guia em `docs/user/media/`.
- ✅ **Roteiro exploratório no fake** (Playwright, porta 1450): um arquivo temporário, `e2e/docs/ux-walk.docs.ts`, que não foi commitado. Três cenários, 3 passed. Saída resumida:
  ```
  TAB ORDER: MAIN | Escolher música | Configurar microfone | Agora não | Sim, verificar | Abrir biblioteca | Calibrar | (barra do topo)
  LEAK BUTTON DISABLED: true            # biblioteca vazia
  LATENCY ERROR: [ 'Adicione ao menos uma música à biblioteca para medir a latência.' ]   # só depois do clique
  START SCREEN TEXT: Sem Nota / Começar / Sair (Esc)                                       # música sem referência
  AFTER ESC: dialog open = 0 | h1 = Biblioteca                                             # Esc no meio da música
  REFERENCE FIRST TAB: BUTTON:Cantar                                                       # referência vazia
  ```
- ✅ **Contraste dos tokens de texto sobre fundos sólidos** (WCAG, calculado):
  - `muted` fica entre 5,9 e 8,4:1, e `danger` entre 4,9 e 7,0:1;
  - `warning`, `info` e `success` ficam acima de 6,4:1;
  - todos passam AA. Nenhum achado de contraste nas telas comuns.
- ❓ **O que não foi exercido:**
  - o instalador real e o app real;
  - leitor de tela;
  - contraste sobre o vídeo (as camadas `bg/70` dependem do quadro);
  - os textos de erro do Rust que só aparecem com falha real.

## Resumo

**Nenhum atrito bloqueia:** todo caminho tem saída. Os seis P1 são os que mais custam a um usuário novo:

1. **A preparação não leva a uma nota valendo ranking.**
   - O Início pede só a pasta e a calibração.
   - O teste de vazamento e a medição de latência dependem de uma música com referência, mas o Início manda para o Microfone antes disso.
2. **Cantar uma música sem referência não avisa antes de começar.** O usuário canta a música inteira e só no Resultado descobre que não houve nota.
3. **Esc ou Sair no meio da música descarta a apresentação sem perguntar.** O mesmo vale para Pular e Sair na barra da TV.
4. **A referência leva a usuária a "Importar" (MIDI, JSON, UltraStar), que quase ninguém tem.** O caminho que funciona para todo mundo, *Gerar automaticamente*, fica em segundo plano.
5. **Validar uma referência exige dois cliques com nomes técnicos:** *Salvar offset* e depois *Validar alinhamento*. Os termos também confundem: "offset", "experimental" e "Revisão N".
6. **Instalar o modelo de separação são quatro passos manuais** e a tela mostra um SHA-256 inteiro. *Gerar automaticamente* sem modelo joga a pessoa em Ajustes.

**Gravidade:**
- **bloqueia**: não há como seguir;
- **atrapalha**: a pessoa erra, perde trabalho ou precisa do guia;
- **polimento**: dá para seguir, mas está mais difícil do que precisa.

**Prioridade para o T-022-05:**
- **P1**: fazer primeiro;
- **P2**: depois;
- **P3**: quando der.

## Achados

### P1

#### UX-01 · Início → Preparação, e Microfone

**Gravidade:** atrapalha.

**O atrito:**
- A Preparação tem dois passos:
  - Biblioteca, considerado pronto quando há pasta;
  - Microfone, considerado pronto quando há `noiseFloorDbfs`.
- Com os dois ✓, a pessoa acha que está pronta, mas a primeira música validada pede *"Para valer ranking, faça antes o teste de vazamento do microfone."*
- O botão **Configurar microfone**, no topo do Início, leva ao Microfone antes de haver música. Lá:
  - o teste de vazamento fica desativado, com *"Importe uma referência melódica em alguma música…"*, sem botão;
  - **Medir latência** só diz *"Adicione ao menos uma música à biblioteca…"* depois do clique.
- **Categoria:** passo escondido e mensagem sem saída. Confirmado no fake.

**Sugestão:**
- Preparação com três passos em ordem, cada um marcado pronto pelo estado real:
  1. **Biblioteca**: há pasta.
  2. **Uma música com referência**: existe ao menos uma `validated`. Botão "Preparar referência".
  3. **Microfone**: calibrado **e** `leakCheckState === "passed"`. O texto diz o que falta: "Falta o teste de vazamento".
- No Microfone, com a biblioteca vazia ou sem referência:
  - trocar o aviso por uma frase com botão ("Abrir biblioteca" ou "Preparar referência");
  - desativar **Medir latência** com o motivo à vista, em vez de dar erro depois do clique.

**Arquivos:** `Home.tsx`, `Mic.tsx`, `LeakTest.tsx`, `LatencyProbe.tsx`.

#### UX-02 · Biblioteca → Cantar uma música sem referência (ou com referência inválida)

**Gravidade:** atrapalha.

**O atrito:**
- A tela de **Começar** mostra só o título, *Começar* e *Sair (Esc)*.
- O motivo do Rust (*"Esta música não tem referência melódica: não há pontuação, só métricas de treino."*) só aparece com a música **pausada** (`Player.tsx`, bloco `state.status === "paused"`).
- Durante a música, o placar fica em 0 com o selo "Treino".
- A pessoa canta 3 a 4 minutos e só no Resultado entende por quê.
- **Categoria:** passo escondido. Confirmado no fake.

**Sugestão:**
- Reaproveitar o padrão que já existe para o vazamento (`leakShortcut`). Na tela de Começar, com `referenceStatus` igual a `none` ou `invalid`:
  - mostrar a frase "Esta música ainda não tem referência: você canta, mas não ganha nota.";
  - botão **Preparar referência**;
  - o botão principal vira **Começar como treino**.
- Com `experimental`: "A referência ainda não foi conferida: esta vez é treino."

**Arquivo:** `Player.tsx`.

#### UX-03 · Cantando → Esc / Sair (notebook) e Pular / Sair (barra da TV)

**Gravidade:** atrapalha.

**O atrito:**
- Uma tecla Esc no meio da música volta à Biblioteca e descarta a apresentação, sem diálogo.
- Na TV, **Pular** e **Sair** também descartam sem perguntar, ao lado de **Encerrar**, que dá a nota. São três verbos parecidos com consequências opostas.
- O guia precisa de uma pergunta na FAQ: *"Saí do player no meio da música. A nota foi salva?"*.
- **Categoria:** botão que não diz o que faz e perda de trabalho. Esc confirmado no fake.

**Sugestão:**
- Depois da contagem, Esc, **Sair** e o **Sair**/**Pular** da TV abrem *"Sair sem salvar?"*, com os botões **Continuar cantando** (foco) e **Sair sem salvar**.
- Antes da contagem e na análise da letra, segue como hoje.
- Na barra da TV, rótulos que dizem a consequência:
  - **Terminar e ver a nota**, no lugar de Encerrar;
  - **Pular (sem nota)**;
  - **Sair (sem nota)**.

**Arquivos:** `Player.tsx`, `App.tsx` (Esc global), `tv/remote.tsx`.

#### UX-04 · Referência (vazia), Detalhes da música, Resultado, Teste de vazamento

**Gravidade:** atrapalha.

**O atrito:**
- O botão principal da referência vazia é **Importar referência**. O texto do cartão é um parágrafo com "MIDI (escolha a trilha da voz)", "JSON no formato mon-melody v1" e "UltraStar (.txt)".
- O mesmo verbo se repete em outros lugares:
  - nos Detalhes: *"Importe um MIDI ou JSON."*, botão **Importar referência**;
  - no Resultado: botão **Importar referência**;
  - no Microfone: *"Importe uma referência melódica…"*.
- Um usuário novo quase nunca tem esses arquivos. O caminho que serve a todos, **Gerar automaticamente**, é um botão secundário igual aos outros.
- No primeiro Tab da tela, o foco vai para **Cantar**.
- **Categoria:** rótulo ambíguo e termo técnico. A FAQ precisa de *"Não tenho o MIDI da música. Dá para pontuar?"*.

**Sugestão:**
- O estado vazio vira três escolhas, cada uma com uma frase:
  1. **Gerar automaticamente** (recomendado), "o app ouve a voz do vídeo";
  2. **Gravar cantando**, "você canta a melodia uma vez";
  3. **Importar arquivo**, com MIDI, UltraStar ou JSON numa linha menor.
- Tirar "mon-melody v1" da interface: o formato fica no guia.
- Nos Detalhes, no Resultado e no Microfone, trocar "Importar referência" por **Preparar referência**, que abre a mesma tela.

**Arquivos:** `Reference.tsx`, `SongDetails.tsx` (`referenceHelp`), `Result.tsx` (`trainingAction`), `LeakTest.tsx`.

#### UX-05 · Referência → alinhar e validar

**Gravidade:** atrapalha.

**O atrito:**
- Para liberar o ranking são dois botões em sequência, **Salvar offset** e **Validar alinhamento**. O segundo fica desativado com *"Salve o offset antes de validar."*.
- Os termos não dizem nada a quem chega:
  - "Offset das notas";
  - "Referência experimental", que soa como recurso em teste, e não como "falta conferir";
  - o selo "Revisão N", sem uso para a pessoa;
  - "Marcar inválida", em vermelho ao lado de Validar, sem dizer o efeito.
- **Categoria:** termo técnico e passo extra.

**Sugestão:**
- **Validar alinhamento** salva o offset pendente e valida num clique só.
- Renomear:
  - "Offset das notas" para **Atraso das notas**, mantendo a frase "positivo atrasa…";
  - o selo "Referência experimental" para **Referência a conferir**, na Biblioteca, nos Detalhes e aqui. O valor `experimental` do IPC não muda.
- Esconder o selo "Revisão N".
- "Marcar inválida" com uma linha: "a música volta a não ter nota até você preparar outra referência".
- Quem mudar o texto atualiza o glossário (Agente 5).

**Arquivos:** `Reference.tsx`, `Library.tsx` (`referenceLabel`).

#### UX-06 · Referência → Gerar automaticamente, sem modelo; Ajustes → Referência automática

**Gravidade:** atrapalha.

**O atrito:**
- Sem modelo, **Gerar automaticamente** mostra um toast e troca de tela para Ajustes. A FAQ precisa de *"Gerar automaticamente me leva para Ajustes"*.
- Em Ajustes, a instalação tem quatro passos sem numeração: abrir a página, baixar no navegador, marcar o aceite, escolher o arquivo baixado.
- O cartão mostra `Arquivo <nome> · SHA-256 <64 hex>`.
- **Escolher arquivo baixado…** fica desativado até o aceite, sem dizer por quê. A FAQ precisa de *"O botão … está desativado"*.
- **Categoria:** ação escondida e termo técnico.

**Sugestão:**
- Na Referência, sem modelo, mostrar um cartão no lugar com:
  - a frase "Para gerar, o app precisa de um modelo de separação de voz (X MB, uma vez só).";
  - o botão **Instalar o modelo**, que abre Ajustes nesse cartão, como hoje.
- No cartão de Ajustes:
  - numerar os passos 1 a 4;
  - pôr o nome do arquivo e o SHA-256 dentro de um `<details>` "Detalhes técnicos";
  - abrir o seletor de arquivo na pasta Downloads (`defaultPath` do plugin dialog);
  - deixar a dica "Marque o aceite acima" visível enquanto o botão estiver desativado.
- A política de download pelo navegador continua.

**Arquivos:** `Reference.tsx`, `Settings.tsx` (`AutoReference`).

### P2

| ID | Tela → passo | O atrito | Gravidade | Sugestão | Arquivo |
|---|---|---|---|---|---|
| UX-07 | Microfone → latência | A dica *"Se a pontuação parece atrasada…, aumente; se parece adiantada, diminua."* fica embaixo de **Volume da música**, e não de **Ajuste de latência**. O manual vem antes de **Medir automaticamente**. | atrapalha | Mover a dica para o `hint` do slider de latência. Ordem: Medir automaticamente primeiro, slider manual como "ajuste fino". | `Mic.tsx` |
| UX-08 | Microfone → visão geral | Quatro tarefas (dispositivo e nível, calibração, latência, vazamento) sem ordem nem indicação do que é obrigatório. O teste de vazamento, o único exigido para o ranking, é o último cartão. | atrapalha | Numerar 1. Microfone e nível, 2. Calibrar, 3. **Teste de vazamento (obrigatório para o ranking)**, 4. Latência (só se a nota parecer atrasada). | `Mic.tsx` |
| UX-09 | Biblioteca sem pasta | **Adicionar do YouTube** só aparece depois de escolher a pasta: ação escondida, com FAQ *"Não encontro 'Adicionar do YouTube'"*. | atrapalha | Mostrar sempre. Sem pasta, a janela explica "o vídeo é salvo na pasta da biblioteca" e oferece **Escolher pasta**. | `Library.tsx` |
| UX-10 | Referência de música do YouTube | **Alinhar automaticamente** some sem aviso (FAQ *"Não acho o botão…"*). | polimento | Uma linha no lugar: "Músicas do YouTube já vêm alinhadas ao vídeo. Para um ajuste fino, use o atraso das notas." | `Reference.tsx` |
| UX-11 | Referência → Gerar automaticamente | *"Fique nesta tela até terminar: se sair, a geração será cancelada."*: alguns minutos com o app preso. | atrapalha | Curto prazo: mostrar o tempo estimado (a última geração levou X). Médio prazo: levar a geração para o sistema de jobs da fila, que já roda em segundo plano. É estrutural: decisão do coordenador. | `Reference.tsx` (+ Rust) |
| UX-12 | Jogar | **Solo** abre um formulário (cantor opcional, 1 música) que repete Biblioteca → Cantar. **Festa** e **Fila** são dois jeitos de fazer uma noite e não dizem quando usar cada um; a Fila nem está em Jogar. | atrapalha | Um cartão **Fila** em Jogar, com "noite livre: cada um põe sua música, pelo notebook ou pelo celular". Festa: "rodadas sorteadas, placar e vencedor". Solo: "registra quem cantou, para os recordes pessoais". | `Modes.tsx` |

### P3 (polimento)

| ID | Tela → passo | O atrito | Sugestão | Arquivo |
|---|---|---|---|---|
| UX-13 | Resultado | Sem fila e sem partida, **Cantar de novo** não recebe o foco, que fica no `<main>`; os botões da fila e da partida recebem. **Ver ranking** aparece mesmo sem referência, e o ranking fica vazio. | `autoFocus` em **Cantar de novo**. Esconder **Ver ranking** quando `result == null`. | `Result.tsx` |
| UX-14 | Resultado | "Cobertura" e "Métricas exploratórias" são jargão. | Uma linha embaixo de cada componente (Afinação: "quão perto da nota"; Ritmo: "no tempo certo"; Sustentação: "segurou a nota"; Cobertura: "quanto da melodia você cantou"). "Métricas exploratórias" → "Medidas do treino". | `Result.tsx` |
| UX-15 | Cantando → controles | Os atalhos aparecem em (H), (F), (G) e (Esc), mas **Pausar** não mostra "(Espaço)", e as setas (pular trecho e volume) não aparecem em lugar nenhum. | "Pausar (Espaço)". Na tela de Começar, uma linha "Espaço pausa · ← → pulam 5 s · ↑ ↓ volume · H painel · F tela cheia". | `Player.tsx` |
| UX-16 | Ajustes | Dez cartões numa página só, sem índice. | Índice no topo com links para as seções (as âncoras de `autoReference`, `lyrics` e `youtube` já existem). | `Settings.tsx` |
| UX-17 | Atualização encontrada | O aviso é só um toast (*"Versão X disponível. Veja em Ajustes → Verificar agora."*) que some. | Toast com ação **Ver atualização**, ou um ponto no item Ajustes do menu até a pessoa abrir a tela. | `App.tsx`, `ui.tsx` |
| UX-18 | Início | A pergunta das atualizações aparece dentro de "Preparação", mas não é um passo. | Mover para cima da seção, como faixa própria. | `Home.tsx` |
| UX-19 | Biblioteca → cartão | O título é o link para os Detalhes, mas não parece clicável. **Editar** repete o formulário que os Detalhes já têm. | Trocar **Editar** por **Detalhes**. O título continua clicável. | `Library.tsx` |
| UX-20 | Nova partida | "Sorteada (reproduzível)" e a dica "Vazio = o menor número de rodadas atribuído a um cantor." são técnicas. | "Sorteada" e "Deixe vazio para contar quem cantou menos vezes." | `NewSession.tsx` |
| UX-21 | Celular | *"Escaneie o QR code da tela Fila do computador"*, mas o QR também está na TV e em Ajustes → Celular. | "Escaneie o QR code da Fila no computador, ou da TV." | `mobile/MobileApp.tsx` |

## Sinais vindos do guia

Estas perguntas da FAQ e do glossário só existem porque a interface não explica. Cada uma some, ou encolhe, quando o achado correspondente for feito:

| Pergunta no guia | Achado |
|---|---|
| "Saí do player no meio da música. A nota foi salva?" | UX-03 |
| "Não tenho o MIDI da música. Dá para pontuar?" | UX-04 |
| "Gerar automaticamente me leva para Ajustes" | UX-06 |
| "O botão Escolher arquivo baixado… está desativado" | UX-06 |
| "Não encontro Adicionar do YouTube" | UX-09 |
| "Não acho o botão Alinhar automaticamente" | UX-10 |
| "Minha partida virou treino" | UX-02 (antes de começar) |
| Glossário: offset, referência experimental, cobertura, métricas exploratórias | UX-05, UX-14 |

**O que muda no guia (Agente 5):**
- ✅ **Agora**: a dica de ordem em [02-primeira-execucao.md](../user/02-primeira-execucao.md#preparação-os-dois-passos). Os dois ✓ não bastam para o ranking.
- ⏳ **Depois do T-022-05**:
  - textos e capturas de 02, 04, 05, 06, 08, 10, 13, 14 e 19, conforme o que o Agente 3 mudar;
  - as entradas da FAQ acima, que podem sair ou encolher.

## O que está bom

Nada a mudar nestes pontos:
- os estados de carga e erro com **Tentar de novo** em toda tela;
- o foco que vai para a tela nova;
- as setas como navegação espacial;
- os diálogos de treino ("Pular trecho?", "Ligar a voz guia?") com **Continuar valendo** como saída segura;
- o selo "Pronta, sem nota (treino)" na fila;
- a contagem da próxima música com **Cancelar** em foco;
- o nome do cantor lembrado no celular;
- a mensagem de **TV_BUSY**, que diz o que fazer.
