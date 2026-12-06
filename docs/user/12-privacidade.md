# 12. Privacidade

[← Atualizações](11-atualizacoes.md) · [Índice](README.md) · [Próximo: Problemas e FAQ →](13-problemas-e-faq.md)

## Resumo

- **O áudio do microfone nunca é gravado.** Ele é analisado dentro do seu computador e descartado. Na [pontuação pela letra](17-pontuacao-pela-letra.md), a voz fica na memória até o fim da música e é descartada depois da análise, sem ir para o disco.
- **A voz da música pode ficar guardada.** A [voz guia](18-voz-guia.md) é a voz do cantor original, separada da música e guardada no seu computador. Não tem nada da sua voz.
- **Tudo fica no seu computador.** Não há conta, cadastro, nuvem nem envio de dados de uso.
- **A internet só é usada quando você pede ou liga a opção:** para procurar atualizações (se você permitir), para buscar e baixar [músicas do YouTube](15-musicas-do-youtube.md) e as ferramentas que fazem isso, para buscar letras no LRCLIB (se você permitir; com a opção ligada, a fila também busca sozinha ao preparar uma música do YouTube) e para baixar o modelo de fala.
- **O acesso pelo celular fica na rede da sua casa** e vem desligado. Veja [Rede local (celular)](#rede-local-celular).

## O microfone

Enquanto você canta (e nas telas de teste do microfone), o app lê o som do microfone em pequenos pedaços e calcula a altura da nota e o volume. Só esses números são usados, e só durante a música. Ao final, ficam guardados apenas **os resultados**: a nota, as partes da nota (afinação, ritmo, sustentação), a data e o cantor.

Não existe opção de gravar a sua voz, e nenhum arquivo com o som do microfone é criado. (A [voz guia](18-voz-guia.md) é outra coisa: é a voz do cantor original, tirada da música.)

### No modo letra

Com a [pontuação pela letra](17-pontuacao-pela-letra.md) ligada, o app precisa ouvir as palavras, e não só a nota. Por isso:

- durante a música, a sua voz fica **só na memória do computador**, no máximo 20 minutos;
- no fim da música, o modelo de fala reconhece as palavras **no seu computador**, sem internet;
- em seguida, a voz é **descartada**. Ela **nunca vai para o disco**, e nenhum arquivo com a sua voz é criado;
- ficam guardados só **a nota, o texto reconhecido perto das linhas da letra e as palavras certas**. Trechos ouvidos longe de qualquer linha da letra (um comentário no meio de um solo, por exemplo) **não são guardados**.

## O que fica salvo e onde

Tudo fica em `%APPDATA%\com.masterofnotes.karaoke\`, num banco de dados local (`masterofnotes.db`):

- o caminho da pasta da biblioteca e a lista de vídeos (nome do arquivo, título, artista, duração);
- as referências melódicas que você importou;
- os nomes dos cantores cadastrados;
- as notas de cada apresentação, com data, dificuldade e versão do cálculo;
- as partidas (Festa, Duelo, Desafio, Solo) e as noites de [fila](16-fila-e-celular.md), com o placar e os nomes de quem cantou;
- o link do YouTube de cada música baixada de lá (e do clipe usado na referência);
- as letras das músicas (coladas por você, do UltraStar, do LRCLIB, das legendas ou reconhecidas da voz da música) e, nas apresentações no modo letra, o texto que o app reconheceu da sua voz;
- os seus ajustes (microfone escolhido, calibração, latência, volume, dificuldade etc.).

Seus **vídeos não são copiados**: o app guarda só o caminho deles. A exceção são as [músicas do YouTube](15-musicas-do-youtube.md): o app grava o vídeo baixado na sua pasta da biblioteca, na subpasta `YouTube`, e a partir daí ele é um arquivo seu como os outros.

Se você instalar as [ferramentas do YouTube](15-musicas-do-youtube.md#instalar-as-ferramentas) (yt-dlp e ffmpeg), elas ficam em `%APPDATA%\com.masterofnotes.karaoke\tools\`. Durante o preparo de uma música, o download fica numa pasta temporária, `%APPDATA%\com.masterofnotes.karaoke\downloads\`, que é limpa no fim.

Se você instalar o [modelo de fala](17-pontuacao-pela-letra.md#instalar-o-modelo-de-fala), ele fica em `%APPDATA%\com.masterofnotes.karaoke\models\speech\`.

Se você instalar o [modelo de separação](05-referencia-melodica.md#instalar-o-modelo-de-separação), uma cópia dele fica em `%APPDATA%\com.masterofnotes.karaoke\models\`. Ao gerar uma referência a partir do vídeo, o áudio do vídeo é analisado na memória e descartado. Ficam guardadas as notas e a voz guia.

A [voz guia](18-voz-guia.md) de cada música (a voz do cantor original, separada da música, cerca de 3 MB) fica em `%APPDATA%\com.masterofnotes.karaoke\guides\`. Ela é tirada de um arquivo que você já tem e não sai do computador. Para apagar, use **Ajustes** (todas) ou a tela da referência (uma música).

O app também mantém um **registro técnico** (log) em `%LOCALAPPDATA%\com.masterofnotes.karaoke\logs\`, para ajudar a entender erros. Ele não contém áudio.

Para apagar tudo, desinstale o app e apague a pasta `%APPDATA%\com.masterofnotes.karaoke\` (veja [Desinstalar](01-instalacao.md#desinstalar)).

## Internet

O app só acessa a internet nestes casos, sempre por uma ação sua ou por uma opção que você ligou:

- **Verificação de atualizações**, na página de versões do projeto no GitHub: automática ao abrir o app, **só se você ligar** **Verificar atualizações ao abrir** (vem desligado), ou quando você clica em **Verificar agora**.
- **Instalar as ferramentas do YouTube** (quando você clica em **Instalar**): o app baixa o yt-dlp e o ffmpeg dos sites oficiais. **Atualizar yt-dlp** também baixa a versão nova do site oficial do yt-dlp.
- **Músicas do YouTube**: quando você (ou alguém pelo celular) busca ou adiciona um vídeo, e quando a fila que você montou prepara uma música. Quem acessa o YouTube é o yt-dlp, **sem login e sem os cookies do seu navegador**.
- **Buscar letra** (quando você clica em **Buscar letra**, ou quando a fila prepara uma música do YouTube sem letra), **só se você ligar** **Buscar letras na internet** em Ajustes (vem desligado): o app pergunta ao [LRCLIB](https://lrclib.net) pela letra e manda **só o título, o artista e a duração** da música.
- **Legendas do YouTube** (quando você clica no botão, numa música do YouTube): o yt-dlp pede ao YouTube a legenda do vídeo.
- **Preparar voz guia**, numa música do YouTube (quando você clica no botão): o yt-dlp baixa o vídeo de novo, para separar a voz. O download é apagado no fim.
- **Instalar modelo de fala** (quando você clica no botão, depois do aceite): o app baixa o modelo de reconhecimento de fala uma vez, da conversão ONNX da onnx-community no Hugging Face (pesos da OpenAI, licença MIT), e confere cada arquivo antes de usar. O reconhecimento em si roda sem internet.

O app **não baixa** o modelo de separação: quem baixa é você, pelo navegador, na página da fonte.

Nesses acessos, como em qualquer acesso a um site, o servidor do outro lado recebe dados técnicos da conexão, como o endereço de rede do seu computador. O YouTube também fica sabendo **o que foi buscado e quais vídeos foram baixados**, como acontece quando você busca e assiste pelo navegador, e o LRCLIB fica sabendo **de qual música você buscou a letra**. O app não envia nada sobre você, sua voz, seu microfone ou suas notas.

Sem internet, tudo que já está no computador funciona normalmente, inclusive as músicas já baixadas do YouTube, as letras já guardadas e a pontuação pela letra. Só as buscas e os downloads ficam indisponíveis.

## Rede local (celular)

O [acesso pelo celular](16-fila-e-celular.md#pedir-músicas-pelo-celular) faz o computador atender os celulares **dentro do Wi-Fi da sua casa**. Ele não usa a internet.

- Vem **desligado** e não liga sozinho. Você liga a cada festa e desliga quando quiser.
- Só funciona com o **QR code** (ou o endereço completo), que leva um código secreto. O código muda cada vez que o acesso é ligado ou em **Gerar novo código**, e **não é gravado** no computador.
- Pedidos vindos de fora da rede local (da internet) são recusados.
- O que passa pelo Wi-Fi são **nomes de quem canta e de músicas**, sem criptografia. Não passa senha nem dado pessoal sensível, e o celular não lê arquivos do computador.
- Na primeira vez, o Windows pergunta se libera o app no firewall: libere **só em redes privadas** (veja [o passo a passo](16-fila-e-celular.md#a-primeira-vez-o-aviso-do-firewall-do-windows)).

## Direitos das músicas

O Master Of Notes não vem com músicas, vídeos, letras ou referências. Você é responsável pelos direitos do conteúdo que usar, inclusive das letras, que ficam só no seu computador. Isso vale em dobro para os vídeos do YouTube: **os termos do YouTube proíbem baixar vídeos** sem permissão, e baixar pode violar direitos autorais. Veja o aviso em [Músicas do YouTube](15-musicas-do-youtube.md).

---

[← Atualizações](11-atualizacoes.md) · [Índice](README.md) · [Próximo: Problemas e FAQ →](13-problemas-e-faq.md)
