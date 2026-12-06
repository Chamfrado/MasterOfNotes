# 6. Cantar

[← Referência melódica](05-referencia-melodica.md) · [Índice](README.md) · [Próximo: Como a pontuação funciona →](07-pontuacao.md)

## Abrir o player

Há três caminhos:

- **Biblioteca → Cantar**, no cartão da música;
- **Cantar**, no topo da tela da música;
- **Cantar**, na rodada atual de uma partida (veja [Modos de jogo](08-modos-de-jogo.md)).

Cantando pela Biblioteca, a apresentação fica **sem nome de cantor** e aparece como *Anônimo* no ranking. Para registrar seu nome, use o modo **Solo** em **Jogar** (veja [Modos de jogo](08-modos-de-jogo.md#solo)).

O player ocupa a janela toda (o menu some). Aparece o nome da música e o botão **Começar**. Clique nele (ou aperte Enter: ele já vem selecionado): vem a contagem **3, 2, 1** e o vídeo começa.

Embaixo do botão, uma linha lembra os atalhos: *Espaço pausa · ← → pulam 5 s · ↑ ↓ volume · H painel · F tela cheia · Esc sai*.

Se a apresentação não vai valer ranking, ou nem vai ter nota, o player avisa antes de começar e o botão vira **Começar como treino**. Veja [Avisos antes de começar](#avisos-antes-de-começar).

![Animação: começar a cantar.](media/cantar-comecar.gif)

*Na animação: na Biblioteca, clique em Cantar; o player mostra o título e o botão Começar; contagem 3-2-1; o vídeo começa com o painel de afinação e a pontuação no alto. Música de teste própria do projeto e notas ilustrativas.*

Vídeo opcional: [o fluxo completo, do Começar ao Resultado](media/cantar-fluxo-completo.webm) (arquivo WebM de 3 MB). O GitHub não toca o vídeo na própria página: clique em **View raw** ou no botão de download e abra o arquivo no navegador ou num reprodutor de vídeo.

## Durante a música

![Player durante a música: no alto à esquerda, o painel com a nota alvo (em solfejo, como Ré4), a avaliação do momento e a bolinha de afinação; no alto à direita, a pontuação parcial; logo abaixo, de uma borda à outra, a faixa das notas com o rastro da voz; embaixo, a linha da letra e a barra de controles.](media/cantar-painel-completo.png)

*Notas e pontuação ilustrativas.*

### O painel de feedback

No alto da tela:

- **À esquerda, a nota que você deve cantar** (por exemplo, *Ré4*; veja [nome das notas](14-glossario.md#nome-das-notas)) e uma avaliação dos últimos instantes: **Excelente**, **Muito bom**, **Bom**, **Precisa melhorar** ou **Não detectado** (o app não ouviu voz).
- **A bolinha** mostra sua afinação: no centro = afinado; à direita = você está **acima** da nota (mais agudo); à esquerda = **abaixo** (mais grave).
- **À direita, a pontuação parcial**, que considera só as notas que já terminaram. Se a apresentação for treino, aparece o selo **Treino**.
- Nos trechos sem canto (introdução, solos), aparece *"Aguardando a próxima nota…"*. Esses trechos não contam para a nota.

### A faixa das notas e a letra

- **A faixa das notas**, logo abaixo do painel, mostra as notas da [referência melódica](05-referencia-melodica.md) passando da direita para a esquerda. As notas são rosa. A linha branca vertical marca o agora: a nota que cruza a linha, em amarelo, é a que você deve cantar, e as notas mais altas na faixa são as mais agudas. A sua voz aparece como um rastro colorido dos últimos 2 segundos: verde quando está muito boa, azul quando está boa e amarela quando precisa melhorar. A mesma avaliação aparece em palavras no painel (**Excelente**, **Muito bom**…). Se a leitura errar a oitava por um instante, o rastro não pisca; quando você troca de oitava de verdade, ele acompanha um instante depois. A faixa só aparece em músicas com referência.
- **A linha da letra**, um pouco acima da barra de controles, mostra a linha que está sendo cantada, em letra grande, e a próxima, menor, embaixo. Ela só aparece em músicas com [letra](17-pontuacao-pela-letra.md) guardada, mesmo com a pontuação pela letra desligada.

Se o vídeo já traz a letra dele, as duas podem aparecer ao mesmo tempo. Nesse caso, use o modo **Oculto**.

O painel tem três modos. Troque com a tecla **H** ou o botão **Painel**:

| Modo | Mostra |
|---|---|
| **Completo** | Nota, afinação, pontuação, faixa das notas e letra |
| **Compacto** | Pontuação e letra |
| **Oculto** | Nada |

![Animação: modos do painel.](media/cantar-painel-modos.gif)

*Na animação: a tecla H alterna o painel entre completo, compacto e oculto.*

O modo escolhido fica salvo. Ele também pode ser escolhido em [Ajustes](10-ajustes-e-modo-tv.md).

### Controles

Mexa o mouse ou aperte uma tecla para mostrar os controles. Eles somem sozinhos depois de 3 segundos.

![Barra de controles: tempo, barra de posição, botão Continuar, Volume, Voz guia (G), Painel: completo (H), Tela cheia (F) e Sair (Esc).](media/cantar-controles.png)

| Controle | Tecla | O que faz |
|---|---|---|
| **Pausar (Espaço)** / **Continuar (Espaço)** | Espaço | Pausa e retoma. Pausar não tira a apresentação do ranking. |
| Barra de posição | ← / → | Volta ou avança 5 segundos. Numa apresentação que vale ranking, pede confirmação (veja abaixo). |
| **Volume** | ↑ / ↓ | Sobe ou desce 5%. Fica salvo. |
| **Voz guia** | G | O volume da [voz guia](18-voz-guia.md), a voz do cantor original. Começa em 0 em cada música, e a tecla G liga (50%) e desliga. **Ligar faz a apresentação virar treino.** |
| **Painel** | H | Troca o modo do painel. |
| **Tela cheia** | F | Liga e desliga a tela cheia. |
| **Sair** | Esc | Sai do player. Com a música já começada, pergunta antes (veja abaixo). **Sair descarta a apresentação: nada é salvo.** |

As teclas valem com o foco em qualquer lugar do player, menos numa barra: com a barra de posição, o **Volume** ou a **Voz guia** selecionados (por exemplo, depois de clicar neles), as setas mexem nessa barra, e na de posição cada toque anda 1 segundo. Com um botão selecionado, Espaço e Enter apertam esse botão. Com uma janela de confirmação aberta, as teclas ficam paradas até você responder.

### Sair no meio da música

Depois da contagem, **Sair** (ou Esc) pausa a música e pergunta **Sair sem salvar?**: *"Se sair agora, esta apresentação é descartada: não fica nota nem histórico."*

- **Continuar cantando**: fecha a pergunta e a música continua de onde parou.
- **Sair sem salvar**: sai do player. Não fica nota, nem histórico, nem treino.

Pelo teclado, a janela abre com **Continuar cantando** selecionado: Enter ou Esc continuam a música. Para sair, Tab até **Sair sem salvar** e Enter.

Antes da contagem, Esc sai direto. Para guardar a nota, deixe a música ir até o fim.

### Pular trecho = treino

Avançar ou voltar a música numa apresentação que vale ranking abre a pergunta **Pular trecho?**:

![Janela "Pular trecho?": Avançar ou voltar a música transforma esta apresentação em treino: a nota não entra no ranking. Botões Continuar valendo e Pular e virar treino.](media/cantar-pular-trecho.png)

- **Continuar valendo**: não pula, e a apresentação continua valendo.
- **Pular e virar treino**: pula, e a apresentação passa a ser treino. Aparece o selo **Treino — fora do ranking**.

Pelo teclado, **Continuar valendo** vem selecionado: Enter ou Esc não pulam. Para pular, Tab até **Pular e virar treino** e Enter.

## Valendo ranking ou treino?

Uma apresentação **vale ranking** quando:

1. a música tem **referência validada** ([Referência melódica](05-referencia-melodica.md#validar));
2. o **teste de vazamento** está aprovado para o microfone e o volume atuais ([Microfone](04-microfone.md#teste-de-vazamento));
3. você **não pula trechos** durante a música;
4. o **áudio do microfone chega sem falhas**: se mais de 5% do áudio se perder (por exemplo, um microfone USB com mau contato), a apresentação vira treino;
5. **pelo menos metade da música** é tocada;
6. você **não liga a [voz guia](18-voz-guia.md#ouvir-ao-cantar)**.

Senão, ela é **treino**: você recebe a nota, ela fica no histórico com o selo **Treino**, mas não entra no ranking (numa música sem referência, nem isso: veja [Música sem referência](#música-sem-referência)). O motivo aparece na tela [Resultado](#resultado). Os motivos que já se sabem antes de começar também aparecem no player, com a música pausada:

| Motivo mostrado | Como resolver |
|---|---|
| *Para valer ranking, faça o teste de vazamento na tela Microfone. Com fones de ouvido ele passa fácil.* | Faça o [teste de vazamento](04-microfone.md#teste-de-vazamento). |
| *A referência desta música ainda não foi validada: a apresentação é só treino.* | [Valide o alinhamento](05-referencia-melodica.md#validar). |
| *A referência desta música foi marcada como inválida: a apresentação é só treino.* | [Prepare outra referência](05-referencia-melodica.md). |
| *Esta música não tem referência melódica: não há nota, só as medidas do treino. Prepare a referência para pontuar.* | [Prepare uma referência](05-referencia-melodica.md). |

### Avisos antes de começar

Antes do **Começar**, o player avisa o que impede a apresentação de valer, com um botão que leva à correção. Havendo aviso, o botão vira **Começar como treino**. Pelo teclado, ele vem selecionado, e Shift+Tab leva ao botão do aviso.

| Aviso | Botão | Quando |
|---|---|---|
| *Esta música ainda não tem referência: você canta, mas não ganha nota.* | **Preparar referência** | A música não tem [referência melódica](05-referencia-melodica.md). |
| *A referência desta música foi marcada como inválida: você canta, mas não ganha nota.* | **Preparar referência** | A referência foi [marcada como inválida](05-referencia-melodica.md#validar). |
| *A referência desta música ainda está sendo preparada: esta vez é treino.* | — | A referência ainda está sendo gerada. |
| *A referência ainda não foi conferida: esta vez é treino.* | **Conferir referência** | A referência está **a conferir**: [confira e valide](05-referencia-melodica.md#validar). |
| *Para valer ranking, faça antes o teste de vazamento do microfone.* | **Fazer teste** | A referência está validada, mas o [teste de vazamento](04-microfone.md#teste-de-vazamento) não foi feito ou precisa ser refeito. |

![Antes de começar: aviso "Para valer ranking, faça antes o teste de vazamento do microfone.", botão Fazer teste e botão Começar como treino.](media/cantar-treino-vazamento.png)

### Aviso: o microfone está captando a música

Se o app ouvir som no microfone nos trechos em que ninguém deveria estar cantando, aparece:

![Aviso no player: "O microfone está captando a música — use fones de ouvido."](media/cantar-aviso-vazamento.png)

Use fones de ouvido ou baixe o volume.

## Resultado

Quando o vídeo termina, aparece a tela **Resultado**.

![Tela Resultado: nota 87,4, "Novo recorde pessoal!", Afinação 91%, Ritmo 80%, Sustentação 86%, Cobertura 90%, "36 de 40 notas acertadas · recorde da música: 92,1" e os botões Cantar de novo, Ver ranking e Outra música.](media/resultado.png)

*Valores ilustrativos.*

- **A nota**, de 0 a 100.
- **Novo recorde pessoal!** quando você iguala ou supera a sua melhor nota nessa música.
- **Afinação** (*quão perto da nota*), **Ritmo** (*no tempo certo*), **Sustentação** (*segurou a nota*) e **Cobertura** (*quanto da melodia você cantou*), em porcentagem, cada uma com essa explicação curta embaixo. Os detalhes estão em [Como a pontuação funciona](07-pontuacao.md).
- Quantas notas você acertou e o recorde da música.
- Botões: **Cantar de novo** (já com o foco, para o Enter), **Ver ranking** e **Outra música**. Numa música sem referência não há nota, e o **Ver ranking** não aparece. Numa partida com rodadas, o botão principal é **Voltar para a partida**.
- Com a [pontuação pela letra](17-pontuacao-pela-letra.md#o-resultado) ligada, o Resultado vem depois de **Analisando a letra…** e mostra também como a nota foi feita e o cartão **Letra: X de Y palavras**.

### Quando a apresentação valeu como treino

Logo abaixo da nota aparece um cartão amarelo com o selo **Treino — fora do ranking** e o motivo. Quando há uma correção direta, o cartão traz um botão que leva até ela.

![Resultado de uma apresentação de treino: nota, cartão "Treino — fora do ranking" com o motivo "Para valer ranking, faça o teste de vazamento na tela Microfone. Com fones de ouvido ele passa fácil." e o botão Fazer teste de vazamento, seguido das partes da nota em porcentagem.](media/resultado-treino.png)

*Valores ilustrativos.*

| Motivo mostrado | Botão | O que fazer |
|---|---|---|
| *Para valer ranking, faça o teste de vazamento na tela Microfone. Com fones de ouvido ele passa fácil.* | **Fazer teste de vazamento** | Faça o [teste](04-microfone.md#teste-de-vazamento) e cante de novo. |
| *A referência desta música ainda não foi validada: a apresentação é só treino.* | **Abrir referência** | [Confira e valide o alinhamento](05-referencia-melodica.md#validar). |
| *A referência desta música foi marcada como inválida: a apresentação é só treino.* | **Preparar referência** | [Prepare outra referência](05-referencia-melodica.md). |
| *Esta música não tem referência melódica: não há nota, só as medidas do treino. Prepare a referência para pontuar.* | **Preparar referência** | [Prepare uma referência](05-referencia-melodica.md). |
| *Você avançou ou voltou a música: esta apresentação conta como treino.* | — | Cante de novo sem pular trechos. |
| *Voz guia ligada: esta vez é treino.* | — | Cante de novo com a [voz guia](18-voz-guia.md#ouvir-ao-cantar) desligada. |
| *O áudio do microfone teve falhas (N% do áudio não chegou): esta apresentação conta como treino.* | — | Confira o cabo ou a conexão USB do microfone, feche programas pesados e cante de novo. |
| *Menos da metade da música foi tocada: a apresentação valeu como treino.* | — | Cante a música até o fim. |

### Música sem referência

Sem referência não há nota, e a apresentação não fica no histórico. O cartão de treino aparece com o botão **Preparar referência**, e embaixo vêm só as **Medidas do treino (fora do ranking)**:

- **Tempo cantando**: em quanto da música o app ouviu voz;
- **Estabilidade da afinação**: o quanto sua voz ficou firme, sem oscilar, em cada nota que você sustentou.

![Resultado sem referência: cartão "Treino — fora do ranking" com o motivo "Esta música não tem referência melódica: não há nota, só as medidas do treino. Prepare a referência para pontuar." e o botão Preparar referência; abaixo, as medidas Tempo cantando 72% e Estabilidade da afinação 64%.](media/resultado-sem-referencia.png)

*Valores ilustrativos.*

---

[← Referência melódica](05-referencia-melodica.md) · [Índice](README.md) · [Próximo: Como a pontuação funciona →](07-pontuacao.md)
