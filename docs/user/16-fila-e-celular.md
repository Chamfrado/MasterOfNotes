# 16. Fila e celular

[← Músicas do YouTube](15-musicas-do-youtube.md) · [Índice](README.md) · [Próximo: Pontuação pela letra →](17-pontuacao-pela-letra.md)

Para uma noite de karaokê com amigos: cada pessoa escolhe a música que quer cantar, a música entra numa **fila**, e o app vai tocando uma depois da outra. Enquanto alguém canta, o app já prepara as próximas. Os convidados podem pôr músicas na fila **pelo celular**, sem ir até o computador.

## A fila

Clique em **Fila** no menu do topo. A tela mostra a fila, o formulário **Adicionar à fila**, o **Placar da noite** e o cartão **Celular**.

![Tela Fila: a lista com quatro pedidos de exemplo (quem canta, a música e a situação de cada um, com os botões Cantar, Subir, Descer, Pular e Remover), o formulário Adicionar à fila, o Placar da noite e o cartão Celular.](media/fila.png)

*Nomes, músicas e notas de exemplo.*

### Adicionar à fila

1. Em **Quem vai cantar**, digite o nome (até 40 caracteres). Se a pessoa já cantou antes no app, o nome é reconhecido e as notas dela ficam juntas. Maiúsculas e minúsculas não fazem diferença, nem com acento: **Érica** e **ÉRICA** são a mesma pessoa no placar. Nomes com caracteres invisíveis ou de controle (às vezes colados sem querer de outro app) são recusados: *"O nome tem caracteres não permitidos."*
2. Em **De onde vem a música**, escolha:
   - **Da biblioteca**: digite em **Buscar na biblioteca** (título, artista ou arquivo) e clique em **Adicionar** na música.
   - **Do YouTube**: use **Buscar no YouTube ou colar um link** e clique em **Adicionar** no resultado. O vídeo entra na fila na hora e é preparado em segundo plano (veja [Músicas do YouTube](15-musicas-do-youtube.md)). Se o resultado parece karaokê, o app pede o clipe oficial; para pular, clique em **Adicionar sem o clipe (escolher depois)**.
3. Aparece *"<nome> entrou na fila."*

A fila aceita até 100 pedidos esperando a vez. Sem as ferramentas do YouTube instaladas, a opção **Do YouTube** avisa *"Para buscar e baixar do YouTube, instale primeiro as ferramentas em Ajustes → YouTube."*

### O que cada situação significa

Cada pedido mostra quem canta, a música e um selo com a situação:

