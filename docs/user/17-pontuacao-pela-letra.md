# 17. Pontuação pela letra

[← Fila e celular](16-fila-e-celular.md) · [Índice](README.md) · [Próximo: Voz guia →](18-voz-guia.md)

Normalmente, a nota só olha a **afinação**: quem canta "lalalá" na nota certa ganha os pontos. A **pontuação pela letra** é opcional. Com ela, o app também confere se você cantou **as palavras certas**.

É assim:

1. Você liga um dos dois modos em **Ajustes**.
2. A música precisa ter uma **letra**, na tela dela.
3. Enquanto você canta, o app ouve a sua voz.
4. No fim da música, ele reconhece as palavras que você cantou, compara com a letra e combina isso com a nota da afinação.

O reconhecimento roda **no seu computador**, sem internet, e a sua voz não é gravada (veja [Privacidade](#privacidade)).

## Os dois modos

Em **Ajustes → Pontuação pela letra**, no grupo **Modo**:

| Modo | Como a nota é feita |
|---|---|
| **Desligado** (padrão) | *A nota olha só a afinação, como sempre.* |
| **Afinação só vale com a letra certa** | *Cada nota vale os pontos da afinação vezes o quanto da letra daquela linha você cantou. Cantar "lalalá" na nota certa não pontua.* As notas de trechos sem letra (um "uô-uô" entre as linhas, por exemplo) contam normalmente. |
| **Nota combinada** | *70% afinação + 30% letra.* Uma pessoa afinada que erra a letra ainda pontua bem, e quem acerta a letra ganha um bônus. |

Exemplo da nota combinada: afinação 80 e 90% das palavras certas dão 0,7 × 80 + 0,3 × 90 = **83**.

O modo vale para todas as músicas e para todos os modos de jogo (Solo, Festa, Duelo, Desafio e a [fila](16-fila-e-celular.md)).

## O que é preciso

Para uma apresentação ser pontuada pela letra, são necessárias quatro coisas:

1. **Referência melódica**, como em qualquer pontuação (veja [Referência melódica](05-referencia-melodica.md)).
2. **Uma letra ativa** na tela da música (veja [A letra da música](#a-letra-da-música)).
3. **O modelo de reconhecimento de fala** instalado (veja [Instalar o modelo de fala](#instalar-o-modelo-de-fala)).
4. **O teste de vazamento aprovado** (veja [Teste de vazamento](04-microfone.md#teste-de-vazamento)). Se o microfone capta a voz do cantor original pelas caixas de som, o app "ouviria" a letra certa sem você cantar. Por isso o teste é obrigatório também aqui.

Se faltar a letra, o modelo ou o teste, você canta normalmente e a nota é **só de afinação**. O player mostra o motivo:

- *"Faça o teste de vazamento na tela Microfone para pontuar pela letra."*
- *"Esta música não tem letra ativa: a nota desta apresentação é só de afinação."*
- *"O modelo de reconhecimento de fala não está instalado: a nota desta apresentação é só de afinação."*

Para a nota **valer ranking** com letra, a letra também precisa estar **validada** (veja [Validar](#validar)). Com a letra ainda experimental, a apresentação vira treino: *"A letra desta música ainda não foi validada: a apresentação é só treino."*

## Instalar o modelo de fala

O reconhecimento usa o **Whisper base (multilíngue)**, um modelo de reconhecimento de fala da OpenAI com licença MIT. O app baixa o modelo para você, com o seu aceite.

![Cartão Pontuação pela letra em Ajustes: os modos Desligado, Afinação só vale com a letra certa e Nota combinada (marcado), com a linha Exige o teste de vazamento aprovado; o aviso de que sem o modelo de fala as músicas valem só pela afinação; o interruptor Buscar letras na internet ligado; o texto de privacidade; e o modelo Whisper base (multilíngue) de 222 MB, licença MIT, idiomas pt e en, a Página do projeto no Hugging Face, o texto sobre a origem do download, a caixa de aceite e o botão Instalar modelo de fala.](media/letra-ajustes.png)

1. Abra **Ajustes** e vá até **Pontuação pela letra → Modelo de reconhecimento de fala**.
2. Confira o nome, o tamanho (cerca de **222 MB**), a **Licença** e os **Idiomas**. Se quiser, abra a **Página do projeto**.
3. Marque **Aceito a licença do modelo de fala; ele é de terceiros.**
4. Clique em **Instalar modelo de fala**. A barra mostra o download, e o botão fica *"Baixando e conferindo…"*.
5. No fim aparece *"Modelo Whisper base (multilíngue) instalado."*, com a data da instalação.

O app baixa o modelo sempre do mesmo lugar, da conversão ONNX da onnx-community no Hugging Face (pesos da OpenAI, licença MIT), e confere cada arquivo (tamanho e SHA-256) antes de usar. Um arquivo diferente do esperado é recusado e nada fica instalado. Para tirar o modelo, clique em **Remover modelo de fala**. Isso só não é possível durante uma análise: espere ela terminar.

O modelo reconhece **português e inglês**.

## A letra da música

Abra a música na [Biblioteca](03-biblioteca.md#tela-da-música-detalhes): a seção **Letra** fica abaixo da referência melódica.

![Seção Letra de uma música da biblioteca: o selo Experimental, a linha Fonte LRCLIB (internet), idioma pt, versão 1 e o link Música errada?, o aviso Confira o tempo da letra, as linhas da letra com o tempo de cada uma, o botão Validar letra, o campo Ajustar tempo (ms) com Adiantar a letra e Atrasar a letra, os botões Buscar letra, Gerar da voz e Editar, e Outras versões (1) aberto, com uma versão Reconhecida da voz da música e o botão Usar esta. Letra inventada.](media/letra-musica.png)

*A letra da imagem é inventada.*

A seção mostra:

- **as linhas da letra**, cada uma com o tempo em que começa (minuto:segundo);
- **a fonte**, o idioma e a versão;
- o selo **Experimental** (ainda não conferida por você) ou **Validada**.

Se a música ainda não tem letra, aparece *"Esta música ainda não tem letra. Com uma letra, dá para pontuar também se você cantou as palavras certas."*

A letra pode vir de vários lugares:

| Fonte | De onde vem |
|---|---|
| **Colada ou editada por você** | O texto que você colou ou editou. |
| **Arquivo UltraStar** | Vem junto quando você [importa um UltraStar](05-referencia-melodica.md#arquivos-ultrastar-txt), sem nenhum passo a mais. |
| **LRCLIB (internet)** | **Buscar letra**. |
| **Legendas do YouTube** | **Legendas do YouTube**, só em músicas baixadas do YouTube. |
| **Reconhecida da voz da música** | **Gerar da voz**, nas músicas da biblioteca. Nas músicas do YouTube, a fila faz isso no preparo, quando o LRCLIB não acha. |

### Buscar letra (LRCLIB)

O [LRCLIB](https://lrclib.net) é um banco de letras **gratuito e comunitário**, com o tempo de cada linha. Como ele fica na internet, a busca exige o seu aceite: em **Ajustes → Pontuação pela letra**, ligue **Buscar letras na internet**. Na busca, **só o título, o artista e a duração da música saem do seu computador.**

1. Clique em **Buscar letra**.
2. Confira o **Título** e o **Artista** (opcional) e clique em **Buscar**.
![Janela Buscar letra com o texto "Busca no LRCLIB. Só o título, o artista e a duração saem do seu PC. Veio a música errada? Corrija o título e o artista e busque de novo.", os campos Título (Canção da Manhã) e Artista (Banda Aurora, opcional) e os botões Cancelar e Buscar.](media/letra-buscar.png)

3. Se achar, aparece *"Letra encontrada. Confira o tempo e valide."*. Se não achar, aparece *"Nenhuma letra encontrada. Confira o título e o artista."*

Sem o aceite ligado, a janela explica isso e oferece **Abrir Ajustes**.

O app só aceita uma letra cuja duração bate com a da música (diferença de até 3 segundos): outra versão da música (ao vivo, remix) é pior que nenhuma. O tempo do LRCLIB é o da gravação original. Por isso o app **acerta o tempo sozinho** comparando as linhas com as notas da referência melódica. Se a comparação não for boa, aparece o aviso [Confira o tempo da letra](#confira-o-tempo-da-letra).

No fim do preparo de cada [música do YouTube](15-musicas-do-youtube.md) que ainda não tem letra, a fila também cuida disso sozinha:

1. Com **Buscar letras na internet** ligado, busca no LRCLIB.
2. Se o LRCLIB não achar (ou se a busca estiver desligada) e o [modelo de fala](#instalar-o-modelo-de-fala) estiver instalado, reconhece a letra na voz que acabou de separar, como em [Gerar da voz](#gerar-da-voz). Essa letra entra como **Reconhecida da voz da música**, **Experimental**, com o idioma detectado: confira e valide antes de cantar valendo.

Quem canta tem prioridade sobre o reconhecedor. Se alguém estiver cantando no modo letra quando a fila chega no passo 2, ela **pula a letra pela voz** dessa música, e a música fica pronta na hora, sem letra. O mesmo vale se o reconhecimento já tiver começado e alguém terminar de cantar: a fila para. Nesses casos, dê a letra depois com **Buscar letra**, **Legendas do YouTube** ou **Colar letra** (o **Gerar da voz** não existe nas músicas do YouTube).

**Música errada?** Se a letra encontrada é de outra música, clique em **Música errada?**, ao lado da fonte. Corrija o título e o artista e busque de novo. Títulos de vídeo com "(Karaokê)", "(Clipe Oficial)" e coisas do tipo já são limpos pelo app, mas às vezes o artista vem errado.

### Legendas do YouTube

Só aparece em músicas baixadas do YouTube. O app usa o yt-dlp (as [ferramentas do YouTube](15-musicas-do-youtube.md#instalar-as-ferramentas)) para pegar a legenda do vídeo:

- só no **idioma original do vídeo**, e só se ele for **português ou inglês**;
- primeiro a legenda digitada pelo canal; se não houver, a automática do YouTube;
- **nunca uma tradução automática**: a letra traduzida não é o que se canta.

Se achar, aparece *"Legendas do YouTube carregadas como letra."*. Se não, aparece *"Este vídeo não tem legendas em português ou inglês."*. As anotações como `[Música]` e ♪ são removidas.

### Gerar da voz

O app separa a voz da música e reconhece as palavras.

O botão só aparece nas **músicas da biblioteca**. Depois do preparo, o arquivo de uma música do YouTube guarda só o instrumental, sem a voz. Nelas, a letra pela voz vem da fila, no preparo (veja [Buscar letra](#buscar-letra-lrclib)).

O botão precisa de dois modelos:

- o **modelo de fala** (veja acima);
- o **modelo de separação** (veja [Instalar o modelo de separação](05-referencia-melodica.md#instalar-o-modelo-de-separação)).

Sem um deles, o botão leva você a Ajustes.

O progresso passa por *"Lendo o áudio do vídeo…"*, *"Separando a voz…"*, *"Reconhecendo as palavras…"* e *"Salvando a letra…"*. No fim, aparece *"Letra gerada da voz da música. Confira o texto e o tempo."*, ou *"Não deu para reconhecer a letra na voz desta música."*

Reconhecer a voz de uma música é mais difícil que reconhecer uma pessoa falando: espere palavras trocadas. Use **Editar** para corrigir.

### Colar ou editar

**Colar letra** (ou **Editar**, se já existe uma letra) abre uma caixa de texto:

- escreva **uma linha de texto para cada linha cantada**;
- escolha o **Idioma** (ou **Não sei / detectar**: o app deduz pelo texto, veja [Como o app confere as palavras](#como-o-app-confere-as-palavras));
- clique em **Salvar**.

Você não precisa digitar tempos: *"O app acerta o tempo sozinho; depois confira e ajuste."*

- Se a música já tinha uma letra com tempo, o app aproveita os tempos dela, palavra por palavra. Isso serve para corrigir uma letra do LRCLIB, das legendas ou da voz sem perder o tempo.
- Se não tinha, o app espalha as linhas pelas frases da referência melódica.
- Sem letra com tempo e sem referência, o app pede para buscar a letra ou importar a referência antes.

A letra colada ou editada por você **já nasce validada**, porque foi você que escreveu. Mesmo assim, confira o tempo das linhas antes de cantar valendo.

### Confira o tempo da letra

Este aviso aparece numa letra ainda experimental quando o app **não tem certeza do tempo**:

> **Confira o tempo da letra.** Ela pode estar adiantada ou atrasada em relação ao vídeo: ajuste abaixo e valide.

Acontece quando as linhas do LRCLIB não batem bem com as notas da referência (outra introdução, outro andamento), ou quando a música ainda não tem referência para comparar.

O tempo importa: o app procura as palavras de cada linha **perto do momento da linha** (até 1 segundo antes ou depois). Uma letra 3 segundos atrasada faz você "errar" palavras que cantou certo.

Para conferir, toque a música e compare o tempo das linhas na lista com o que você ouve.

### Adiantar ou atrasar

Em **Ajustar tempo (ms)**, digite quanto mover a letra inteira, em milissegundos (de 1 a 30.000; o padrão é 250, um quarto de segundo). Depois clique em:

- **Adiantar a letra**, se as linhas aparecem **depois** do canto;
- **Atrasar a letra**, se aparecem **antes**.

Cada ajuste cria uma versão nova da letra, que volta a ser **experimental**: valide de novo depois de ajustar.

Numa letra que veio de um **arquivo UltraStar**, mudar o atraso das notas da [referência melódica](05-referencia-melodica.md#alinhar-com-o-vídeo) também move a letra, e ela volta a ser **Experimental**.

### Validar

Quando o texto e o tempo estiverem certos, clique em **Validar letra**. *No modo letra, o ranking só vale com a letra validada.*

Validar também protege a letra: uma busca automática (da fila, por exemplo) **nunca troca uma letra que você validou**. Só uma letra colada ou editada por você substitui uma validada.

### Outras versões

Cada busca, geração ou edição guarda uma versão, e só uma é a **ativa**, a que vale para pontuar. Em **Outras versões (N)**, você vê as demais (fonte, número de linhas, versão, selo) e pode clicar em **Usar esta**.

Quando chega uma letra nova, ela vira a ativa se a música ainda não tinha letra. Se a ativa ainda não foi validada, a nova também vira a ativa quando vem de uma fonte de mesma ou maior prioridade. A ordem de prioridade é:

1. colada ou editada por você;
2. UltraStar;
3. LRCLIB;
4. legendas do YouTube;
5. reconhecida da voz.

## Cantando no modo letra

Com o modo ligado e tudo pronto, o player mostra o selo **Modo letra**. Se faltar algo, o player mostra o motivo, e a nota é só de afinação.

Cante normalmente. Durante a música o app **não** reconhece nada, para não pesar no computador: ele só guarda a sua voz na memória.

![Tela Analisando a letra… sobre o player, com a barra de progresso, o texto "Conferindo as palavras que você cantou. Isso leva alguns segundos." e o botão Pular análise da letra.](media/letra-analisando.png)

No fim da música aparece **Analisando a letra…**, com uma barra de progresso. Costuma levar alguns segundos, e menos de meio minuto numa música de 4 minutos. Nesse tempo, **Esc** não sai da tela, para a nota não se perder. Na [fila](16-fila-e-celular.md), o **Voltar para a fila** só aparece depois da análise.

Para não esperar, clique em **Pular análise da letra**. A apresentação é gravada **só com a nota de afinação**, e o Resultado mostra o motivo: *"A análise da letra foi cancelada: a apresentação foi gravada só com a nota de afinação."* Ela conta como uma apresentação normal, sem modo letra: cumpridas as regras de sempre, entra no ranking **Só afinação**.

Se a análise falhar, acontece o mesmo, e o Resultado avisa: *"A análise da letra falhou: a apresentação foi gravada só com a nota de afinação."*

## O resultado

![Tela Resultado no modo Nota combinada: a nota 79,3, a frase Nota combinada: 70% de 82,4 (afinação) + 30% de 72% (letra) = 79,3, as partes da nota e o cartão Letra: 26 de 36 palavras (72%) aberto em Ver linha por linha, com cada linha, o selo de acertos (6 de 6, 4 de 5…), o que foi ouvido, as palavras que faltaram, uma linha com "Você não estava cantando nesta linha." e a linha Deixa a luz com 2 de 3 e "Palavras a mais: 3 (tiram pontos)". Letra e notas inventadas.](media/letra-resultado.png)

*Letra, nomes e notas da imagem são inventados.*

No modo letra, o Resultado mostra, além do de sempre:

- **como a nota foi feita**. No modo combinado: *"Nota combinada: 70% de 82,4 (afinação) + 30% de 72% (letra) = 79,3."* No outro: *"Afinação só vale com a letra certa: … pontos. Só pela afinação, seriam …"*;
- o cartão **Letra: X de Y palavras (Z%)**. Abra **Ver linha por linha** para ver cada linha com o número de palavras certas, o que o app ouviu (*Ouvido: "…"*) e o que faltou (*Faltou: …*). Uma linha em que você não cantou mostra *"Você não estava cantando nesta linha."* Se o app ouviu palavras demais numa linha em que você estava cantando, aparece *"Palavras a mais: N (tiram pontos)"*.

O que fica gravado é a nota, o texto reconhecido perto das linhas da letra e as palavras certas. **A sua voz não fica.**

## Ranking por modo

Cada modo tem o **seu próprio ranking**: uma nota com letra não compete com uma nota só de afinação.

![Tela Ranking com os seletores Música (Canção da Manhã), Dificuldade (Normal) e Pontuação (Combinada) e a tabela com posição, cantor, pontos e data. Nomes e notas inventados.](media/letra-ranking.png)

Na tela **Ranking**, o seletor **Pontuação** escolhe entre **Só afinação**, **Afinação com letra** e **Combinada**. Ele começa no modo que está em Ajustes. O **Ver ranking** do Resultado abre direto no modo da apresentação. O ranking **Só afinação** continua igual ao de antes.

Além das regras de sempre (referência validada, teste de vazamento, mesma dificuldade, veja [Ranking e histórico](09-ranking-e-historico.md)), o ranking com letra:

- só aceita apresentações com a **letra validada**;
- compara só notas feitas com a **mesma versão da letra**. Depois de editar ou ajustar o tempo, as notas antigas ficam como *Versão anterior*, como acontece quando a referência muda.

O [placar da noite](16-fila-e-celular.md#placar-da-noite-e-ranking-oficial) e a classificação da [Festa e do Desafio](08-modos-de-jogo.md) usam a nota final de cada apresentação, seja qual for o modo.

## Como o app confere as palavras

- **Acentos, maiúsculas e pontuação não importam**: "Coração!" e "coracao" são a mesma palavra.
- **Pequenas diferenças passam**: uma palavra conta como certa se for **parecida o bastante** com a esperada. Um "pra" no lugar de "para" ou um "cantano" no lugar de "cantando" costuma passar. Uma palavra trocada por outra, não.
- **Números por extenso valem como dígitos**: "dois" e "2" são a mesma palavra.
- **A ordem importa**: o app casa as palavras ouvidas com as da letra **de uma vez só, para a música inteira e na ordem**. Cantar a letra embaralhada não completa as linhas.
- **Cada palavra ouvida vale uma vez só**: se a letra tem "amor, amor" e você cantou "amor" uma vez, conta uma. E o app estima o momento de cada palavra ouvida: ela só vale para uma linha se esse momento cair **perto da linha** (até 1 segundo antes ou depois). Assim, ela não "paga" uma linha mais adiante.
- **Muitas palavras a mais custam**: algumas palavras a mais, como "oh" e "yeah", não custam nada; muitas tiram pontos da linha. Assim, despejar palavras soltas não completa a letra. Uma palavra **trocada** por outra conta só como palavra que faltou, e não também como palavra a mais.
- **Só conta quando você está cantando**: o app mede a sua voz no trecho das notas de cada linha. Numa linha em que o microfone quase não ouviu a sua voz, nenhuma palavra conta. Assim, um resto da voz original vazando pelas caixas não dá pontos. Uma pausa instrumental depois da linha não atrapalha.
- **O app não "sopra" a letra para o reconhecedor.** Ele reconhece o que ouviu sem saber o que deveria ouvir, e só depois compara. Se ele soubesse a letra, tenderia a "ouvir" a letra certa mesmo de quem não cantou.
- **Só o idioma vai para o reconhecedor**, para ele ouvir no idioma certo. O app deduz o idioma (português, inglês ou espanhol) pelas palavras da letra, ou pelo `#LANGUAGE` de um arquivo UltraStar. Se não der para saber, o reconhecedor detecta sozinho.
- **A conta é sempre a mesma**: o texto reconhecido perto das linhas fica gravado, e a nota da letra pode ser refeita a partir dele, sem o modelo.

### Limites

- Só **português e inglês**.
- Números compostos por extenso ("vinte e dois" no lugar de "22") não passam.
- Numa música de mais de 20 minutos, as linhas depois dos 20 minutos não contam na letra.
- Voz muito rouca, gritada ou abafada, sotaque forte e rap muito rápido confundem o reconhecedor. Ele erra com qualquer pessoa, não só com você.
- Um refrão muito repetitivo ("na na na…") pode não contar na letra: o reconhecedor se perde fácil em repetições.
- Uma letra errada ou fora do tempo tira pontos de quem cantou certo. Por isso vale a pena validar a letra.
- Na **Festa** e no **Desafio**, a classificação usa a nota final de cada apresentação. Com o modo letra ligado em só parte delas (por exemplo, uma música sem letra), notas com e sem letra entram na mesma conta, como no placar da noite.

## Privacidade

- **No modo letra, a sua voz fica só na memória do computador até o fim da música**, no máximo 20 minutos. No fim ela é analisada e **descartada**. **Nunca vai para o disco**, e nenhum arquivo de áudio é criado.
- Fora do modo letra, nada muda: a voz é analisada na hora e descartada.
- **O que fica gravado:** a nota, o texto reconhecido perto das linhas da letra e as palavras certas, no banco de dados local. Trechos ouvidos longe de qualquer linha da letra não são guardados. As letras também ficam só nele.
- **O que sai do computador:**
  - **Buscar letra**: só o **título, o artista e a duração** da música vão para o LRCLIB, e só com **Buscar letras na internet** ligado. Sua voz e suas notas nunca saem.
  - **Legendas do YouTube**: o yt-dlp pede a legenda ao YouTube, que fica sabendo qual vídeo foi consultado.
  - **Instalar modelo de fala**: o app baixa o modelo uma vez, com o seu aceite, da conversão ONNX da onnx-community no Hugging Face (pesos da OpenAI, licença MIT). Depois disso, o reconhecimento roda sem internet.

Veja também a página [Privacidade](12-privacidade.md).

## Direitos das letras

As letras são obras de terceiros. O app não vem com nenhuma: elas ficam só no banco de dados do seu computador, e o uso é responsabilidade sua, como os vídeos.

---

[← Fila e celular](16-fila-e-celular.md) · [Índice](README.md) · [Próximo: Voz guia →](18-voz-guia.md)
