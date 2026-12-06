# 13. Solução de problemas e perguntas frequentes

[← Privacidade](12-privacidade.md) · [Índice](README.md) · [Próximo: Glossário →](14-glossario.md)

Quando algo dá errado, o app mostra uma mensagem em português e, quando faz sentido, um botão **Tentar de novo**. Erros nunca apagam seus dados.

## Vídeos e biblioteca

### O vídeo não toca / aparece "Formato incompatível"

O player mostra *"Este vídeo não pode ser reproduzido (formato ou codec não suportado). Converta para MP4 com vídeo H.264 e áudio AAC."* O Windows não consegue tocar a compressão desse arquivo dentro do app. Converta para **MP4 com vídeo H.264 e áudio AAC** e coloque o arquivo convertido na pasta da biblioteca. Veja [Formatos de vídeo](03-biblioteca.md#formatos-de-vídeo).

### "O arquivo desta música não foi encontrado: …"

A mensagem completa termina com *"Se ele está num disco externo, conecte o disco e tente de novo; se foi apagado, atualize a biblioteca."* O vídeo estava num disco externo ou pendrive desconectado, ou foi apagado. A música **não** fica marcada como *Formato incompatível*. Conecte o disco e clique em **Cantar** de novo. Se o arquivo foi apagado, clique em **Atualizar** na Biblioteca.

### "O vídeo não começou a tocar. Saia e tente de novo."

O vídeo carregou, mas não começou. Saia do player e clique em **Cantar** de novo. Se continuar, feche e abra o app. Se o vídeo voltar a não tocar só no meio da música, aparece *"O vídeo não voltou a tocar. Clique em Continuar para tentar de novo."*: a apresentação fica pausada, e **Continuar** tenta de novo.

### Uma música não aparece na Biblioteca

- O app só lista **MP4, MKV, WEBM, MOV e AVI**. Arquivos de áudio (MP3, WAV…) não entram. Se nenhum vídeo da pasta serve, a Biblioteca diz *"A pasta não tem vídeos compatíveis. Formatos aceitos: MP4, MKV, WEBM, MOV e AVI."*
- O arquivo está numa **subpasta**? Ligue **Procurar também nas subpastas** em [Ajustes](10-ajustes-e-modo-tv.md) e clique em **Atualizar** na Biblioteca.
- Você acabou de copiar o arquivo? Clique em **Atualizar**.
- O arquivo foi tirado da pasta? Músicas que somem da pasta saem da lista, mas o histórico delas fica guardado e volta se o arquivo voltar.

### "A pasta … não foi encontrada ou não está acessível."

A pasta da biblioteca sumiu ou está num disco desconectado. A mensagem completa diz o que fazer: *"Se ela está num disco externo, conecte o disco; senão, escolha outra pasta na Biblioteca."* Conectado o disco, clique em **Atualizar** na Biblioteca. Para escolher outra pasta, use **Trocar pasta** (veja [Escolher a pasta](03-biblioteca.md#escolher-a-pasta)).

### "Escolha uma pasta de músicas, não a unidade inteira."

Você escolheu a raiz de um disco (como `C:\` ou `D:\`). Crie ou escolha uma pasta só para os vídeos, como `D:\Karaokê`, e escolha essa pasta.

### Renomeei ou mudei um vídeo de lugar. Perdi o ranking?

Não, desde que ele continue dentro da pasta da biblioteca. O app reconhece o vídeo pelo conteúdo, não pelo nome. O título só acompanha o novo nome do arquivo se você nunca editou o título.

### A busca não encontra a música

A busca procura no título, no artista e no nome do arquivo. Confira se o título foi editado (clique em **Editar** na música).

## Microfone

### "Nenhum microfone encontrado"

1. Conecte o microfone e volte à tela **Microfone**.
2. Confira se o Windows permite o acesso: **Configurações → Privacidade e segurança → Microfone**, com o acesso ao microfone ligado e **Permitir que aplicativos da área de trabalho acessem o microfone** ligado.
3. Teste o microfone em **Configurações → Sistema → Som**.

### "O microfone escolhido não foi encontrado. Conecte-o ou escolha outro na tela Microfone."

O microfone escolhido em **Dispositivo de entrada** não está mais no computador: foi desconectado, ou é um fone Bluetooth desligado. Conecte o microfone ou escolha outro em **Dispositivo de entrada** na tela **Microfone**. Se ele estiver conectado e mesmo assim não aparecer, confira a permissão do Windows, como em ["Nenhum microfone encontrado"](#nenhum-microfone-encontrado).

### "O microfone não enviou áudio durante a calibração. Verifique a conexão e tente de novo."

O microfone escolhido não mandou som nenhum durante os 3 segundos da calibração. Confira o cabo (ou se o fone Bluetooth está ligado), se o dispositivo certo está escolhido em **Dispositivo de entrada** e se o Windows libera o microfone (veja ["Nenhum microfone encontrado"](#nenhum-microfone-encontrado)). Depois, clique em **Calibrar** de novo.

### O selo "Voz detectada" não acende

- Escolha o microfone certo em **Dispositivo de entrada**.
- Faça a **Calibração de ruído** em silêncio. Se calibrou com barulho, a voz pode ficar abaixo da linha do ruído.
- Cante mais perto do microfone ou aumente o volume de entrada no Windows.
- Veja [Microfone](04-microfone.md).

### A pontuação parece atrasada (ou adiantada) em relação ao que eu canto

Ajuste a **latência**: use **Medir latência** ou o controle **Ajuste fino da latência**. Veja [Latência](04-microfone.md#5-latência-atraso).

### O teste de vazamento reprova

O microfone está ouvindo a música das caixas de som. **Use fones de ouvido** ou **baixe o volume da música** e teste de novo. Veja [Teste de vazamento](04-microfone.md#teste-de-vazamento).

### Aparece "O microfone está captando a música — use fones de ouvido."

O mesmo problema, detectado durante a música. Use fones ou baixe o volume.

### A música parou com "O microfone parou de responder…"

A mensagem completa é *"A apresentação foi interrompida. O microfone parou de responder. Confira o cabo e se o Windows libera o microfone para apps (Configurações → Privacidade → Microfone)."* O microfone foi desconectado ou deixou de responder no meio da música (cabo solto, fone Bluetooth que desligou, outro programa que tomou o microfone). O app para a apresentação e **não salva nota nenhuma** dessa vez, porque parte do canto não foi ouvida. Reconecte o microfone, confira o nível em **Microfone** e cante de novo. Se acontecer na tela **Microfone**, a mensagem aparece no lugar do medidor: reconecte e escolha o dispositivo de novo. (Até a versão 0.1.5, o vídeo continuava tocando sem pontuar e sem aviso.)

### "O áudio do microfone teve falhas (N% do áudio não chegou): esta apresentação conta como treino."

O Windows perdeu pedaços do som do microfone durante a música. Acontece com o computador muito ocupado ou com um microfone USB com mau contato. Até 5% de áudio perdido não conta contra você: esses pedaços são tratados como áudio faltando, não como silêncio. Acima disso, a nota não seria confiável, e a apresentação vira treino. Para a próxima:

- confira o cabo; num microfone USB, troque de porta e evite extensões e hubs;
- feche os programas pesados (jogos, gravação de tela, navegador com muitas abas);
- num notebook, ligue na tomada.

Veja [Quando a apresentação valeu como treino](06-cantar.md#quando-a-apresentação-valeu-como-treino) e [Regras que muita gente pergunta](07-pontuacao.md#regras-que-muita-gente-pergunta).

### Posso cantar em dupla, com dois microfones ao mesmo tempo?

Não. O app ouve um microfone e uma voz por vez. No **Duelo**, cada pessoa canta na sua vez.

## Pontuação e ranking

### Minha apresentação virou treino

A tela Resultado mostra o motivo, e a tabela completa está em [Quando a apresentação valeu como treino](06-cantar.md#quando-a-apresentação-valeu-como-treino). Os motivos mais comuns: referência não validada, teste de vazamento não feito (ou volume aumentado depois do teste), trecho pulado, voz guia ligada, falhas no áudio do microfone e menos da metade da música tocada.

### Não aparece pontuação, só "Medidas do treino"

A música não tem referência melódica. Veja [Referência melódica](05-referencia-melodica.md).

### Não tenho o MIDI da música. Dá para pontuar?

Sim: crie a referência com [Gravar cantando](05-referencia-melodica.md#gravar-cantando). Quem grava deve conhecer bem a melodia e cantar afinado, de fones, porque as notas gravadas viram o gabarito de todo mundo.

### O que é um arquivo UltraStar? Onde consigo um?

É um arquivo de texto (`.txt`) com as notas e a letra de uma música, num formato criado pela comunidade de karaokê do UltraStar. O app **não inclui nem baixa** arquivos UltraStar: use só arquivos que você tem o direito de usar. Veja [Arquivos UltraStar](05-referencia-melodica.md#arquivos-ultrastar-txt).

### Importei um UltraStar e as notas estão adiantadas ou atrasadas

É o esperado: o arquivo segue o tempo da gravação original, e não o do seu vídeo. Use **Alinhar automaticamente** e confira sobre o vídeo antes de aplicar. Veja [Alinhar automaticamente](05-referencia-melodica.md#alinhar-automaticamente). Nas músicas do YouTube, que não têm esse botão, ajuste o atraso das notas à mão, como em [Alinhar com o vídeo](05-referencia-melodica.md#alinhar-com-o-vídeo).

### "Não foi possível alinhar com segurança"

O áudio do vídeo não tem a melodia da música (é um karaokê ou um instrumental), então o app não tem com o que comparar as notas. Ele não propõe nenhum atraso e não muda o atual. Ajuste à mão, conferindo as notas sobre o vídeo. Veja [Quando não dá para alinhar](05-referencia-melodica.md#alinhar-automaticamente).

### Não acho o botão Alinhar automaticamente

Ele não aparece nas músicas do YouTube: as notas delas já vêm no tempo do vídeo. Para um ajuste fino, use o controle **Atraso das notas** e clique em **Salvar atraso**.

### O UltraStar é de dueto. Dá para cantar as duas partes?

Não. O app importa só a parte do primeiro cantor (P1). No [Duelo](08-modos-de-jogo.md), as duas pessoas cantam essa mesma parte, cada uma na sua vez.

### Dá para o app tirar a melodia do próprio vídeo?

Sim, se o vídeo tem a voz do cantor e você instalou o modelo de separação: use [Gerar automaticamente](05-referencia-melodica.md#gerar-automaticamente-a-partir-do-vídeo). A referência gerada pode ter erros; revise antes de validar.

### "Não encontramos uma voz clara neste vídeo"

Há duas causas possíveis:

- o vídeo é de karaokê só com a música, sem a voz do cantor, então não há melodia para separar;
- a voz existe, mas está baixa demais na mixagem do vídeo.

Nos dois casos, nada é salvo. Use [Gravar cantando](05-referencia-melodica.md#gravar-cantando) ou importe um arquivo (MIDI ou UltraStar).

### "A voz deste vídeo está fraca"

A referência foi gerada, mas pode ter ficado incompleta. Revise as notas sobre o vídeo com atenção antes de validar. Se faltarem muitas notas, use [Gravar cantando](05-referencia-melodica.md#gravar-cantando) ou importe um arquivo (MIDI ou UltraStar).

### A referência gerada tem notas onde ninguém canta

Provavelmente é um solo de instrumento com vibrato parecido com o da voz (sax, violino, gaita, teclado), que a separação confundiu com o cantor; também pode ser uma fala, um efeito ou um eco. Na tela da referência, marque o trecho no vídeo e [apague as notas dele](05-referencia-melodica.md#apagar-notas-de-um-trecho), depois valide. Se os erros estão no próprio canto, use [Gravar cantando](05-referencia-melodica.md#gravar-cantando) ou importe um arquivo (MIDI ou UltraStar). Veja [Quando funciona](05-referencia-melodica.md#quando-funciona).

### Apaguei notas de um trecho e elas voltaram

As notas apagadas só ficam guardadas depois de **Salvar notas** ou **Validar alinhamento**. Antes disso, elas voltam se você sair da tela, clicar em **Salvar atraso** ou aplicar um atraso proposto. Apague de novo e salve. Ao validar, a mensagem diz o que foi salvo (*"Notas salvas e referência validada…"*). Veja [Apagar notas de um trecho](05-referencia-melodica.md#apagar-notas-de-um-trecho).

### O app recusou o arquivo do modelo

Aparece *"Este arquivo não é um dos modelos conhecidos (o conteúdo não confere). Baixe um modelo da lista, na fonte indicada, sem alterá-lo."* O app só aceita os modelos da lista em **Ajustes → Referência automática**, e o arquivo precisa ser exatamente o da fonte. Confira se baixou o arquivo indicado na lista e baixe de novo se o download pode ter sido interrompido.

### "Gerar automaticamente" me leva para Ajustes

Falta instalar o modelo de separação. Veja [Instalar o modelo de separação](05-referencia-melodica.md#instalar-o-modelo-de-separação).

### O botão "Escolher arquivo baixado…" está desativado

Marque antes **Li e aceito os termos da fonte; o modelo é de terceiros e o uso é de minha responsabilidade.**

### Gerar automaticamente está demorando

Leva cerca de 2,5 minutos para uma música de 4 minutos num processador de notebook recente, e mais em computadores mais lentos ou ocupados. Fique na tela da referência até terminar: sair dela cancela a geração. Para desistir, clique em **Cancelar**.

### "Não foi possível tocar o vídeo desta música."

O vídeo não tocou na tela da referência. Veja [O vídeo não toca](#o-vídeo-não-toca--aparece-formato-incompatível). Se o vídeo está num disco externo, confira se o disco está conectado.

### Gerar automaticamente parou com um erro

As mesmas mensagens podem aparecer no preparo das [músicas do YouTube](15-musicas-do-youtube.md) e em **Preparar voz guia**, que também separam a voz.

| Mensagem | O que fazer |
|---|---|
| *"Falta um componente do app para separar a voz. Reinstale o Master Of Notes."* | Rode o instalador de novo (veja [Instalação](01-instalacao.md#instalar)). Seus dados são mantidos. |
| *"O modelo de separação não funcionou. Remova e instale de novo em Ajustes → Referência automática."* | Em [Ajustes → Referência automática](10-ajustes-e-modo-tv.md#referência-automática), clique em **Remover** e instale o modelo de novo, com o arquivo baixado. |
| *"Não foi possível separar a voz desta música. Tente de novo."* | Tente de novo. Se continuar, prepare a referência de outro jeito: [Gravar cantando](05-referencia-melodica.md#gravar-cantando) ou [importe um arquivo (MIDI ou UltraStar)](05-referencia-melodica.md#importar). |
| *"Não foi possível ler o áudio deste vídeo. Tente de novo; se continuar, converta o vídeo para MP4 (H.264 e AAC)."* | Converta o vídeo e coloque o arquivo convertido na pasta da biblioteca (veja [Formatos de vídeo](03-biblioteca.md#formatos-de-vídeo)). |
| *"Música longa demais para a análise automática (máximo 20 minutos)."* | O app só gera a referência de músicas de até 20 minutos. Use [Gravar cantando](05-referencia-melodica.md#gravar-cantando) ou importe um arquivo. |
| *"Não foi possível ler o áudio deste vídeo. O arquivo pode não ter som ou usar um formato de áudio não suportado."* | O app não conseguiu tirar o áudio do vídeo. Converta para MP4 com vídeo H.264 e áudio AAC (veja [Formatos de vídeo](03-biblioteca.md#formatos-de-vídeo)). |
| *"Não foi possível ler o vídeo desta música. Confira se o arquivo ainda está na pasta e tente de novo."* | O arquivo não pôde ser lido. Confira se ele ainda está na pasta (e se o disco dele está conectado) e clique em **Atualizar** na Biblioteca. |
| *"O áudio desta música não está mais carregado. Tente de novo."* | Clique em **Gerar automaticamente** de novo, sem sair da tela da referência. |
| *"Já existe uma referência sendo gerada. Aguarde ou cancele."* | O app gera uma referência por vez. Espere a outra terminar ou cancele-a na tela dela. |
| *"O disco está cheio. Libere espaço e tente de novo."* | Veja [O disco está cheio](#o-disco-está-cheio-libere-espaço-e-tente-de-novo). |

### A gravação cantando não salvou nada

O app detectou menos de 3 notas. Confira se o microfone certo está escolhido e se o selo **Voz detectada** acende quando você canta (veja [Microfone](04-microfone.md)), e clique em **Gravar de novo**.

### A música não aparece para escolher na Festa, no Duelo ou no Desafio

Esses modos só mostram músicas com **referência validada** e que tocam neste computador. Valide a referência da música. Sem nenhuma música assim, a lista diz *"Nenhuma música disponível para este modo."* Se a referência de uma música escolhida deixar de estar validada antes de a partida ser criada, aparece *"… ainda não tem referência melódica validada; ela é necessária para pontuação competitiva."*, com o nome da música no começo Valide a referência dela ou escolha outra música. Veja [Modos de jogo](08-modos-de-jogo.md).

### Atualizei o app e o ranking da música recomeçou

É o esperado na versão 0.4.1: a pontuação mudou (versão 6 do cálculo), e comparar notas antigas com novas não seria justo. Nenhuma nota foi apagada. As antigas continuam no histórico da música (**Suas apresentações**, na tela da música) com o selo **Versão anterior**, mas saem do ranking atual, que recomeça com as notas feitas a partir desta versão. Veja [Versão anterior](09-ranking-e-historico.md#versão-anterior).

### Cantei igual e a nota mudou depois de atualizar

Na versão 0.4.1, o app passou a perdoar o pequeno atraso entre o vídeo e o microfone que ele mesmo causa (até 40 ms). Por isso:

- quem canta no tempo pode tirar um pouco mais, sobretudo em músicas com notas curtas;
- quem canta sempre um pouco atrasado também ganha um pouco;
- a mesma voz varia menos de uma apresentação para outra.

Errar a nota custa o mesmo de antes. A nota final também pode sair um pouco acima da parcial mostrada durante a música, porque esse desconto e o ajuste ao seu tom são feitos no fim. Veja [Ritmo](07-pontuacao.md#ritmo) e [Regras que muita gente pergunta](07-pontuacao.md#regras-que-muita-gente-pergunta).

### Minha nota não aparece no ranking

- O ranking é **por dificuldade**: confira se está olhando a mesma dificuldade em que você cantou.
- Apresentações de **treino** não entram.
- Se a referência ou o cálculo mudaram depois, a nota virou **Versão anterior**. Veja [Versão anterior](09-ranking-e-historico.md#versão-anterior).

### Cantei uma oitava abaixo do cantor. Perdi pontos?

Não. Oitava acima ou abaixo vale igual. Veja [Como a pontuação funciona](07-pontuacao.md#regras-que-muita-gente-pergunta).

### Cantei a música inteira em outro tom. Quanto perco?

Depende da distância. Um tom diferente da referência (que não seja oitava) é desafinação, e custa na afinação, que vale 65% da nota. O ritmo e a sustentação são medidos no seu tom, então o mesmo erro não é cobrado três vezes. No **Normal**, cantando bem:

- meio tom acima ou abaixo: a nota fica perto de 50;
- um tom inteiro: a afinação zera, e a nota fica perto de 0.

No **Fácil** a tolerância é maior; no **Difícil**, menor (veja a tabela em [Afinação e os "cents"](07-pontuacao.md#afinação-e-os-cents)). Isso vale para um desvio igual na música inteira: errar notas soltas continua tirando ritmo e sustentação delas. Para achar o tom, ouça a introdução com atenção ou ensaie com a [voz guia](18-voz-guia.md) (com ela ligada, a apresentação vale como treino).

### Cantar mais alto dá mais pontos?

Não. O volume não entra na conta.

### Saí do player no meio da música. A nota foi salva?

Não. Por isso, depois da contagem, o app pergunta antes: **Sair sem salvar?** (veja [Sair no meio da música](06-cantar.md#sair-no-meio-da-música)). **Continuar cantando** volta para a música; **Sair sem salvar** descarta a apresentação. Numa partida, a rodada continua pendente. Na tela da TV, para guardar a nota antes do fim, use **Terminar e ver a nota** na [barra de controle](19-tela-da-tv.md#controlar-pelo-notebook).

## Referência melódica

| Mensagem | O que significa |
|---|---|
| *o arquivo MIDI tem várias trilhas com notas; escolha a trilha vocal* | Escolha a trilha da voz na janela **Qual trilha é a voz?**. |
| *formato não suportado: MIDI com timecode SMPTE* / *MIDI tipo 2* | Esse tipo de MIDI não é aceito. Tente exportar o MIDI de novo como "tipo 1" num editor de MIDI. |
| *formato não reconhecido (esperado "mon-melody")* | O JSON não está no formato do Master Of Notes. |
| *a referência não tem notas* | O arquivo (ou a trilha escolhida) está vazio. |
| *nota nº N: altura MIDI … fora da faixa 24–108* | Uma nota está grave ou aguda demais para ser cantada; confira o arquivo. |
| *arquivo UltraStar inválido: falta o #BPM* | O arquivo não tem a linha `#BPM:` (o andamento), sem a qual não dá para saber o tempo das notas. Talvez não seja um arquivo UltraStar. |
| *arquivo UltraStar, linha N: …* | Há um problema na linha **N** do `.txt` (contando do início do arquivo, com o cabeçalho). Abra o arquivo num editor de texto (o Bloco de Notas serve) e confira essa linha. Veja os motivos abaixo. |

Os motivos mais comuns de *"arquivo UltraStar, linha N: …"*:

| Motivo | O que significa |
|---|---|
| *o #BPM não é um número positivo* / *o #GAP não é um número* | O andamento ou o atraso inicial do cabeçalho está escrito errado. |
| *nota antes do #BPM* | As notas começam antes da linha `#BPM:`. Ela precisa vir no cabeçalho, antes das notas. |
| *início:*, *duração:* ou *altura: não é um número inteiro*; *a nota não tem início* (ou *duração*, ou *altura*) | A linha da nota está incompleta ou tem um valor que não é um número inteiro. |
| *início:*, *duração:* ou *altura: é um número fora do limite permitido* | Um número da nota é grande demais (provavelmente um erro de digitação ou um arquivo corrompido). |
| *duração … (deve ser maior que zero)* | Uma nota tem duração zero ou negativa. |
| *altura … (MIDI …) fora da faixa 24–108* | Uma nota está grave ou aguda demais para ser cantada. |
| *a nota cai fora da música (antes de 0 ms)* | O `#GAP` negativo empurrou uma nota para antes do começo da música. |
| *cantor desconhecido (use P1, P2 ou P3)* | Num dueto, só existem os cantores P1, P2 e P3. |
| *quebra de linha sem a batida (modo RELATIVE)*; *a batida não é um número inteiro* | Em arquivos no modo `#RELATIVE`, cada quebra de linha (`-`) precisa trazer o número da batida. |
| *linha não reconhecida* | A linha não segue o formato UltraStar. Abra o arquivo num editor de texto e confira a linha indicada. |

Todas as mensagens aparecem depois de *"Referência inválida:"*. Exemplo: *"Referência inválida: arquivo UltraStar, linha 12: altura: não é um número inteiro."*

Linhas de trecho livre (freestyle) ou falado (rap), o que vem depois do fim (`E`) e linhas de cabeçalho que o app não usa (como `#MP3` e `#VIDEO`) **não são erro**: o app simplesmente as ignora. Se o arquivo só tiver trechos livres ou falados, aparece *a referência não tem notas*.

## YouTube, fila e celular

### A busca ou o download do YouTube parou de funcionar

O YouTube muda com frequência, e versões antigas do yt-dlp deixam de funcionar. A mensagem diz *"O YouTube mudou e o yt-dlp precisa ser atualizado. Use "Atualizar yt-dlp" em Ajustes → YouTube e tente de novo."* Abra **Ajustes → YouTube**, clique em **Atualizar yt-dlp** e depois em **Tentar de novo** na música que falhou. Se a mensagem for *"Sem conexão com o YouTube. Verifique a internet e tente de novo."* ou *"A conexão com o YouTube caiu ou ficou lenta demais durante o download. Verifique a internet e tente de novo."*, o problema é a internet, não o yt-dlp: com a conexão de volta, clique em **Tentar de novo**.

### "Não foi possível atualizar o yt-dlp"

Confira a internet. Se ela está funcionando, o GitHub (de onde vem a atualização do yt-dlp) pode estar limitando pedidos naquele momento: espere alguns minutos e clique em **Atualizar yt-dlp** de novo. Veja [Quando parar de funcionar](15-musicas-do-youtube.md#quando-parar-de-funcionar-atualizar-yt-dlp).

### A instalação das ferramentas do YouTube foi recusada

O app confere cada ferramenta baixada pela "impressão digital" (SHA-256). Se o arquivo não for exatamente o esperado, aparece *"O download veio com defeito e foi descartado. Nada foi instalado. Tente de novo."* Sem internet, a mensagem é *"Não foi possível concluir o download. Verifique a conexão com a internet e tente de novo."* Clique em **Instalar** de novo. Se continuar, a rede pode estar alterando o download (antivírus, proxy ou internet instável).

### Não encontro "Adicionar do YouTube", ou ele não deixa buscar

O botão **Adicionar do YouTube** fica na Biblioteca. Sem a [pasta da biblioteca](03-biblioteca.md#escolher-a-pasta) escolhida, a janela diz *"O vídeo do YouTube é salvo na pasta da biblioteca. Escolha a pasta primeiro."*: clique em **Escolher pasta**. Se a janela abre com *"Para buscar e baixar do YouTube, instale primeiro as ferramentas em Ajustes → YouTube."*, falta [instalar as ferramentas](15-musicas-do-youtube.md#instalar-as-ferramentas): clique em **Abrir Ajustes → YouTube**.

### "Vídeo longo demais" ou "Transmissões ao vivo e estreias não são aceitas"

O app não baixa vídeos com mais de 20 minutos (*"Vídeo longo demais (máximo de 20 minutos)."*) nem transmissões ao vivo ou estreias (*"Transmissões ao vivo e estreias não são aceitas."*). Procure outro vídeo da mesma música, de estúdio ou um clipe.

### "Esta música já está pronta; o clipe não pode ser trocado."

O clipe oficial só pode ser escolhido enquanto a música espera, precisa do clipe ou ficou sem referência. Uma música pronta já tem a referência (que você pode até ter validado), e o app não a troca. Se a música **Falhou**, use **Tentar de novo** antes de escolher outro clipe.

### "Este vídeo não está disponível"

O vídeo é privado, foi removido ou tem restrição de idade ou de região. O app não entra na sua conta do YouTube, então não consegue baixar esses vídeos. Escolha outro vídeo da mesma música.

### A música do YouTube ficou "Sem referência"

A mensagem do pedido diz o motivo:

- *"Instale o modelo de separação em Ajustes → Referência automática para preparar a referência."*: o app precisa do [modelo de separação](05-referencia-melodica.md#instalar-o-modelo-de-separação) para tirar a voz do vídeo. Instale e use **Tentar de novo**.
- *"O karaokê parece estar em outro tom ou andamento que o clipe. Escolha outro clipe ou use Gravar cantando."*: veja a pergunta abaixo.
- Não havia voz clara, ou quase nenhuma nota foi encontrada: o mesmo caso de [Gerar automaticamente](#não-encontramos-uma-voz-clara-neste-vídeo).

A música toca mesmo assim, como treino, sem nota. Você também pode [importar um MIDI ou UltraStar](05-referencia-melodica.md#importar) ou [gravar cantando](05-referencia-melodica.md#gravar-cantando).

### Baixei um karaokê do YouTube e ele está "Precisa do clipe oficial"

Um karaokê não tem a voz do cantor, e é da voz que o app tira as notas. Clique em **Escolher clipe oficial** (na Fila, na seção **Do YouTube** da Biblioteca ou no celular) e escolha o videoclipe da mesma música, com a voz. O app baixa só o áudio do clipe, cria a referência e apaga esse áudio. Enquanto isso, o karaokê já toca, como treino. Veja [Vídeo de karaokê](15-musicas-do-youtube.md#vídeo-de-karaokê-sem-a-voz).

### O karaokê está em outro tom (ou mais rápido) que o clipe oficial

Muitos karaokês são gravados num tom diferente do original para facilitar para quem canta, ou num andamento um pouco diferente. Aí as notas do clipe não encaixam no karaokê, e o app prefere não salvar uma referência errada. Escolha **outro clipe** (outra versão, ao vivo ou de estúdio, que tenha o mesmo tom do karaokê), procure **outro vídeo de karaokê** no tom original ou crie a referência com [Gravar cantando](05-referencia-melodica.md#gravar-cantando).

### O preparo de uma música do YouTube falhou

| Mensagem | O que fazer |
|---|---|
| *"Não foi possível processar o áudio deste vídeo."* | Use **Tentar de novo** no pedido. Se continuar, escolha outro vídeo da mesma música. |
| *"A música passa de 20 minutos; o preparo automático aceita até 20."* | O app só prepara músicas de até 20 minutos. Escolha um vídeo mais curto. |
| *"Não foi possível usar as ferramentas do YouTube. Remova e instale de novo em Ajustes → YouTube."* | Em **Ajustes → YouTube**, clique em **Remover** e instale as ferramentas de novo (veja [Instalar as ferramentas](15-musicas-do-youtube.md#instalar-as-ferramentas)). |
| *"Escolha a pasta da biblioteca antes de adicionar músicas do YouTube."* | Escolha a [pasta da biblioteca](03-biblioteca.md#escolher-a-pasta): é lá que o vídeo fica. |
| *"Link do YouTube inválido. Use um link de vídeo, como https://www.youtube.com/watch?v=..."* | Cole o link de um vídeo, não de um canal ou de uma playlist. |
| *"O clipe oficial deve ser um vídeo diferente do karaokê."* | Escolha o clipe com a voz do cantor, não o próprio vídeo de karaokê. |
| *"O disco está cheio. Libere espaço e tente de novo."* | Veja [O disco está cheio](#o-disco-está-cheio-libere-espaço-e-tente-de-novo). |

As mensagens sobre separar a voz estão em [Gerar automaticamente parou com um erro](#gerar-automaticamente-parou-com-um-erro).

### Minha nota apareceu no placar da noite, mas não no ranking

O [placar da noite](16-fila-e-celular.md#placar-da-noite-e-ranking-oficial) conta toda apresentação com nota, inclusive as de treino. O ranking oficial da música só conta as que valem ranking: com a [referência validada](05-referencia-melodica.md#validar) e o [teste de vazamento](04-microfone.md#teste-de-vazamento) aprovado. As músicas recém-baixadas do YouTube têm referência **a conferir** até alguém revisar e validar.

### O celular não abre a página da fila

Confira, nesta ordem:

1. **O celular está no mesmo Wi-Fi do computador?** Dados móveis (4G/5G) não funcionam. Uma **rede de convidados** do roteador costuma isolar os aparelhos: use a rede principal.
2. **O acesso pelo celular está ligado** no computador? Ele desliga quando o app fecha.
3. **O Firewall do Windows liberou o app em redes privadas?** A liberação pede aprovação de administrador; se você cancelou a janela ou não é administrador, o celular não conecta. Veja [o aviso do Firewall](16-fila-e-celular.md#a-primeira-vez-o-aviso-do-firewall-do-windows).
4. **O Windows considera o seu Wi-Fi uma rede privada?** Em **Configurações → Rede e Internet → Wi-Fi → (a sua rede)**, o **Tipo de perfil de rede** precisa ser **Rede privada**.
5. **O código é o atual?** Se alguém clicou em **Gerar novo código**, leia o QR de novo.
6. Uma **VPN** ligada no computador ou no celular pode impedir a conexão: desligue-a durante a festa.

### O Windows pediu senha de administrador ao ligar o acesso pelo celular

É a janela do Firewall do Windows, na primeira vez que o acesso pelo celular é ligado: liberar um programa no firewall exige aprovação de administrador. Se você é administrador, aprove e deixe marcadas só as redes privadas. Se não é, peça a quem administra o computador para aprovar ou para liberar o Master Of Notes no firewall só em redes privadas. Sem essa liberação, o celular não conecta; a fila no computador continua funcionando.

### Liberei o Firewall em rede pública por engano

Abra a **Segurança do Windows**, entre em **Firewall e proteção de rede** e escolha a opção de **permitir um aplicativo pelo firewall**. Libere a edição das configurações, encontre o Master Of Notes na lista e deixe marcada só a coluna de redes **privadas**, desmarcando a de redes **públicas**. Os nomes exatos variam um pouco conforme a versão do Windows.

### O celular mostra "Escaneie o QR code na tela Fila do computador ou na TV, entre as músicas."

A mensagem termina com *"Se você fechou esta página, é só escanear de novo."* A página foi aberta sem o código de acesso: ela foi fechada e aberta de novo, ou o endereço foi digitado sem o final, ou veio de um favorito antigo. Leia o QR code do cartão **Celular** da Fila (ou o da tela da TV, entre as músicas), ou digite o endereço completo que aparece embaixo dele.

### "Nenhuma rede local encontrada. Conecte o computador ao mesmo Wi-Fi dos celulares."

O computador não está ligado a nenhuma rede (ou só a um cabo sem rede local). Conecte-o ao Wi-Fi que os celulares vão usar e ligue o acesso pelo celular de novo.

### "As portas 41420 a 41429 estão ocupadas. Feche o programa que as usa e tente de novo."

O acesso pelo celular usa uma dessas portas, e outros programas estão usando todas. Isso costuma acontecer com outra cópia do Master Of Notes aberta: feche-a. Se não for o caso, reinicie o computador e ligue o acesso de novo.

### O celular mostra "Este código não vale mais"

A mensagem completa é *"Este código não vale mais. Escaneie o QR code na tela Fila do computador ou na TV, entre as músicas. Se você fechou esta página, é só escanear de novo."* Alguém clicou em **Gerar novo código**, ou o acesso foi desligado e ligado de novo (o código muda a cada vez). Escaneie o QR code que está na tela agora.

### O celular mostra "Não foi possível falar com o computador."

A mensagem completa é *"Não foi possível falar com o computador. Confira se o celular está no mesmo Wi-Fi e se o app está aberto."* O celular não teve resposta: saiu do Wi-Fi, o computador dormiu, o app fechou ou alguém clicou em **Desligar**. A página avisa de quando é a fila na tela e desativa o formulário até voltar. Se o acesso foi desligado ou o app fechou, ligue de novo e escaneie o QR code novo. Se o acesso está ligado, o celular pode ter saído do Wi-Fi da casa (veja [O celular não abre a página da fila](#o-celular-não-abre-a-página-da-fila)).

### O celular diz que passei do limite

A mensagem é *"Muitos pedidos em pouco tempo. Espere um minuto e tente de novo."* Cada celular pode fazer até 20 pedidos e 10 buscas no YouTube por minuto. Escolher o clipe oficial conta como pedido, e as sugestões de clipe contam como busca.

## Pontuação pela letra

### Por que a letra não contou na minha nota?

Ligar o modo em Ajustes não basta: a apresentação só é pontuada pela letra com tudo pronto. Quando falta algo, a nota é só de afinação, e o player e o Resultado mostram o motivo:

- *"Faça o teste de vazamento na tela Microfone para pontuar pela letra."* Faça o [teste de vazamento](04-microfone.md#teste-de-vazamento). Sem ele, o app poderia "ouvir" a voz do cantor original vazando pelas caixas.
- *"Esta música não tem letra ativa: a nota desta apresentação é só de afinação."* Dê uma letra à música, na seção **Letra** da tela dela (veja [A letra da música](17-pontuacao-pela-letra.md#a-letra-da-música)).
- *"O modelo de reconhecimento de fala não está instalado: a nota desta apresentação é só de afinação."* Instale o modelo em **Ajustes → Pontuação pela letra** (veja [Instalar o modelo de fala](17-pontuacao-pela-letra.md#instalar-o-modelo-de-fala)).
- *"A análise da letra falhou: a apresentação foi gravada só com a nota de afinação."* Cante de novo. Se repetir, remova e instale o modelo de fala outra vez.
- *"A análise da letra foi cancelada: a apresentação foi gravada só com a nota de afinação."* Alguém clicou em **Pular análise da letra** (veja [Cantando no modo letra](17-pontuacao-pela-letra.md#cantando-no-modo-letra)).

A música também precisa de referência melódica, como em qualquer pontuação.

### A nota com letra não entrou no ranking

Com a letra ainda **experimental**, a apresentação vira treino: *"A letra desta música ainda não foi validada: a apresentação é só treino."* Confira o texto e o tempo e clique em **Validar letra** (veja [Validar](17-pontuacao-pela-letra.md#validar)). Lembre também que cada modo tem o seu ranking: no seletor **Pontuação** da tela Ranking, escolha **Afinação com letra** ou **Combinada**.

### O app reconheceu errado o que eu cantei

Abra o Resultado em **Ver linha por linha**: *Ouvido* mostra o que o app entendeu.

- **Quase todas as linhas erradas, ou "Você não estava cantando nesta linha." onde você cantou**: o tempo da letra deve estar errado. Ajuste com **Adiantar a letra** / **Atrasar a letra** e valide de novo (veja [Confira o tempo da letra](17-pontuacao-pela-letra.md#confira-o-tempo-da-letra)).
- **A letra esperada está errada** (outra versão, palavra trocada): corrija com **Editar** (veja abaixo).
- **Algumas palavras soltas**: o reconhecedor erra às vezes, principalmente com voz rouca ou gritada, sotaque forte ou trechos muito rápidos. Cante perto do microfone e articule bem. Pequenas diferenças ("pra" no lugar de "para") já passam.

O app só reconhece **português e inglês**.

### Como edito a letra?

Na tela da música, seção **Letra**, clique em **Editar**. Corrija o texto, mantendo **uma linha de texto para cada linha cantada**, e clique em **Salvar**. O app aproveita o tempo da letra que já existia. A letra editada por você já fica validada. Veja [Colar ou editar](17-pontuacao-pela-letra.md#colar-ou-editar).

### "Buscar letra" não acha a música, ou acha a música errada

- **"Nenhuma letra encontrada. Confira o título e o artista."**: corrija o título e o artista (sem "karaokê", "ao vivo" etc.) e busque de novo. O app só aceita uma letra cuja duração bate com a da música, por isso uma versão ao vivo ou remix pode não ter letra no LRCLIB.
- **A letra é de outra música**: clique em **Música errada?**, corrija o título e o artista e busque de novo.
- **"Esta música não tem letra."**: o LRCLIB marca a música como instrumental.
- **"O LRCLIB não tem a letra desta música."**: o LRCLIB tem a música, mas sem letra. Use as outras opções abaixo.
- **"O LRCLIB só tem a letra sem tempo…"** (termina com *"Prepare a referência e busque de novo."*): prepare a [referência melódica](05-referencia-melodica.md) e busque de novo.
- **"Sem letra com tempo nem referência melódica para distribuir o texto. Busque a letra ou prepare a referência antes."**: aparece quando o app precisa distribuir uma letra sem tempo e a música ainda não tem referência melódica. Prepare a [referência melódica](05-referencia-melodica.md) primeiro, ou busque a letra no LRCLIB.
- Sem resultado no LRCLIB, use **Legendas do YouTube** (músicas do YouTube), **Gerar da voz** (músicas da biblioteca) ou **Colar letra**.

### O LRCLIB está fora do ar

O LRCLIB é um serviço comunitário e gratuito, sem garantia de funcionamento. As mensagens possíveis são:

- *"Não foi possível falar com o LRCLIB. Verifique a internet e tente de novo."*;
- *"O LRCLIB pediu para esperar um pouco. Tente de novo em instantes."*;
- *"O LRCLIB não respondeu como esperado. Tente de novo mais tarde."*

Enquanto ele não volta, as letras já guardadas continuam valendo, e você pode usar **Colar letra**, **Legendas do YouTube** (músicas do YouTube) ou **Gerar da voz** (músicas da biblioteca). A fila nunca falha por causa da letra: com o modelo de fala instalado (e ninguém cantando no modo letra), ela reconhece a letra na voz da música; senão, a música fica pronta sem letra.

### "Este vídeo não tem legendas em português ou inglês."

O app só usa a legenda no **idioma original** do vídeo, e só em português ou inglês. Nunca usa uma tradução automática, que não é o que se canta. Use outra fonte.

### "Buscar letra" diz para ligar "Buscar letras na internet"

Aparece *"Ative "Buscar letras na internet" em Ajustes para buscar a letra."* A busca no LRCLIB vem desligada. Ligue **Buscar letras na internet** em **Ajustes → Pontuação pela letra**. Só o título, o artista e a duração saem do seu computador.

### "Não foi possível reconhecer a letra na voz desta música."

O reconhecimento da letra na voz falhou (em **Gerar da voz** ou no preparo de uma música do YouTube). Tente de novo. Se continuar, use **Buscar letra** ou **Colar letra** (veja [A letra da música](17-pontuacao-pela-letra.md#a-letra-da-música)).

### "Instale o modelo de reconhecimento de fala em Ajustes → Pontuação pela letra."

Na seção Letra, o aviso é *"Instale o modelo de reconhecimento de fala para gerar a letra da voz."*, e o app abre Ajustes. **Gerar da voz** precisa do modelo de fala. Instale-o em [Ajustes → Pontuação pela letra](17-pontuacao-pela-letra.md#instalar-o-modelo-de-fala) e tente de novo.

### "Instale um modelo de separação de voz para gerar a letra da voz."

**Gerar da voz** também separa a voz da música antes de reconhecer as palavras. O app abre **Ajustes → Referência automática**: instale o [modelo de separação](05-referencia-melodica.md#instalar-o-modelo-de-separação) e tente de novo.

### "Não foi possível carregar o modelo de reconhecimento de fala."

O modelo de fala instalado não abriu. Em [Ajustes → Pontuação pela letra](10-ajustes-e-modo-tv.md#pontuação-pela-letra), clique em **Remover modelo de fala** e depois em **Instalar modelo de fala** (veja [Instalar o modelo de fala](17-pontuacao-pela-letra.md#instalar-o-modelo-de-fala)).

### A tela "Analisando a letra…" não deixa sair

É de propósito: o **Esc** não sai da tela, para a nota não se perder. A análise leva alguns segundos, e depois o Resultado aparece sozinho. Se não quiser esperar, clique em **Pular análise da letra**: a apresentação é gravada só com a nota de afinação, e o Resultado mostra o motivo.

## Voz guia

### Liguei a voz guia e a apresentação virou treino

É o esperado: ouvir o cantor original enquanto canta ajuda demais para valer ranking. A apresentação fica no histórico como treino, com o motivo *"Voz guia ligada: esta vez é treino."* Para valer ranking, cante com a voz guia em 0, que é como ela começa em cada música. Veja [Ouvir ao cantar](18-voz-guia.md#ouvir-ao-cantar).

### "Com a voz guia ligada, a letra não é analisada."

No [modo letra](17-pontuacao-pela-letra.md), o microfone ouviria a voz guia pelas caixas de som e daria pontos para ela. Por isso, com a voz guia ligada, a nota é só de afinação.

### A música não tem voz guia

Músicas que você já tinha antes desta versão, ou que ainda não passaram por uma separação de voz, não têm voz guia. Use **Preparar voz guia**. Ele precisa das [ferramentas do YouTube](15-musicas-do-youtube.md#instalar-as-ferramentas) e do [modelo de separação](05-referencia-melodica.md#instalar-o-modelo-de-separação). Num vídeo de karaokê da biblioteca, sem a voz do cantor, não há voz para guardar: aparece *"Não encontramos uma voz clara nesta música: não há voz guia para guardar."* Sem o modelo, aparece *"Instale o modelo de separação em Ajustes → Referência automática."* Veja [Preparar voz guia](18-voz-guia.md#preparar-voz-guia).

### "O vídeo de origem não está mais disponível no YouTube."

Para preparar a voz guia de uma música do YouTube, o app precisa baixar o vídeo de novo. Se o vídeo saiu do ar, não há como: essa música fica sem voz guia. O vídeo que você já baixou continua tocando normalmente.

### "A voz guia não pôde tocar neste computador."

O arquivo da voz guia não tocou, e a mensagem aparece no lugar do controle **Voz guia**. A música toca normalmente, sem a voz guia. Apague a voz guia na página da música e use **Preparar voz guia** de novo.

### "Não deu para alinhar o clipe com o vídeo de karaokê: a voz guia não foi gravada."

Numa música de karaokê preparada com o clipe oficial, a voz guia vem do clipe e precisa ser alinhada com o karaokê. Desta vez, o app não achou o ponto certo com segurança e preferiu não gravar uma voz guia fora do tempo. A música continua igual; ela só fica sem voz guia.

### "Não foi possível ler o áudio desta música. Tente de novo."

Ao **Preparar voz guia** numa música da biblioteca, o app não conseguiu ler o áudio do vídeo. Tente de novo. Se continuar, converta o vídeo para MP4 com vídeo H.264 e áudio AAC (veja [Formatos de vídeo](03-biblioteca.md#formatos-de-vídeo)).

### "Não foi possível gravar a voz guia desta música."

A voz foi separada, mas o arquivo da voz guia não pôde ser gravado. Tente de novo em **Preparar voz guia**. Se continuar, confira o espaço livre no disco e, em [Ajustes → YouTube](15-musicas-do-youtube.md), remova e instale de novo as ferramentas do YouTube: é o ffmpeg delas que grava o arquivo.

### Preparar voz guia pede para instalar as ferramentas do YouTube

Aparece *"Instale as ferramentas do YouTube em Ajustes → YouTube."*, até nas músicas da biblioteca: é o ffmpeg, das ferramentas do YouTube, que grava a voz guia num arquivo pequeno. O botão **Instalar as ferramentas** leva até **[Ajustes → YouTube](15-musicas-do-youtube.md#instalar-as-ferramentas)**.

### Quanto espaço a voz guia ocupa?

Cerca de 3 MB por música. O cartão **Voz guia** de **Ajustes** mostra o total e tem o botão **Apagar todas**. Para apagar só a de uma música, use **Apagar voz guia** na página dela.

## Tela da TV

### "Conecte a TV como tela estendida (Windows + P → Estender)."

O Windows está mostrando uma tela só, ou a mesma imagem nas duas. Aperte **Windows + P** e escolha **Estender**. Veja [Ligar a TV como tela estendida](19-tela-da-tv.md#ligar-a-tv-como-tela-estendida).

### "Não foi possível abrir a tela da TV. Tente de novo."

Clique em **Abrir na TV** de novo. Se continuar, feche e abra o app.

### "A outra tela está usando o microfone."

O microfone já está ocupado pela outra janela (a TV ou o notebook), por exemplo numa música que ainda não terminou. Espere a música acabar ou encerre pela [barra de controle](19-tela-da-tv.md#controlar-pelo-notebook) e tente de novo.

### A tela da TV abriu no notebook

O app abre o jogo na tela que **não** é a principal. Em *Configurações do Windows → Sistema → Tela*, deixe o notebook como tela principal.

### A nota parece atrasada desde que o som passou a sair pela TV

As TVs costumam atrasar o som mais que as caixas do notebook. Refaça a [medição da latência](04-microfone.md#medir-automaticamente-recomendado) com o som saindo pela TV, e também o teste de vazamento. Veja [O som na TV](19-tela-da-tv.md#o-som-na-tv-refaça-a-medição-da-latência).

### O teste de vazamento (ou outro botão) está desativado

Enquanto a TV toca uma música, o app desativa o que disputaria o microfone ou o processador: os testes de vazamento e de latência, a gravação cantada da referência, o **Cantar** da Fila e Preparar voz guia. O motivo aparece embaixo do botão: *"A TV está cantando agora: espere a música acabar ou encerre pela barra da TV."* Espere a música acabar, ou use **Encerrar** ou **Sair** na barra de controle.

### "A TV está cantando agora: espere a música acabar ou encerre pela barra da TV."

Você clicou em **Cantar** enquanto a TV toca outra música. A TV canta uma música por vez. Espere acabar ou use **Terminar e ver a nota** ou **Sair (sem nota)** na [barra de controle](19-tela-da-tv.md#controlar-pelo-notebook) e clique em **Cantar** de novo.

### A TV mostra "Aguardando o notebook para começar."

A primeira música da noite começa pelo notebook. Na **Fila**, clique em **Cantar** na música da vez. Depois dela, as próximas começam sozinhas, depois de uma contagem de 10 segundos.

### "A TV começou a cantar, então o preparo foi cancelado para a música não travar. Tente de novo entre as músicas."

Uma geração ou preparo pesado (gerar a referência, a letra da voz ou a voz guia) estava rodando no notebook quando a TV começou uma música. O app cancela para não atrapalhar quem canta. Nada se perde: repita quando a TV estiver entre músicas.

### "A tela da TV foi fechada; a música foi interrompida."

A tela da TV fechou no meio da música (o cabo soltou, ou alguém fechou a janela). A música foi interrompida e nada foi salvo. Abra a tela da TV de novo com **Abrir na TV** (em **Ajustes → Tela da TV** ou na Fila) e cante de novo.

### Onde ficou o "Modo TV"?

Ele agora se chama **Texto grande**, em **Ajustes → Tela e acessibilidade**, e faz o mesmo: aumenta textos e botões. A **Tela da TV** é outra coisa: usa a TV como uma segunda tela.

## Geral

### "Não foi possível verificar ou baixar a atualização"

Sem internet, essa mensagem é normal, e o app continua funcionando normalmente. Na versão 0.1.1, ela também aparecia com internet, porque ainda não havia versão normal publicada. A partir da 0.1.2 a verificação funciona, e quem está na 0.1.1 recebe a 0.1.2 pela atualização automática. Veja [Atualizações](11-atualizacoes.md#se-der-erro).

### "Nenhuma versão nova pelo canal de atualizações automáticas"

Não há versão normal mais nova que a sua. Versões de testes, quando houver, ficam na página de versões: clique em **Abrir página de versões**. Veja [Atualizações](11-atualizacoes.md#nenhuma-versão-nova-pelo-canal-automático).

### Funciona sem internet?

Sim: tudo que está no computador funciona sem internet, inclusive as músicas que você já baixou do YouTube. A internet só é usada quando você pede ou liga a opção: para procurar atualizações (se você permitir), para instalar ou atualizar as ferramentas do YouTube, para buscar e baixar músicas de lá, para buscar letras no LRCLIB (se você permitir; com a opção ligada, a fila também busca sozinha) e para baixar o modelo de fala. A pontuação pela letra roda no computador, sem internet. O acesso pelo celular usa só o Wi-Fi da casa, sem internet. Veja [Privacidade](12-privacidade.md#internet).

### Funciona no Mac ou no Linux?

Por enquanto, só no Windows.

### Como faço backup dos meus dados?

Feche o app e copie a pasta `%APPDATA%\com.masterofnotes.karaoke\`. Para restaurar, feche o app e coloque a pasta de volta. Seus vídeos ficam onde você os guardou; faça backup deles à parte.

### "O disco está cheio. Libere espaço e tente de novo."

O app não conseguiu gravar porque o disco encheu. **Nada fica gravado pela metade**: o que estava sendo salvo é desfeito, e o que já existia continua igual. Libere espaço e repita o que estava fazendo.

Os vídeos do YouTube ficam na pasta da biblioteca, na subpasta `YouTube`, em até 1080p, e cada um ocupa dezenas de MB. Apague os vídeos que você não usa mais (o histórico deles continua guardado) e use **Tentar de novo** no pedido que falhou. Se faltar espaço no meio do download, nada fica pela metade. Veja [Espaço em disco](15-musicas-do-youtube.md#espaço-em-disco).

### "O arquivo de dados do app está danificado: …. Nada foi apagado."

O arquivo `masterofnotes.db`, onde ficam músicas, rankings, cantores e ajustes, foi danificado (por exemplo, o computador desligou no meio de uma gravação). O app não abre os dados, mas **não apaga nada**.

Se a mensagem continua com *"Para recuperar, feche o app, mova o arquivo danificado para outra pasta (mova junto os arquivos -wal e -shm, se houver) e renomeie a cópia … para masterofnotes.db"*, há uma cópia de segurança feita antes da última atualização do app:

1. Feche o app.
2. Abra a pasta de dados: aperte **Windows + R**, cole `%APPDATA%\com.masterofnotes.karaoke` e aperte **Enter**.
3. Mova `masterofnotes.db` para outra pasta (Documentos, por exemplo). Se houver também `masterofnotes.db-wal` e `masterofnotes.db-shm`, mova os dois junto, como a mensagem pede: eles pertencem ao arquivo danificado.
4. Renomeie a cópia que a mensagem indica (`masterofnotes.db.bak-v` seguido de um número) para `masterofnotes.db`. Se o Windows esconder as extensões, ligue **Exibir → Mostrar → Extensões de nomes de arquivos** no Explorador de Arquivos.
5. Abra o app.

A cópia tem os dados de **antes da última atualização do app**: o que foi cantado e ajustado depois disso fica só no arquivo danificado.

Sem cópia, ou para **começar do zero**: feche o app e mova `masterofnotes.db` (e os arquivos `-wal` e `-shm`, se houver) para outra pasta. O app abre com os dados vazios; seus vídeos continuam onde estão, e é só escolher a pasta da biblioteca de novo. Guarde o arquivo danificado: ele pode ajudar se você [relatar o problema](#onde-peço-ajuda-ou-relato-um-problema).

### "A atualização dos dados do app (versão N) falhou e foi desfeita."

Uma versão nova do app precisava mudar o formato dos dados e não conseguiu. A mudança foi desfeita: **os seus dados continuam como estavam**, no formato da versão anterior. Quando há uma cópia de segurança de antes da atualização, a mensagem diz onde ela está.

Instale de novo a versão que você usava antes, pela [página de versões do projeto](https://github.com/Chamfrado/MasterOfNotes/releases), e [relate o problema](#onde-peço-ajuda-ou-relato-um-problema) com o registro técnico.

### "… Feche e abra o app de novo. Se continuar, veja Solução de problemas no guia."

Aparece em *"Erro ao acessar o banco de dados local."* e em *"Falha interna ao processar a biblioteca."*: um erro que não dá para resolver pela tela.

1. Feche e abra o app.
2. Se continuar, confira se há espaço livre no disco e reinicie o computador.
3. Se ainda continuar, [relate o problema](#onde-peço-ajuda-ou-relato-um-problema) com o registro técnico.

### Mensagens sobre arquivos

| Mensagem | O que fazer |
|---|---|
| *"O Windows não deixou o app usar um arquivo. Feche outros programas que possam estar com ele aberto e tente de novo."* | Feche programas que possam estar usando o vídeo ou a pasta (um editor de vídeo, um reprodutor) e tente de novo. |
| *"Um arquivo do app sumiu. Tente de novo."* | Tente de novo. Se continuar, feche e abra o app. |
| *"Não foi possível ler ou gravar um arquivo. Tente de novo."* | Tente de novo. Se continuar, confira o espaço livre no disco e se o disco externo (se houver) está conectado. |
| *"Não foi possível usar a pasta de dados do app. Confira se há espaço no disco e tente de novo."* | Libere espaço no disco e abra o app de novo. |

### "Algo deu errado. Tente de novo; se continuar, feche e abra o app."

Um erro sem explicação própria. Repita o que estava fazendo. Se continuar, feche e abra o app e, se ainda assim não resolver, [relate o problema](#onde-peço-ajuda-ou-relato-um-problema) com o registro técnico.

### "Não foi possível abrir a janela de escolha de arquivo." / "Não foi possível abrir o navegador."

O Windows não abriu a janela de escolher arquivo ou pasta, ou o navegador padrão (nos botões que abrem páginas, como **Abrir página do projeto**). Tente de novo. Para o navegador, confira se há um navegador padrão em **Configurações → Aplicativos → Aplicativos padrão**.

### "Não foi possível abrir o banco de dados em …. Nenhum dado foi apagado."

O app não conseguiu abrir o arquivo de dados. Se a mensagem disser *"…foi criado por uma versão mais nova do Master Of Notes. Atualize o aplicativo."* (em versões antigas, com o nome escrito junto: "MasterOfNotes"), você está abrindo uma versão mais antiga do app depois de usar uma mais nova: instale a versão mais recente (veja [Atualizações](11-atualizacoes.md#versões-que-atualizam-os-seus-dados)). Nos outros casos, feche e abra o app de novo. Se continuar, confira se há espaço livre no disco e se a pasta indicada na mensagem existe. Seus dados não foram apagados.

### Abri o app de novo e nada aconteceu

O app abre uma cópia só. Se ele já está aberto, abrir de novo só traz a janela que já existe para a frente (e a tira da barra de tarefas, se estava minimizada). Não abre uma segunda janela nem recomeça os preparos em andamento. Se nenhuma janela aparecer, o app pode estar travado: abra o Gerenciador de Tarefas (Ctrl+Shift+Esc), escolha **Master Of Notes**, clique em **Finalizar tarefa** e abra o app de novo.

### O app não abre ou mostra uma tela em branco

Reinstale o app (seus dados são mantidos). Se não resolver, pode faltar o componente **Microsoft Edge WebView2**; instale-o pelo site da Microsoft.

### Onde peço ajuda ou relato um problema?

Na página do projeto: <https://github.com/Chamfrado/MasterOfNotes/issues>. Se possível, anexe o registro técnico de `%LOCALAPPDATA%\com.masterofnotes.karaoke\logs\`.

---

[← Privacidade](12-privacidade.md) · [Índice](README.md) · [Próximo: Glossário →](14-glossario.md)