| Selo | O que significa | O que fazer |
|---|---|---|
| **Esperando o preparo** | Vídeo do YouTube esperando a vez de ser preparado. O app prepara uma música por vez. | Esperar. |
| **Baixando** / **Preparando** | O app está baixando o vídeo ou criando a referência. Ao lado, a etapa e a porcentagem (*baixando*, *separando a voz*, *escrevendo as notas*…). | Esperar. A música só pode ser tocada quando o preparo termina. |
| **Pronta** | Pode tocar, com nota. | **Cantar**. |
| **Pronta, sem nota (treino)** | Pode tocar, mas a música não tem [referência melódica](05-referencia-melodica.md): canta-se só por diversão. | **Cantar** mesmo assim, ou dar uma referência à música. |
| **Sem referência** | Vídeo do YouTube que ficou sem referência. A mensagem embaixo diz o motivo, por exemplo *"Instale o modelo de separação em Ajustes → Referência automática para preparar a referência."* ou *"O karaokê parece estar em outro tom ou andamento que o clipe. Escolha outro clipe ou use Gravar cantando."* Pode tocar como treino. | Resolver o motivo e clicar em **Tentar de novo**, ou **Escolher clipe oficial** outra vez. |
| **Precisa do clipe oficial** | Vídeo de karaokê: o app precisa do videoclipe da música para criar a referência. Já pode tocar como treino. | **Escolher clipe oficial**: veja [Vídeo de karaokê](15-musicas-do-youtube.md#vídeo-de-karaokê-sem-a-voz). |
| **Falhou** | Algo deu errado no download ou no preparo. A mensagem explica o quê. | **Tentar de novo**. Se o problema for o YouTube, veja [Atualizar yt-dlp](15-musicas-do-youtube.md#quando-parar-de-funcionar-atualizar-yt-dlp). |
| **Cantando agora** | É a vez desta pessoa. | — |

As músicas são preparadas na ordem da fila. Por isso, ponha os pedidos com antecedência: quem pede cedo tem a música pronta quando chega a vez.

### Organizar

Cada pedido tem os botões:

- **Cantar**: toca o pedido agora (desativado enquanto ele não pode tocar);
- **↑ Subir** e **↓ Descer**: mudam a ordem;
- **Pular**: tira o pedido da vez sem cantar. Uma música pulada **não conta** no placar da noite, mesmo que alguém tenha começado a cantá-la;
- **Remover**: apaga o pedido da fila.

Isso só pode ser feito no computador. O celular não pode remover, reordenar nem tocar (veja [O que o celular pode fazer](#o-que-o-celular-pode-fazer)).

### Cantar e a próxima música

1. Clique em **Cantar** no pedido. O app abre o [player](06-cantar.md) já com o nome de quem canta.
2. Cante normalmente. A nota vale como qualquer outra apresentação, com as mesmas regras de [ranking e treino](06-cantar.md).
3. No fim, a tela **Resultado** mostra a nota. Clique em **Voltar para a fila**.
4. A Fila mostra o cartão **Próxima música**: *"<nome> canta <música> em 10 s"*, contando os segundos. Quando chega a zero, a próxima música começa sozinha. Clique em **Cantar agora** para não esperar ou em **Cancelar** para parar a contagem.

Com a [tela da TV](19-tela-da-tv.md) aberta, a música toca na TV, e o próximo da fila e a contagem aparecem lá. O notebook vira o controle.

Pedidos que ainda não podem tocar ficam de fora da contagem. Se nenhum estiver pronto, o cartão diz *"A próxima música começa assim que uma estiver pronta."* e espera.

### Fechou o app no meio?

A fila continua ali ao abrir de novo. Uma música que estava sendo preparada recomeça o preparo sozinha.

## Placar da noite e ranking oficial

O **Placar da noite** mostra a *"Melhor nota de cada pessoa hoje, valendo ranking ou não. O ranking das músicas não muda."* As colunas são **Posição**, **Nome**, **Melhor nota** e **Músicas** (quantas músicas a pessoa cantou com nota). Quem tem a mesma nota divide a posição, e quem cantou antes aparece primeiro. Antes da primeira nota, aparece *"Ninguém cantou com nota ainda."*

O placar da noite e o [ranking](09-ranking-e-historico.md) da música **são coisas diferentes**:

| | Placar da noite | Ranking oficial da música |
|---|---|---|
| O que conta | Toda apresentação com nota nesta noite, **mesmo as de treino** | Só as apresentações que **valem ranking** |
| Precisa de referência validada? | Não: basta a música ter nota | **Sim**: só conta com a [referência validada](05-referencia-melodica.md#validar) e o [teste de vazamento](04-microfone.md#teste-de-vazamento) aprovado |
| Dura | Esta noite | Para sempre |

Exemplo *(nomes e notas inventados)*: a Ana cantou duas vezes (60 e 80, uma delas como treino) e o Beto uma vez (70). O placar da noite mostra **Ana 80 (2 músicas)** e **Beto 70 (1 música)**. No ranking oficial da música, só entra a apresentação da Ana que valia ranking.

Por isso, uma música baixada do YouTube que ainda está com a referência **a conferir** pontua no placar da noite, mas não no ranking oficial. Para ela valer ranking, revise e valide a referência.

### Encerrar a noite

Quando a festa acabar, clique em **Encerrar a noite**. O app pergunta *"Encerrar a noite?"*: *"O placar fica no Histórico e a fila recomeça vazia. As músicas continuam na biblioteca."* Clique em **Encerrar a noite** para confirmar ou em **Continuar a noite** para voltar. Ao encerrar, aparece *"Noite encerrada. O placar está no Histórico."* O placar fica em **[Jogar → Histórico](09-ranking-e-historico.md#histórico-de-partidas)**.

## Pedir músicas pelo celular

Os convidados podem ver a fila e pedir músicas pelo navegador do celular, lendo um **QR code**. Não precisa instalar nenhum app no celular, nem ter internet: a conversa acontece só dentro do Wi-Fi da casa.

### Ligar o acesso pelo celular

1. No cartão **Celular**, na tela **Fila** ou em **[Ajustes](10-ajustes-e-modo-tv.md#celular)**, clique em **Ligar acesso pelo celular**.
2. O app mostra o **QR code** e, embaixo, *"Ou digite no navegador do celular:"* com o endereço em texto (algo como `http://192.168.0.10:41420/?t=…`).
3. **O celular e o computador precisam estar no mesmo Wi-Fi.** O cartão lembra disso: *"O celular e este computador precisam estar no mesmo Wi-Fi."*
4. No celular, abra a câmera e aponte para o QR code, ou digite o endereço no navegador. Abre a página **Fila do karaokê**.

O mesmo QR code aparece na [tela da TV](19-tela-da-tv.md), entre as músicas. Quem fechar a página no celular precisa escanear de novo: aberta sem o código, ela diz *"Escaneie o QR code na tela Fila do computador ou na TV, entre as músicas. Se você fechou esta página, é só escanear de novo."*

O acesso vem **desligado** e não liga sozinho quando o app abre: ligue a cada festa.

![Cartão Celular ligado: o QR code de exemplo, "Ou digite no navegador do celular:" com um endereço de exemplo, o aviso "O celular e este computador precisam estar no mesmo Wi-Fi." e os botões Gerar novo código e Desligar.](media/celular-qr.png)

### A primeira vez: o aviso do Firewall do Windows

Na primeira vez que você liga o acesso, o Windows pode abrir uma janela do **Firewall do Windows Defender** perguntando em quais redes o Master Of Notes pode receber conexões. **Essa liberação pede aprovação de administrador**: o Windows pode pedir a senha de um administrador do computador ou a confirmação de uma conta de administrador.

- **Deixe marcada só a opção de redes privadas** (a rede da sua casa).
- **Deixe desmarcada a de redes públicas** (aeroporto, café, hotel).
- Confirme para permitir o acesso.

Assim, o celular só consegue falar com o app na rede de casa, nunca numa rede pública.

**Se você não é administrador do computador**, peça a quem administra (por exemplo, quem cuida do computador da casa ou do trabalho) para aprovar essa janela, ou para liberar o Master Of Notes no Firewall do Windows só em redes privadas. **Sem essa liberação, o celular não conecta**, mesmo com o acesso ligado e no mesmo Wi-Fi. A fila continua funcionando normalmente no computador. Se você liberou também as redes públicas por engano, veja [no FAQ](13-problemas-e-faq.md#liberei-o-firewall-em-rede-pública-por-engano).

> **O Windows precisa considerar o seu Wi-Fi uma rede privada.** Se o celular não consegue abrir a página, confira em **Configurações do Windows → Rede e Internet → Wi-Fi → (a sua rede) → Tipo de perfil de rede** se está marcado **Rede privada**. Numa rede marcada como **Rede pública**, o Windows bloqueia o acesso. Só mude para privada a rede da sua casa, nunca a de um lugar público.

### O que o celular pode fazer

Na página **Fila do karaokê**, os convidados podem:

- **ver a fila**: quem está **Cantando agora**, e cada pedido com a posição, quem canta, a música e a situação (os [mesmos selos do computador](#o-que-cada-situação-significa)). A página se atualiza sozinha a cada 2 segundos;
- **achar a própria vez**: depois do primeiro pedido, o celular lembra o nome e mostra no alto da página onde a pessoa está: *"<nome>: a sua próxima música é a 3ª da fila; faltam 2 músicas antes."*, *"<nome>: a sua música é a próxima."* ou *"É a sua vez, <nome>!"*. Na lista, os pedidos dela vêm com **(você)**;
- **pedir uma música** em **Adicionar música**: digitar em **Quem vai cantar**, escolher **Da biblioteca** ou **Do YouTube** (buscar ou colar um link) e tocar em **Adicionar**. A resposta aparece num aviso que some sozinho: *"Pronto! <nome> entrou na fila, na 4ª posição."* O celular lembra o nome para o próximo pedido;
- **escolher o clipe oficial** de um karaokê: na hora de pedir (ou **Adicionar sem o clipe**) ou depois, com **Escolher clipe oficial** num pedido marcado **Precisa do clipe oficial**.

O celular **não pode** remover nem reordenar pedidos, tocar músicas, mudar ajustes nem ver arquivos do computador. Isso fica só no computador. Um pedido que **Falhou** também só se resolve lá, e o celular diz *"Peça a quem está no computador."*

As janelas da página (como a do clipe oficial) têm um **✕** no alto para fechar, útil quando a janela não cabe inteira na tela do celular.

**Se o celular perder a conexão** (saiu do Wi-Fi, o computador dormiu, o app fechou ou o acesso foi desligado), a página mostra *"Não foi possível falar com o computador. Confira se o celular está no mesmo Wi-Fi e se o app está aberto."* e avisa de quando é a fila na tela (*"A fila abaixo é de 30 segundos atrás."*). Enquanto isso, o formulário fica desativado. Veja [O celular não abre a página da fila](13-problemas-e-faq.md#o-celular-não-abre-a-página-da-fila).

Se as [ferramentas do YouTube](15-musicas-do-youtube.md#instalar-as-ferramentas) não estiverem instaladas no computador, a página avisa *"A busca no YouTube não está disponível: as ferramentas não estão instaladas no computador. Cole um link do YouTube ou escolha da biblioteca."*, e o campo vira **Colar um link do YouTube**.

![Página Fila do karaokê num celular (360 px de largura): quem está cantando agora, a fila de exemplo com os selos de situação e o formulário Adicionar música com Quem vai cantar, De onde vem a música e o campo de busca.](media/celular-pagina.png)

*Página de exemplo, com dados inventados.*

### Limites

Para ninguém encher a fila sem querer (ou de propósito), cada celular pode fazer até **20 pedidos por minuto** e **10 buscas no YouTube por minuto**. Escolher o clipe oficial conta como pedido, e as sugestões de clipe contam como busca. Passou disso, a página mostra *"Muitos pedidos em pouco tempo. Espere um minuto e tente de novo."* Os pedidos seguem os mesmos limites da fila: nome de até 40 caracteres (um nome com símbolos estranhos é recusado: *"O nome tem caracteres não permitidos."*) e até 100 pedidos esperando.

### Gerar novo código e desligar

- **Gerar novo código** troca o QR code (*"Novo código gerado. Os celulares precisam escanear de novo."*). Quem entrou com o código antigo vê no celular *"Este código não vale mais. Escaneie o QR code na tela Fila do computador ou na TV, entre as músicas. Se você fechou esta página, é só escanear de novo."* Use se alguém de fora da festa fotografou o QR, ou para tirar todos os celulares de uma vez.
- **Desligar** fecha a porta para os celulares (*"Acesso pelo celular desligado."*). A página no celular mostra *"Não foi possível falar com o computador. Confira se o celular está no mesmo Wi-Fi e se o app está aberto."* (a mesma mensagem de quando o celular perde a conexão, porque de lá não dá para saber a diferença).
- O código também muda toda vez que você liga o acesso de novo.

### Segurança, em resumo

- **Só quem tem o QR code** (ou o endereço completo) consegue usar a página. Trate o QR como a senha da festa.
- O acesso **só funciona dentro da rede local**: pedidos vindos da internet são recusados.
- O tráfego dentro do Wi-Fi **não é criptografado**. O que passa por ele são nomes de pessoas e de músicas, nada de senha ou dado pessoal sensível.
- O código **não é gravado** no computador.

Para quem precisa configurar a rede: o app usa a porta 41420 (ou a próxima livre, até 41429).

---

[← Músicas do YouTube](15-musicas-do-youtube.md) · [Índice](README.md) · [Próximo: Pontuação pela letra →](17-pontuacao-pela-letra.md)
