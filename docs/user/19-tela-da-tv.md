# 19. Tela da TV

[← Voz guia](18-voz-guia.md) · [Índice](README.md)

Com o notebook ligado numa TV, o app pode usar as duas telas ao mesmo tempo:

- **a TV mostra o jogo**: o vídeo, as notas, a letra, o placar, a fila e o QR code do celular;
- **o notebook fica livre** para controlar a música, montar a fila e navegar pelo app.

O microfone continua ligado no notebook.

> Não confunda com **[Texto grande](10-ajustes-e-modo-tv.md#tela-e-acessibilidade)**, que só aumenta textos e botões numa tela só. Nas versões anteriores ele se chamava **Modo TV**.

## Ligar a TV como tela estendida

1. Ligue a TV no notebook, normalmente por um cabo **HDMI**.
2. Aperte **Windows + P** e escolha **Estender**. *Duplicar* não serve: as duas telas mostrariam a mesma coisa.
3. Deixe o **notebook como tela principal**. O app abre o jogo na tela que **não** é a principal. Se ele abrir no notebook, veja em *Configurações do Windows → Sistema → Tela* qual é a principal.

## Abrir e fechar a tela da TV

Clique em **Abrir na TV**, em **[Ajustes](10-ajustes-e-modo-tv.md#tela-da-tv) → Tela da TV** ou no alto da [Fila](16-fila-e-celular.md), ao lado de **Encerrar a noite**.

- A tela da TV abre **em tela cheia na TV**. O teclado e o mouse continuam no notebook.
- Com uma tela só, aparece *"Conecte a TV como tela estendida (Windows + P → Estender)."*

![Cartão Tela da TV em Ajustes: "Com a TV ligada como tela estendida, o jogo (vídeo, notas, letra, fila e placar) vai para ela, e este computador vira o controle", com o botão Abrir na TV.](media/ajustes-tela-da-tv.png)

Para fechar, use **Fechar a tela da TV**, em **Ajustes → Tela da TV** (o botão **Abrir na TV** some da Fila enquanto a TV está aberta). Fechar o app no notebook fecha a TV também.

**Se a tela da TV fechar no meio de uma música** (por qualquer motivo, por exemplo o cabo solto), a música é interrompida e **nada é salvo**. O notebook avisa: *"A tela da TV foi fechada; a música foi interrompida."*

## O que a TV mostra

A TV usa sempre o texto grande, para ver de longe, e segue a opção **Reduzir movimento** de Ajustes. Ela não tem botões: tudo é controlado pelo notebook.

| Momento | O que aparece na TV |
|---|---|
| **Cantando** | O vídeo em tela cheia, a faixa das notas da referência com a nota que você está cantando, o placar e a linha atual da letra (com a próxima). |
| **Analisando a letra** | *Analisando a letra…*, com a barra de progresso (só no [modo letra](17-pontuacao-pela-letra.md)). |
| **Resultado** | O nome e a nota da música, por 10 segundos, com o motivo quando a vez foi treino. Na fila, também o placar da noite. |
| **Entre músicas** | Quem canta a próxima (*Próximo: nome — música*), o placar da noite e o QR code do celular, com *Ponha sua música pelo celular* e o endereço. Depois de uma música da fila, aparece *Começa em 10 s*, contando, e a próxima começa sozinha. |

![A TV entre músicas: "Próximo: Ana — Pôr do Sol em Óculos", "Aguardando o notebook para começar.", o Placar da noite com Ana 80 e Beto 70 e, à direita, o QR code com "Ponha sua música pelo celular" e o endereço.](media/tv-entre-musicas.png)

*Nomes e notas ilustrativos.*

![A TV cantando: no alto, o painel com a nota Sol4, a avaliação Bom e a bolinha de afinação, e a pontuação 79,9; logo abaixo, de uma borda à outra, a faixa das notas com o rastro da voz; no meio, o vídeo; embaixo, a linha da letra e a próxima.](media/tv-cantando.png)

*Música de teste do projeto; notas e pontuação ilustrativas.*

O QR code só aparece com o [acesso pelo celular](16-fila-e-celular.md#pedir-músicas-pelo-celular) ligado. Se você ligar o acesso com a TV aberta, o QR aparece sozinho. Com a fila vazia, a TV mostra *"Adicione músicas pelo notebook ou pelo celular."* e o QR.

**A primeira música da noite começa pelo notebook.** Ao abrir a tela da TV com músicas na fila, a TV mostra a próxima e *"Aguardando o notebook para começar."* Clique em **Cantar** na música, na Fila. Daí em diante, cada música da fila começa sozinha depois da contagem.

## Controlar pelo notebook

Com a tela da TV aberta, todo **Cantar** do app (na Biblioteca, na tela da música, no Resultado, na Fila e nas partidas) manda a música para a TV, em vez de abrir o player no notebook.

Enquanto a TV não está entre músicas (da contagem até o fim do Resultado), o notebook mostra uma **barra de controle** fixa embaixo, em qualquer tela do app. Ela mostra *Na TV:* com o nome da música, o momento (*Começando*, *Tocando*, *Pausado*, *Analisando a letra…*, *Resultado*), o tempo e o placar. Se a vez virou treino, o motivo aparece logo abaixo.

<!-- Recapturar media/tv-barra.png: os botões agora são Terminar e ver a nota, Pular (sem nota) e Sair (sem nota) (T-022-05, UX-03). -->
![Barra de controle no notebook: "Na TV: Música de teste — Tocando 0:06 de 0:31", a pontuação 80, Pausar, Volume, Voz guia, Painel, Terminar e ver a nota, Pular (sem nota) e Sair (sem nota).](media/tv-barra.png)

Os controles de **Pausar** a **Pular (sem nota)** só aparecem com a música tocando ou pausada:

| Controle | O que faz |
|---|---|
| **Pausar** / **Continuar** | Pausa e retoma a música na TV. |
| **Terminar e ver a nota** | Termina a música agora e dá a nota. Com menos da metade da música tocada, a apresentação vira treino, como sempre. |
| **Pular (sem nota)** | Descarta a música sem salvar. Na fila, marca a música como pulada e a TV conta 10 segundos para a próxima. Fora da fila, é como **Sair**. Pergunta antes (veja abaixo). |
| **Sair (sem nota)** | Descarta a música sem salvar e volta a TV para a tela entre músicas, sem contagem. Pergunta antes (veja abaixo). Na contagem e no Resultado, o botão se chama só **Sair** e não pergunta. Aparece em todos os momentos, menos durante *Analisando a letra…* |
| **Volume** e **Voz guia** | O volume do vídeo e o da [voz guia](18-voz-guia.md), na TV. **Voz guia** só aparece nas músicas que têm voz guia, e pede a mesma confirmação de treino do player (**Ligar a voz guia?**). |
| **Painel** | Troca o modo do painel na TV (completo, compacto, oculto), como a tecla H no player. |
| **Pular análise da letra** | Durante *Analisando a letra…*, como no [player](17-pontuacao-pela-letra.md#cantando-no-modo-letra). |

Com a música tocando ou pausada, **Pular (sem nota)** e **Sair (sem nota)** pausam a música e perguntam antes, porque a apresentação se perde:

- **Pular sem salvar?** *"Esta apresentação é descartada (não fica nota nem histórico) e a fila passa para a próxima música."*
- **Sair sem salvar?** *"Esta apresentação é descartada: não fica nota nem histórico."*

**Continuar cantando** fecha a pergunta e a música continua; **Pular sem salvar** ou **Sair sem salvar** confirma. Para guardar a nota antes do fim, use **Terminar e ver a nota**.

Pelo teclado, a barra vem depois de toda a tela atual na ordem do **Tab**. Para chegar nela de uma vez, aperte **Tab** logo ao abrir uma tela: o primeiro item é **Ir para o controle da TV**.

Você pode navegar pelo app à vontade enquanto a TV canta: montar a fila, ver o ranking, procurar músicas.

### O que fica bloqueado enquanto a TV canta

Algumas coisas disputariam o microfone ou o processador com quem está cantando. Por isso, elas ficam desativadas até a música acabar, com o motivo embaixo do botão (*"A TV está cantando agora: espere a música acabar ou encerre pela barra da TV."*):

- o [teste de vazamento](04-microfone.md#teste-de-vazamento) e a [medição da latência](04-microfone.md#5-latência-atraso);
- a [gravação cantada da referência](05-referencia-melodica.md#gravar-cantando);
- **Cantar**: qualquer **Cantar** do app mostra o mesmo aviso, e o **Cantar** da Fila fica desativado;
- **[Preparar voz guia](18-voz-guia.md#preparar-voz-guia)**.

## O som na TV: refaça a medição da latência

O app toca o som na **saída de som padrão do Windows**. Se ela for a TV (pelo HDMI), o som sai nas caixas da TV, e o atraso muda: TVs costumam atrasar o som mais que as caixas do notebook.

Sempre que trocar a saída de som (das caixas do notebook para a TV, ou o contrário):

1. refaça a **[medição da latência](04-microfone.md#medir-automaticamente-recomendado)**, com o som saindo por onde vai sair na hora de cantar;
2. refaça também o **[teste de vazamento](04-microfone.md#teste-de-vazamento)**, porque as caixas e o volume mudaram.

Faça isso com a tela da TV fechada, ou entre uma música e outra: durante a música, a medição e o teste ficam bloqueados.

---

[← Voz guia](18-voz-guia.md) · [Índice](README.md)
