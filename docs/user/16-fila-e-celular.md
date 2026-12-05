# 16. Fila e celular

[← Músicas do YouTube](15-musicas-do-youtube.md) · [Índice](README.md)

Para uma noite de karaokê com amigos: cada pessoa escolhe a música que quer cantar, a música entra numa **fila**, e o app vai tocando uma depois da outra. Enquanto alguém canta, o app já prepara as próximas. Os convidados podem pôr músicas na fila **pelo celular**, sem ir até o computador.

<!-- ❓ Onde fica a tela Fila (item do menu do topo ou dentro de Jogar) e os rótulos dos botões que a SPEC-016 não fixa: conferir quando a UI entrar em main. -->

## A fila

### Montar a fila

Para cada pedido, informe:

- **quem vai cantar**: um nome de 1 a 40 letras. Se a pessoa já cantou antes no app, o nome é reconhecido (maiúsculas e minúsculas não fazem diferença), e as notas dela continuam juntas;
- **a música**: uma da sua [biblioteca](03-biblioteca.md) ou um vídeo do [YouTube](15-musicas-do-youtube.md) (busca ou link). Um vídeo do YouTube entra na fila na hora e é preparado em segundo plano.

A fila aceita até 100 pedidos esperando a vez.

<!-- TODO screenshot: media/fila.png — tela Fila com 4 pedidos de exemplo (nomes e músicas inventados) em estados diferentes, e o placar da noite ao lado. -->

### O que cada estado significa

