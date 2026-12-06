# 15. Músicas do YouTube

[← Glossário](14-glossario.md) · [Índice](README.md) · [Próximo: Fila e celular →](16-fila-e-celular.md)

Você pode colocar uma música na biblioteca a partir de um vídeo do YouTube: busca pelo nome ou cola o link, e o app baixa o vídeo para a sua pasta de músicas. Depois de baixada, ela é uma música como qualquer outra: toca sem internet, tem ranking e histórico.

> **Leia antes de usar: a responsabilidade é sua.**
>
> - **Os Termos de Serviço do YouTube proíbem baixar vídeos** sem permissão do YouTube ou de quem tem os direitos sobre o conteúdo.
> - Baixar e usar uma música pode **violar direitos autorais**, conforme a música e o país.
> - O Master Of Notes não vem com músicas e não decide o que você baixa. **A decisão e a responsabilidade por cada uso são suas.** Prefira conteúdo que você tem o direito de usar.
>
> O app mostra este aviso antes de instalar as ferramentas e só continua se você confirmar que entendeu.

## Antes de começar

- **A pasta da biblioteca precisa estar escolhida.** É lá que os vídeos baixados ficam. Veja [Escolher a pasta](03-biblioteca.md#escolher-a-pasta).
- **As ferramentas do YouTube precisam estar instaladas** (veja abaixo). O app não vem com elas.
- **Recomendado: o [modelo de separação](05-referencia-melodica.md#instalar-o-modelo-de-separação).** É com ele que o app tira a voz do vídeo e cria a [referência melódica](05-referencia-melodica.md) sozinho. Sem ele, a música é baixada, mas fica **sem referência** (toca só como treino, sem nota).
- **Internet**, só durante a busca e o download.
- **Espaço em disco** para os vídeos (veja [Espaço em disco](#espaço-em-disco)).

## Instalar as ferramentas

O app usa duas ferramentas gratuitas, feitas por outros autores:

- **yt-dlp**: *"Busca e baixa os vídeos do YouTube."*;
- **ffmpeg**: *"Junta áudio e vídeo e lê o áudio para preparar a referência."*

Elas **não vêm no instalador** do Master Of Notes. O app as baixa direto dos sites oficiais, só depois que você aceita.

1. Abra **[Ajustes](10-ajustes-e-modo-tv.md#youtube) → YouTube**.
2. Leia o que é cada ferramenta. Para cada uma, o app mostra a **versão**, o **tamanho** do download, a **Licença** e o link **Fonte oficial**, que abre no navegador. O download das duas soma cerca de 140 MB: o yt-dlp tem cerca de 23 MB e o ffmpeg, cerca de 114 MB compactado. O yt-dlp é de domínio público (Unlicense); o ffmpeg vem numa compilação com licença GPL-3.0.
3. Leia o aviso: *"Os Termos de Serviço do YouTube proíbem baixar conteúdo sem permissão do YouTube ou de quem tem os direitos, e o uso pode violar direitos autorais, conforme o conteúdo e o país. Use só com vídeos que você pode baixar. A responsabilidade de cada uso é sua."*
4. Marque **Entendo que baixar vídeos pode violar os termos do YouTube e direitos autorais; o uso é de minha responsabilidade**. Sem essa marcação, o botão **Instalar** fica desativado e nada é baixado.
5. Clique em **Instalar**. O botão passa a mostrar *"Baixando e conferindo…"*, com uma barra de progresso para cada ferramenta.
6. Ao terminar o download, o app confere se cada arquivo é **exatamente** o esperado (pela "impressão digital" SHA-256, que vem gravada no próprio app). Se tudo confere, aparece *"Ferramentas do YouTube instaladas."* Se não, por exemplo num download que veio corrompido, aparece *"O download veio com defeito e foi descartado. Nada foi instalado. Tente de novo."*

![Ajustes, seção YouTube, antes de instalar: yt-dlp e ffmpeg com versão, tamanho, licença e o link Fonte oficial, o aviso sobre os Termos de Serviço do YouTube, a caixa "Entendo que baixar vídeos pode violar os termos do YouTube e direitos autorais; o uso é de minha responsabilidade" e o botão Instalar.](media/youtube-ferramentas.png)

*Versões, tamanhos e links de exemplo: no app aparecem os das ferramentas de verdade.*

Depois de instaladas, a seção mostra *"Instaladas em <data>. Se um download do YouTube falhar, atualize o yt-dlp primeiro."*, com os botões **Atualizar yt-dlp** e **Remover**.

As ferramentas ficam em `%APPDATA%\com.masterofnotes.karaoke\tools\`. **Remover** apaga essa pasta e desfaz a instalação (*"Ferramentas do YouTube removidas."*). As músicas já baixadas continuam na biblioteca.

## Adicionar uma música

1. Na **[Biblioteca](03-biblioteca.md)**, clique em **Adicionar do YouTube**. Sem a pasta da biblioteca escolhida, a janela explica *"O vídeo do YouTube é salvo na pasta da biblioteca. Escolha a pasta primeiro."* e oferece **Escolher pasta**. Se as ferramentas não estiverem instaladas, a janela avisa *"Para buscar e baixar do YouTube, instale primeiro as ferramentas em Ajustes → YouTube."* e oferece **Abrir Ajustes → YouTube**.
2. No campo **Buscar no YouTube ou colar um link**, digite o nome da música (até 100 caracteres) e clique em **Buscar**, ou cole o link do vídeo (o botão vira **Usar link**).
   - A busca mostra até 8 resultados, com o título, o canal e a duração. Os que parecem karaokê levam a marca **karaokê**.
   - Links aceitos: os do YouTube no formato `youtube.com/watch?v=…`, `youtu.be/…`, `m.youtube.com`, `music.youtube.com` e `youtube.com/shorts/…`. Se o link for de uma playlist, o app pega só o vídeo, não a playlist inteira. Links de outros sites são recusados.
3. Clique em **Salvar** no resultado que você quer. Aparece *"Preparando “<título>”. Acompanhe na Biblioteca."* Se o resultado parece karaokê, o app pede antes o clipe oficial (veja [Vídeo de karaokê](#vídeo-de-karaokê-sem-a-voz)).
4. O app prepara a música em segundo plano, e você pode continuar usando o app. Enquanto isso, ela aparece na Biblioteca, na seção **Do YouTube**, com a situação e o progresso.

![Janela Adicionar do YouTube: o campo "Buscar no YouTube ou colar um link", o botão Buscar e três resultados de exemplo com título, canal e duração, um deles com a marca karaokê, cada um com o botão Salvar.](media/youtube-adicionar.png)

*Títulos e canais de exemplo, inventados.*

**O que não dá para baixar:**

- vídeos com **mais de 20 minutos**: *"Vídeo longo demais (máximo de 20 minutos)."*;
- **transmissões ao vivo e estreias**: *"Transmissões ao vivo e estreias não são aceitas."* Elas também não aparecem nos resultados da busca.

Se você adicionar de novo um vídeo que já está na biblioteca, o app **não baixa outra vez**: avisa *"“<título>” já está na biblioteca."* Se o arquivo dela foi apagado ou sumiu da pasta, o app baixa de novo.

## O que acontece no preparo

O app baixa o vídeo (no máximo em 1080p, num formato que o Windows toca) e verifica se ele tem a voz do cantor. Na seção **Do YouTube** da Biblioteca e na [Fila](16-fila-e-celular.md), cada música mostra a situação (**Na fila de preparo**, **Baixando**, **Preparando**…) e a etapa, com a porcentagem: *baixando*, *lendo o áudio*, *separando a voz*, *escrevendo as notas*, *alinhando ao karaokê* ou *gravando o vídeo*. O caminho depende do tipo de vídeo.

### Vídeo com a voz do cantor (videoclipe, show)

1. O app **separa a voz** do resto da música, com o modelo de separação.
2. A voz vira a **referência melódica** da música, com os selos **Extraída** e **Referência a conferir**, como em [Gerar automaticamente](05-referencia-melodica.md#gerar-automaticamente-a-partir-do-vídeo).
3. O vídeo que vai para a biblioteca fica **sem a voz**: vira um karaokê. Assim, a voz do cantor não sai pelas caixas de som e não atrapalha a sua nota. O vídeo original com voz **não é guardado**.

Se a voz do vídeo estiver fraca, vale o mesmo aviso da referência gerada: *"A voz deste vídeo está fraca: a referência pode ter ficado incompleta. Revise as notas com atenção antes de validar."*

Sem o modelo de separação instalado, o vídeo vai para a biblioteca como está, **com a voz**, e a música fica **Sem referência**, com a mensagem *"Instale o modelo de separação em Ajustes → Referência automática para preparar a referência."*. Depois de instalar o modelo, use **Tentar de novo**: o app cria a referência a partir da voz, mas o vídeo que já está na biblioteca **continua com a voz** (não é trocado pela versão sem voz). Para ter o vídeo sem voz, instale o modelo **antes** de adicionar a música.

### Vídeo de karaokê (sem a voz)

Um karaokê não tem voz para o app ouvir, então ele precisa de outro vídeo da mesma música **com** a voz: o **videoclipe oficial**.

1. O vídeo de karaokê vai para a biblioteca como está e já pode ser tocado (como treino, sem nota).
2. A música fica marcada **Precisa do clipe oficial**.
3. Clique em **Escolher clipe oficial** (na seção **Do YouTube** da Biblioteca, na [Fila](16-fila-e-celular.md) ou no celular). Abre a janela **Escolha o videoclipe oficial**, já com sugestões: o app busca pelo nome da música mais "clipe oficial". Você também pode buscar outro nome ou colar um link no campo **Buscar o clipe oficial ou colar o link**.
4. Clique em **Usar este clipe** no clipe certo. Aparece *"Clipe escolhido. A referência vai ser preparada."* Para decidir depois, clique em **Agora não**.
5. O app baixa **só o áudio** do clipe, separa a voz, anota as notas e **encaixa o tempo delas no karaokê**. O áudio do clipe é apagado no fim.
6. Se o clipe e o karaokê combinam, a música ganha a referência (**Extraída**, **Referência a conferir**). A [página da música](03-biblioteca.md#tela-da-música-detalhes) passa a mostrar também a linha **Clipe da referência**.

O clipe só pode ser escolhido (ou trocado) enquanto a música espera o preparo, está **Precisa do clipe oficial** ou ficou **Sem referência**. Numa música **Pronta**, o app recusa: *"Esta música já está pronta; o clipe não pode ser trocado."* Numa música que **Falhou**, use **Tentar de novo** antes: *"O preparo desta música falhou. Use "Tentar de novo" antes de trocar o clipe."*

Se o resultado escolhido em **Adicionar do YouTube** já parece karaokê (o título fala em karaoke, playback, instrumental ou "sem voz"), a janela pede o clipe logo na hora. Dá para pular com **Salvar sem o clipe (escolher depois)**.

![Janela Escolha o videoclipe oficial: o texto que explica por que o clipe é necessário, o campo "Buscar o clipe oficial ou colar o link" com a sugestão já buscada, resultados de exemplo com o botão Usar este clipe e, embaixo, Salvar sem o clipe (escolher depois).](media/youtube-clipe.png)

**Se o karaokê estiver em outro tom ou andamento.** Muitos karaokês são gravados num tom diferente do original, ou um pouco mais rápidos ou lentos. Nesse caso as notas do clipe não encaixam, e o app não salva uma referência errada: a música fica **Sem referência**, com *"O karaokê parece estar em outro tom ou andamento que o clipe. Escolha outro clipe ou use Gravar cantando."* Clique em **Escolher clipe oficial** de novo e tente outra versão (ao vivo ou de estúdio), ou crie a referência com [Gravar cantando](05-referencia-melodica.md#gravar-cantando).

### Depois do preparo: revise e valide

A referência criada a partir do YouTube **nunca é validada sozinha**. Antes de valer ranking, confira as notas sobre o vídeo e clique em **Validar alinhamento**, como em [Revise antes de validar](05-referencia-melodica.md#revise-antes-de-validar). As notas já vêm no tempo do vídeo, por isso essas músicas não têm o botão **Alinhar automaticamente**. Se precisar, ajuste o atraso das notas à mão, como em [Alinhar com o vídeo](05-referencia-melodica.md#alinhar-com-o-vídeo). Se sobraram notas num trecho sem canto (um solo, uma fala), [apague as notas desse trecho](05-referencia-melodica.md#apagar-notas-de-um-trecho).

E o contrário também vale: **uma referência que você validou nunca é substituída pelo preparo automático**, nem com **Tentar de novo**. Se quiser outra, troque-a você mesmo na [tela da referência](05-referencia-melodica.md).

### Quanto tempo leva

O download depende da sua internet. A separação da voz leva o mesmo tempo de [Gerar automaticamente](05-referencia-melodica.md#passo-a-passo): cerca de 2,5 minutos para uma música de 4 minutos num notebook recente, e mais em computadores mais lentos. O app prepara **uma música por vez** (**Na fila de preparo** quer dizer que ela espera a vez); as que estão na fila de karaokê vêm primeiro. Em computadores com **4 núcleos de processador ou menos**, o preparo costuma levar mais tempo que a própria música: numa festa, ponha os pedidos com bastante antecedência.

Se você fechar o app no meio, o preparo recomeça da próxima vez que o app abrir, e nenhum arquivo pela metade fica na biblioteca.

### Se der errado

A música fica **Falhou**, com a mensagem do motivo, e o botão **Tentar de novo**. As mensagens mais comuns:

- *"O YouTube mudou e o yt-dlp precisa ser atualizado. Use "Atualizar yt-dlp" em Ajustes → YouTube e tente de novo."* Veja [Quando parar de funcionar: Atualizar yt-dlp](#quando-parar-de-funcionar-atualizar-yt-dlp).
- *"Este vídeo não está disponível (privado, removido ou com restrição de idade ou região)."* O app não entra na sua conta do YouTube, então esses vídeos não podem ser baixados. Escolha outro.
- *"Sem conexão com o YouTube. Verifique a internet e tente de novo."*
- *"A conexão com o YouTube caiu ou ficou lenta demais durante o download. Verifique a internet e tente de novo."* Com a conexão de volta, clique em **Tentar de novo**.

## Onde ficam os arquivos

- **Vídeo final:** na pasta da biblioteca, numa subpasta `YouTube`, com o nome `Artista - Título [código do vídeo].mp4`. Por exemplo: `Banda Exemplo - Canção Inventada [abc123XYZ_-].mp4` *(nome de exemplo)*. Caracteres que o Windows não aceita em nomes de arquivo são trocados.
- **Arquivos temporários:** durante o preparo, o app usa uma pasta própria em `%APPDATA%\com.masterofnotes.karaoke\downloads\`. Ela é limpa ao terminar ou se algo der errado.
- **A subpasta `YouTube` sempre entra na biblioteca**, mesmo com **Procurar também nas subpastas** desligado em Ajustes.
- **Na Biblioteca**, a música aparece com o selo **YouTube**. A duração dela só aparece depois da primeira vez que a música toca. Na [página da música](03-biblioteca.md#tela-da-música-detalhes), a linha **Origem** traz o link do vídeo e, para karaokês, a linha **Clipe da referência** traz o link do clipe usado. Os links abrem no navegador.

Para tirar uma música do YouTube da biblioteca, apague o arquivo na subpasta `YouTube`, como faria com qualquer vídeo. O histórico e o ranking dela continuam guardados (veja [Renomeei ou mudei um vídeo de lugar](13-problemas-e-faq.md#renomeei-ou-mudei-um-vídeo-de-lugar-perdi-o-ranking)). Se mais tarde você adicionar o mesmo link de novo, o app baixa o vídeo outra vez, e a música volta com o histórico dela.

## Espaço em disco

Cada vídeo fica na pasta da biblioteca, em até 1080p. O tamanho varia muito com a duração e a qualidade do vídeo: conte com **dezenas de MB por música**, às vezes mais de 100 MB num vídeo longo em alta resolução. Durante o preparo, o app precisa de espaço extra temporário para o download. As ferramentas ocupam cerca de 140 MB. A [voz guia](18-voz-guia.md) de cada música ocupa mais cerca de 3 MB, na pasta do app.

Se o disco estiver quase cheio, o download falha com uma mensagem, e nada fica pela metade. Libere espaço (por exemplo, apagando vídeos que você não usa mais) e use **Tentar de novo**.

## Quando parar de funcionar: Atualizar yt-dlp

O YouTube muda o site com frequência, e versões antigas do yt-dlp param de buscar ou baixar. Quando um download falha desse jeito, a mensagem diz *"O YouTube mudou e o yt-dlp precisa ser atualizado. Use "Atualizar yt-dlp" em Ajustes → YouTube e tente de novo."*

1. Abra **Ajustes → YouTube**.
2. Clique em **Atualizar yt-dlp** (o botão mostra *"Atualizando…"*). O próprio yt-dlp baixa a versão nova do site oficial e confere o arquivo antes de trocar.
3. O app mostra *"yt-dlp atualizado: versão …"*. Use **Tentar de novo** na música que falhou.

Se aparecer *"Não foi possível atualizar o yt-dlp. Verifique a conexão e tente de novo."*, confira a internet. Com internet funcionando, o site de onde vem a atualização (GitHub) pode estar limitando pedidos naquele momento: espere alguns minutos e tente de novo.

O ffmpeg não precisa disso: ele só muda quando sai uma versão nova do Master Of Notes.

## Internet e privacidade

O app só usa a internet aqui quando **você** busca, adiciona ou instala, ou quando a fila de karaokê que você montou precisa preparar uma música. O yt-dlp fala direto com o YouTube, sem login e sem cookies do navegador. Veja o que isso significa em [Privacidade](12-privacidade.md#internet).

---

[← Glossário](14-glossario.md) · [Índice](README.md) · [Próximo: Fila e celular →](16-fila-e-celular.md)
