# 14. Glossário

[← Problemas e FAQ](13-problemas-e-faq.md) · [Índice](README.md) · [Próximo: Músicas do YouTube →](15-musicas-do-youtube.md)

<a id="a-conferir"></a>
**A conferir** — Referência melódica importada, gravada cantando ou gerada do vídeo, mas com alinhamento ainda não conferido (selo **Referência a conferir**). Apresentações com ela são treino. Veja [Referência melódica](05-referencia-melodica.md#validar).

**Afinação** — O quanto a nota que você canta é igual à nota da melodia. Vale 65% da nota final. Veja [Como a pontuação funciona](07-pontuacao.md#afinação-e-os-cents).

**Anônimo** — Nome que aparece no ranking quando ninguém escolheu um cantor (ao cantar pela Biblioteca, por exemplo).

<a id="apresentação"></a>
**Apresentação** — Uma vez em que alguém canta uma música no player, do começo até o fim ou até sair. Com referência melódica, cada apresentação ganha uma nota e entra no histórico, valendo ranking ou como [treino](#treino). Sem referência, não há nota nem histórico, só as [medidas do treino](#medidas-do-treino). Não confundir com [partida](#partida).

<a id="atraso-das-notas"></a>
**Atraso das notas** — Deslocamento, em milissegundos, que alinha a referência melódica com o vídeo. Positivo atrasa as notas; negativo adianta. Também chamado de *offset*. Vale só para aquela referência; não confundir com a [latência](#latência), que vale para todas as músicas. Veja [Referência melódica](05-referencia-melodica.md#alinhar-com-o-vídeo).

**Calibração de ruído** — Medida de 3 segundos do barulho do ambiente, feita em silêncio, para separar a sua voz do fundo. Veja [Microfone](04-microfone.md#3-calibração-de-ruído).

**Cantada** — Referência melódica criada com [Gravar cantando](05-referencia-melodica.md#gravar-cantando): alguém cantou a melodia e o app anotou as notas. A voz não é gravada.

**Cents** — Unidade para medir pequenas diferenças de altura entre notas. 100 cents = meio tom (de uma tecla do piano para a vizinha). 1200 cents = uma oitava.

**Clipe oficial** — O videoclipe da música, com a voz do cantor. O app usa o áudio dele para criar a referência de um vídeo de karaokê baixado do YouTube, e depois apaga esse áudio. Veja [Vídeo de karaokê](15-musicas-do-youtube.md#vídeo-de-karaokê-sem-a-voz).

**Cobertura** — Fração das notas da música que você acertou. É informativa: não entra na nota final.

**Dificuldade** — Fácil, Normal ou Difícil: quanto a afinação pode desviar e ainda contar como acerto. O ranking é separado por dificuldade.

**Esperando o preparo** — Situação de um vídeo do YouTube na [fila](16-fila-e-celular.md#o-que-cada-situação-significa) que espera a vez de ser preparado: o app prepara uma música por vez. Antes se chamava *Na fila de preparo*.

**Experimental** — Letra ainda não conferida por você (selo **Experimental** na seção Letra): uma letra que não foi colada ou editada por você nasce experimental, até você validá-la. Para a referência melódica, o mesmo estado se chama [a conferir](#a-conferir).

**Extraída** — Referência melódica criada com [Gerar automaticamente](05-referencia-melodica.md#gerar-automaticamente-a-partir-do-vídeo): o app separou a voz do vídeo e anotou as notas. Pode ter erros; revise antes de validar.

**ffmpeg** — Ferramenta gratuita, de outros autores, que junta o som e a imagem dos vídeos e prepara o áudio para a análise. O app a baixa do site oficial, só se você aceitar, junto com o yt-dlp. Veja [Instalar as ferramentas](15-musicas-do-youtube.md#instalar-as-ferramentas).

<a id="latência"></a>
**Latência** — O pequeno atraso entre o som acontecer e o computador ouvi-lo (ou tocá-lo). Vale para todas as músicas e muda com a saída de som (notebook, TV, Bluetooth). O app compensa com a [medição da latência](#medição-da-latência) ou o **Ajuste fino da latência**. Veja [Microfone](04-microfone.md#5-latência-atraso).

**Letra ativa** — A versão da letra de uma música que vale para a [pontuação pela letra](17-pontuacao-pela-letra.md). Uma música pode ter várias versões (do LRCLIB, das legendas, colada por você…), mas só uma é a ativa.

**LRCLIB** — Banco de letras de música gratuito e comunitário na internet, com o tempo de cada linha. O app busca nele só se você ligar **Buscar letras na internet**, e manda só o título, o artista e a duração. Veja [Buscar letra](17-pontuacao-pela-letra.md#buscar-letra-lrclib).

**Média (Festa)** — Na Festa, a classificação usa a média das rodadas concluídas de cada cantor do jeito que aparece na tela, com uma casa decimal. Médias iguais na tela empatam; aí vale quem somou mais pontos no total e, por fim, quem foi cadastrado primeiro. Veja [Festa](08-modos-de-jogo.md#festa).

<a id="medição-da-latência"></a>
**Medição da latência** — O botão **Medir latência**, na tela Microfone: o app toca 8 cliques, você bate uma palma junto com cada um, e ele calcula e salva a latência. Só é preciso se a nota parecer atrasada, e de novo quando você troca a saída de som. Veja [Medir automaticamente](04-microfone.md#medir-automaticamente-recomendado).

<a id="medidas-do-treino"></a>
**Medidas do treino** — O que o Resultado mostra quando a música não tem referência melódica: o tempo cantando e a estabilidade da afinação. Não há nota, e nada fica no ranking nem no histórico. Veja [Música sem referência](06-cantar.md#música-sem-referência).

**MIDI** — Formato de arquivo que descreve música como notas (qual nota, quando, quanto tempo), sem som gravado. Usado para importar a referência melódica.

**Modelo de fala** — O Whisper base, um modelo de reconhecimento de fala (licença MIT) que o app baixa com o seu aceite e roda no computador, sem internet. Usado para conferir as palavras que você cantou e em **Gerar da voz**. Veja [Instalar o modelo de fala](17-pontuacao-pela-letra.md#instalar-o-modelo-de-fala).

**Modelo de separação** — Arquivo `.onnx`, feito por outros autores, que o app usa para separar a voz da música do vídeo em [Gerar automaticamente](05-referencia-melodica.md#gerar-automaticamente-a-partir-do-vídeo). Você o baixa da fonte original; o app não o distribui.

**Modo letra** — Os dois modos da [pontuação pela letra](17-pontuacao-pela-letra.md): *Afinação só vale com a letra certa* e *Nota combinada*. Cada um tem o seu ranking.

**mon-melody** — Formato JSON próprio do Master Of Notes para a referência melódica.

<a id="nome-das-notas"></a>
**Nome das notas** — O app usa os nomes Dó, Ré, Mi, Fá, Sol, Lá e Si. O número depois do nome é a **oitava**: Dó4 é o Dó do meio do piano, e Dó5 fica uma oitava acima. O sinal **#** quer dizer sustenido, meio tom acima: Lá#4 fica entre Lá4 e Si4. Muitos programas de música e arquivos MIDI usam letras no lugar dos nomes:

| Letra | C | D | E | F | G | A | B |
|---|---|---|---|---|---|---|---|
| Nota | Dó | Ré | Mi | Fá | Sol | Lá | Si |

**Offset** — O mesmo que [atraso das notas](#atraso-das-notas).

**Oitava** — A mesma nota, mais aguda ou mais grave (o Dó seguinte é uma oitava acima). Cantar uma oitava acima ou abaixo vale igual na pontuação.

<a id="partida"></a>
**Partida** — Um jogo de Festa, Duelo, Desafio ou Solo, com cantores, músicas e rodadas. Cada rodada é uma [apresentação](#apresentação). Veja [Modos de jogo](08-modos-de-jogo.md).

**Placar da noite** — Na [fila](16-fila-e-celular.md), a melhor nota de cada pessoa naquela noite, contando também as apresentações de treino. Não é o ranking oficial, que só conta apresentações com a referência validada.

**Referência melódica** — A lista das notas que devem ser cantadas na música, com início e duração. Sem ela não há pontuação. Veja [Referência melódica](05-referencia-melodica.md).

**Revisão** — Número que aumenta cada vez que o atraso das notas de uma referência é salvo, ou quando você salva depois de [apagar as notas de um trecho](05-referencia-melodica.md#apagar-notas-de-um-trecho). Uma revisão nova volta a ficar [a conferir](#a-conferir), e as notas feitas com a anterior viram [versão anterior](09-ranking-e-historico.md#versão-anterior).

**Ritmo** — O quanto você começou cada nota na hora certa. Vale 20% da nota final.

**Rodada** — Nas partidas, uma vez em que um cantor canta uma música.

**Sustentação** — O quanto você segurou cada nota afinado até o fim. Vale 15% da nota final.

**Tela da TV** — Uma segunda janela do app, em tela cheia na TV ligada como tela estendida, que mostra o jogo enquanto o notebook controla. Veja [Tela da TV](19-tela-da-tv.md).

**Teste de vazamento** — Teste de 10 segundos que confere se o microfone está captando a música das caixas de som. Precisa estar aprovado para valer ranking. Veja [Microfone](04-microfone.md#teste-de-vazamento).

**Texto grande** — Ajuste que aumenta textos e botões para ver de longe. Antes se chamava Modo TV. Veja [Ajustes](10-ajustes-e-modo-tv.md#tela-e-acessibilidade).

**Trilha (MIDI)** — Cada "instrumento" dentro de um arquivo MIDI (voz, bateria, baixo…). Na importação, você escolhe a trilha da voz.

<a id="treino"></a>
**Treino** — Apresentação que recebe nota e fica no histórico, mas não entra no ranking. Veja [Valendo ranking ou treino?](06-cantar.md#valendo-ranking-ou-treino).

**UltraStar** — Formato de karaokê em texto (`.txt`), criado pela comunidade do jogo UltraStar, com as notas e a letra da música. Pode ser importado como referência; depois, alinhe com o vídeo. Veja [Arquivos UltraStar](05-referencia-melodica.md#arquivos-ultrastar-txt).

**Validada** — Referência melódica cujo alinhamento foi conferido. Libera o ranking. Uma letra validada é a que você conferiu (texto e tempo). No modo letra, o ranking também exige a letra validada.

**Vazamento** — Quando o som da música sai pelas caixas e entra no microfone. Resolve-se com fones de ouvido ou volume mais baixo.

**Versão anterior** — Selo das notas feitas com outra referência, outra revisão, outra versão do cálculo ou, no modo letra, outra versão da letra. Ficam no histórico, fora do ranking atual. Veja [Ranking e histórico](09-ranking-e-historico.md#versão-anterior).

**Voz guia** — A voz do cantor original, separada da música e guardada no computador, para ouvir junto com o vídeo. Ligada ao cantar, faz a apresentação virar treino. Veja [Voz guia](18-voz-guia.md).

**yt-dlp** — Ferramenta gratuita, de outros autores, que busca e baixa vídeos do YouTube. O app a baixa do site oficial, só se você aceitar. Quando o YouTube muda e ela para de funcionar, use **Atualizar yt-dlp**. Veja [Músicas do YouTube](15-musicas-do-youtube.md).

---

[← Problemas e FAQ](13-problemas-e-faq.md) · [Índice](README.md) · [Próximo: Músicas do YouTube →](15-musicas-do-youtube.md)