| Estado | O que significa | O que fazer |
|---|---|---|
| **Preparando** | O app está baixando o vídeo ou criando a referência, com o progresso. | Esperar. A música só pode ser tocada quando ficar pronta. |
| **Pronta** | Pode tocar, com referência. | Cantar. |
| **Sem referência** | Pode tocar, mas sem nota: canta-se só por diversão (treino). A mensagem diz o motivo, por exemplo *"Instale o modelo de separação em Ajustes para preparar a referência"* ou *"O karaokê parece estar em outro tom ou andamento que o clipe. Escolha outro clipe ou use Gravar cantando."* | Cantar mesmo assim, ou resolver o motivo. |
| **Precisa do clipe oficial** | É um vídeo de karaokê, e o app precisa do videoclipe da música para criar a referência. Já pode tocar como treino. | Escolher o clipe: veja [Vídeo de karaokê](15-musicas-do-youtube.md#vídeo-de-karaokê-sem-a-voz). |
| **Falhou** | Algo deu errado no download ou no preparo. A mensagem explica o quê. | **Tentar de novo**. Se o problema for o YouTube, veja [Atualizar yt-dlp](15-musicas-do-youtube.md#quando-parar-de-funcionar-atualizar-yt-dlp). |

O app prepara **uma música por vez**, na ordem da fila. Por isso, ponha os pedidos com antecedência: quem pede cedo tem a música pronta quando chega a vez.

### Organizar

No computador, quem comanda a noite pode:

- **remover** um pedido;
- **mudar a ordem**;
- **pular** um pedido (ele sai da vez sem ser cantado);
- **tocar** um pedido.

O celular não pode fazer nada disso (veja [O que o celular pode fazer](#o-que-o-celular-pode-fazer)).

### Cantar

1. Clique em **Cantar** no pedido da vez. O app abre o [player](06-cantar.md) já com o nome de quem canta.
2. Cante normalmente. A nota vale como qualquer outra apresentação, com as mesmas regras de [ranking e treino](06-cantar.md).
3. No fim da música, o app volta para a fila e conta **10 segundos** até a próxima música que pode ser tocada. Para parar a contagem, clique em **Cancelar**.

Pedidos ainda **preparando** são pulados pela contagem até ficarem prontos.

### Fechou o app no meio?

A fila continua ali ao abrir de novo. Uma música que estava sendo preparada recomeça o preparo sozinha.

## Placar da noite e ranking oficial

A fila tem um **placar da noite**: a **melhor nota de cada pessoa** nesta noite, da maior para a menor, com quantas músicas cada uma cantou. Em caso de empate, fica na frente quem chegou primeiro ao placar.

O placar da noite e o [ranking](09-ranking-e-historico.md) da música **são coisas diferentes**:

| | Placar da noite | Ranking oficial da música |
|---|---|---|
| O que conta | Toda apresentação com nota nesta noite, **mesmo as de treino** | Só as apresentações que **valem ranking** |
| Precisa de referência validada? | Não: basta a música ter nota | **Sim**: só conta com a [referência validada](05-referencia-melodica.md#validar) e o [teste de vazamento](04-microfone.md#teste-de-vazamento) aprovado |
| Dura | Esta noite | Para sempre |

Exemplo *(nomes e notas inventados)*: a Ana cantou duas vezes (60 e 80, uma delas como treino) e o Beto uma vez (70). O placar da noite mostra **Ana 80 (2 músicas)** e **Beto 70 (1 música)**. No ranking oficial da música, só entra a apresentação da Ana que valia ranking.

Por isso, uma música baixada do YouTube que ainda está com a referência **experimental** pontua no placar da noite, mas não no ranking oficial. Para ela valer ranking, revise e valide a referência.

### Encerrar a noite

Clique em **Encerrar a noite** quando a festa acabar. A fila é fechada, e o placar fica guardado em **[Jogar → Histórico](09-ranking-e-historico.md#histórico-de-partidas)**. Na próxima vez, começa uma fila nova, vazia.

## Pedir músicas pelo celular

Os convidados podem ver a fila e pedir músicas pelo navegador do celular, lendo um **QR code**. Não precisa instalar nenhum app no celular, nem ter internet: a conversa acontece só dentro do Wi-Fi da casa.

### Ligar o acesso pelo celular

1. Na tela **Fila**, ou em **[Ajustes](10-ajustes-e-modo-tv.md#celular) → Celular**, ligue o acesso pelo celular. <!-- ❓ rótulo do botão/chave de ligar e desligar não está na SPEC-017 -->
2. O app mostra um **QR code** e, embaixo, o **endereço em texto** (algo como `http://192.168.0.10:41420/?t=…`), para quem não consegue ler o QR.
3. **Todos precisam estar no mesmo Wi-Fi do computador.**
4. No celular, abra a câmera e aponte para o QR code (ou digite o endereço no navegador). A página da fila abre.

O acesso vem **desligado** e não liga sozinho quando o app abre: ligue a cada festa.

<!-- TODO screenshot: media/celular-qr.png — cartão do QR code com o endereço em texto e o aviso do mesmo Wi-Fi (QR e endereço de exemplo). -->

### A primeira vez: o aviso do Firewall do Windows

Na primeira vez que você liga o acesso, o Windows pode mostrar uma janela do **Firewall do Windows Defender** perguntando se o Master Of Notes pode se comunicar nas redes.

- **Marque só "Redes privadas"** (a rede da sua casa).
- **Deixe "Redes públicas" desmarcado** (aeroporto, café, hotel).
- Clique em **Permitir acesso**.

<!-- TODO screenshot: media/celular-firewall.png — janela do Firewall do Windows com só Redes privadas marcado (se não for possível capturar, manter só o texto). ❓ textos exatos da janela do Windows em pt-BR a conferir na captura. -->

Assim, o celular só consegue falar com o app na rede de casa, nunca numa rede pública. Se você liberou também as redes públicas por engano, veja [no FAQ](13-problemas-e-faq.md#liberei-o-firewall-em-rede-pública-por-engano).

> **O Windows precisa considerar o seu Wi-Fi uma rede privada.** Se o celular não consegue abrir a página, confira em **Configurações do Windows → Rede e Internet → Wi-Fi → (a sua rede) → Tipo de perfil de rede** se está marcado **Rede privada**. Numa rede marcada como **Rede pública**, o Windows bloqueia o acesso. Só mude para privada a rede da sua casa, nunca a de um lugar público.

### O que o celular pode fazer

Pela página no celular, os convidados podem:

- **ver a fila**: a posição, quem canta, a música, o estado (preparando, pronta, sem referência, precisa do clipe oficial) e quem está cantando agora. A página se atualiza sozinha a cada 2 segundos;
- **pedir uma música**: buscar na **biblioteca** do computador ou no **YouTube** (ou colar um link), digitar o nome de quem vai cantar e adicionar. O celular lembra o nome para o próximo pedido;
- **escolher o clipe oficial** de um karaokê, na hora de pedir ou depois, num pedido marcado **precisa do clipe oficial**.

O celular **não pode** remover nem reordenar pedidos, tocar músicas, mudar ajustes nem ver arquivos do computador. Isso fica só no computador.

Se as [ferramentas do YouTube](15-musicas-do-youtube.md#instalar-as-ferramentas) não estiverem instaladas no computador, a busca no YouTube não aparece no celular: só a biblioteca e o link colado.

<!-- TODO screenshot: media/celular-pagina.png — página do celular (largura de telefone) com a fila de exemplo e o formulário de pedido. -->

### Limites

Para ninguém encher a fila sem querer (ou de propósito), cada celular pode fazer até **20 pedidos por minuto** e **10 buscas no YouTube por minuto**. Passou disso, a página mostra uma mensagem e é só esperar um pouco. Os pedidos seguem os mesmos limites da fila: nome de 1 a 40 letras e até 100 pedidos esperando.

### Gerar novo código e desligar

- **Gerar novo código** troca o QR code. Os celulares que entraram com o código antigo param de funcionar e precisam ler o novo. Use se alguém de fora da festa fotografou o QR, ou para "expulsar" todos os celulares de uma vez.
- **Desligar** o acesso fecha a porta para os celulares. A página no celular mostra *"O acesso pelo celular foi desligado no computador."* <!-- ❓ rótulo do botão de desligar -->
- O código também muda toda vez que você liga o acesso de novo.

### Segurança, em resumo

- **Só quem tem o QR code** (ou o endereço completo) consegue usar a página. Trate o QR como a senha da festa.
- O acesso **só funciona dentro da rede local**: pedidos vindos da internet são recusados.
- O tráfego dentro do Wi-Fi **não é criptografado**. O que passa por ele são nomes de pessoas e de músicas, nada de senha ou dado pessoal sensível.
- O código **não é gravado** no computador.

Para quem precisa configurar a rede: o app usa a porta 41420 (ou a próxima livre, até 41429).

---

[← Músicas do YouTube](15-musicas-do-youtube.md) · [Índice](README.md)
