# 19. Tela da TV

[← Voz guia](18-voz-guia.md) · [Índice](README.md)

<!-- RASCUNHO (T-021-06): texto pela SPEC-021. Conferir rótulos e mensagens com a UI do Agente 3 e pôr as capturas quando ela entrar em main. -->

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

Em **[Ajustes](10-ajustes-e-modo-tv.md) → Tela da TV**, clique para abrir a tela da TV. Há também um atalho na [Fila](16-fila-e-celular.md).

- A tela da TV abre **em tela cheia na TV**. O teclado e o mouse continuam no notebook.
- Com uma tela só, aparece *"Conecte a TV como tela estendida (Windows + P → Estender)."*
- Se a tela da TV já está aberta, o app só a traz para a frente.

Para fechar, use o botão de fechar a tela da TV, no mesmo lugar. Fechar o app no notebook fecha a TV também.

**Se a tela da TV fechar no meio de uma música** (por qualquer motivo, por exemplo o cabo solto), a música é interrompida e **nada é salvo**. O notebook avisa: *"A tela da TV foi fechada; a música foi interrompida."*

## O que a TV mostra

A TV usa sempre o texto grande, para ver de longe, e segue a opção **Reduzir movimento** de Ajustes. Ela não tem botões: tudo é controlado pelo notebook.

| Momento | O que aparece na TV |
|---|---|
| **Cantando** | O vídeo em tela cheia, a faixa das notas da referência com a nota que você está cantando, o placar e a linha atual da letra (com a próxima). |
| **Analisando a letra** | *Analisando a letra…*, com a barra de progresso (só no [modo letra](17-pontuacao-pela-letra.md)). |
| **Resultado** | A nota da música, por 10 segundos. Na fila, também o placar da noite. |
| **Entre músicas** | Quem canta a próxima (*Próximo: nome — música*), a contagem de 10 segundos e o início automático, o placar da noite e o QR code do celular. |

O QR code só aparece com o [acesso pelo celular](16-fila-e-celular.md#pedir-músicas-pelo-celular) ligado. Se você ligar o acesso com a TV aberta, o QR aparece sozinho. Com a fila vazia, a TV mostra *"Adicione músicas pelo notebook ou pelo celular."* e o QR.

## Controlar pelo notebook

Com a tela da TV aberta, todo **Cantar** do app (na Biblioteca, na tela da música, no Resultado, na Fila e nas partidas) manda a música para a TV, em vez de abrir o player no notebook.

Enquanto a TV toca uma música, o notebook mostra uma **barra de controle** fixa, em qualquer tela do app, com a música, o tempo e o placar:

| Controle | O que faz |
|---|---|
| **Pausar** / **Continuar** | Pausa e retoma a música na TV. |
| **Encerrar** | Termina a música agora e dá a nota. Com menos da metade da música tocada, a partida vira treino, como sempre. |
| **Pular** | Descarta a música sem salvar e passa para a próxima da fila. |
| **Sair** | Descarta a música sem salvar e volta a TV para a tela entre músicas. |
| **Volume** e **Voz guia** | O volume do vídeo e o da [voz guia](18-voz-guia.md), na TV. A voz guia pede a mesma confirmação de treino do player. |
| **Pular análise da letra** | Durante *Analisando a letra…*, como no [player](17-pontuacao-pela-letra.md#cantando-no-modo-letra). |

Você pode navegar pelo app à vontade enquanto a TV canta: montar a fila, ver o ranking, procurar músicas.

### O que fica bloqueado enquanto a TV canta

Algumas coisas disputariam o microfone ou o processador com quem está cantando. Por isso, elas ficam desativadas, com o motivo na tela, até a música acabar:

- o [teste de vazamento](04-microfone.md#teste-de-vazamento) e o [teste de latência](04-microfone.md#5-latência-atraso);
- a [gravação cantada da referência](05-referencia-melodica.md#gravar-cantando);
- **Cantar** fora da TV;
- **[Preparar voz guia](18-voz-guia.md#preparar-voz-guia)**.

## O som na TV: refaça o teste de latência

O app toca o som na **saída de som padrão do Windows**. Se ela for a TV (pelo HDMI), o som sai nas caixas da TV, e o atraso muda: TVs costumam atrasar o som mais que as caixas do notebook.

Sempre que trocar a saída de som (das caixas do notebook para a TV, ou o contrário):

1. refaça a **[medição de latência](04-microfone.md#medir-automaticamente-recomendado)**, com o som saindo por onde vai sair na hora de cantar;
2. refaça também o **[teste de vazamento](04-microfone.md#teste-de-vazamento)**, porque as caixas e o volume mudaram.

Faça isso com a tela da TV fechada, ou entre uma música e outra: durante a música, esses testes ficam bloqueados.

---

[← Voz guia](18-voz-guia.md) · [Índice](README.md)
