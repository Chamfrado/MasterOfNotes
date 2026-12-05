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

- **yt-dlp**: busca e baixa os vídeos do YouTube;
- **ffmpeg**: junta o som e a imagem do vídeo e prepara o áudio para a análise.

Elas **não vêm no instalador** do Master Of Notes. O app as baixa direto dos sites oficiais, só depois que você aceita.

1. Abra **[Ajustes](10-ajustes-e-modo-tv.md#youtube) → YouTube**.
2. Leia o que é cada ferramenta. O app mostra a **versão**, o **tamanho**, um **resumo da licença** e o **link da fonte oficial** de cada uma. As duas juntas têm cerca de 100 MB.
3. Leia o aviso de responsabilidade.
4. Marque **Entendo que baixar vídeos pode violar os termos do YouTube e direitos autorais; o uso é de minha responsabilidade**. Sem essa marcação, nada é baixado.
5. Clique em **Instalar**. O app mostra o progresso do download de cada ferramenta.
6. Ao terminar o download, o app confere se cada arquivo é **exatamente** o esperado (pela "impressão digital" SHA-256, que vem gravada no próprio app). Se não for, por exemplo num download que veio corrompido, ele **recusa** e não deixa nada instalado pela metade. Basta tentar de novo.

<!-- TODO screenshot: media/youtube-ferramentas.png — Ajustes → YouTube, antes de instalar: as duas ferramentas com versão, tamanho, licença e link, o aviso, a caixa de aceite e o botão Instalar. -->

As ferramentas ficam em `%APPDATA%\com.masterofnotes.karaoke\tools\`. Para desinstalar, clique em **Remover** na mesma seção: o app apaga a pasta e esquece a instalação. As músicas já baixadas continuam na biblioteca.

## Adicionar uma música

1. Na **[Biblioteca](03-biblioteca.md)**, clique em **Adicionar do YouTube**.
2. **Busque** pelo nome da música (até 100 caracteres) **ou cole o link** do vídeo.
   - Na busca, aparecem até 8 resultados, com título, canal e duração. Escolha um.
   - Links aceitos: os do YouTube no formato `youtube.com/watch?v=…`, `youtu.be/…`, `m.youtube.com`, `music.youtube.com` e `youtube.com/shorts/…`. Se o link for de uma playlist, o app pega só o vídeo, não a playlist inteira. Links de outros sites são recusados.
3. O app começa a **preparar** a música em segundo plano, e você pode continuar usando o app.

<!-- TODO screenshot: media/youtube-adicionar.png — Adicionar do YouTube: campo de busca/link e a lista de resultados (títulos e canais inventados). ❓ conferir os rótulos reais do painel quando a UI entrar em main. -->

Se você adicionar de novo um vídeo que já está na biblioteca, o app **não baixa outra vez**: usa a música que já existe.

## O que acontece no preparo

O app baixa o vídeo (no máximo em 1080p, num formato que o Windows toca) e verifica se ele tem a voz do cantor. O caminho depende do tipo de vídeo.

### Vídeo com a voz do cantor (videoclipe, show)

1. O app **separa a voz** do resto da música, com o modelo de separação.
2. A voz vira a **referência melódica** da música, com os selos **Extraída** e **Referência experimental**, como em [Gerar automaticamente](05-referencia-melodica.md#gerar-automaticamente-a-partir-do-vídeo).
3. O vídeo que vai para a biblioteca fica **sem a voz**: vira um karaokê. Assim, a voz do cantor não sai pelas caixas de som e não atrapalha a sua nota. O vídeo original com voz **não é guardado**.

Se a voz do vídeo estiver fraca, vale o mesmo aviso da referência gerada: *"A voz deste vídeo está fraca: a referência pode ter ficado incompleta. Revise as notas com atenção antes de validar."*

Sem o modelo de separação instalado, o vídeo vai para a biblioteca como está, **com a voz**, e a música fica sem referência, com a mensagem *"Instale o modelo de separação em Ajustes para preparar a referência"*.

### Vídeo de karaokê (sem a voz)

Um karaokê não tem voz para o app ouvir, então ele precisa de outro vídeo da mesma música **com** a voz: o **videoclipe oficial**.

1. O vídeo de karaokê vai para a biblioteca como está e já pode ser tocado (como treino).
2. A música fica marcada como **precisa do clipe oficial**.
3. Escolha o clipe: o app sugere até 5 vídeos, buscando pelo nome da música e "clipe oficial", ou você cola o link de um vídeo.
   - Se o título do karaokê já deixa claro que é karaokê (karaoke, playback, instrumental, "sem voz"), o app pede o clipe logo na hora de adicionar. Dá para pular e escolher depois.
   - Dá para escolher o clipe na [fila](16-fila-e-celular.md) ou na Biblioteca, no computador, e na fila, pelo celular.
4. O app baixa **só o áudio** do clipe, separa a voz, anota as notas e **encaixa o tempo delas no karaokê**. O áudio do clipe é apagado no fim.
5. Se o clipe e o karaokê combinam, a música ganha a referência (**Extraída**, **Referência experimental**). A página da música passa a mostrar também o link do clipe usado.

**Se o karaokê estiver em outro tom ou andamento.** Muitos karaokês são gravados num tom diferente do original, ou um pouco mais rápidos ou lentos. Nesse caso as notas do clipe não encaixam, e o app não salva uma referência errada: mostra *"O karaokê parece estar em outro tom ou andamento que o clipe. Escolha outro clipe ou use Gravar cantando."* Escolha outro clipe (outra versão, ao vivo ou de estúdio) ou crie a referência com [Gravar cantando](05-referencia-melodica.md#gravar-cantando).

### Depois do preparo: revise e valide

A referência criada a partir do YouTube **nunca é validada sozinha**. Antes de valer ranking, confira as notas sobre o vídeo e clique em **Validar alinhamento**, como em [Revise antes de validar](05-referencia-melodica.md#revise-antes-de-validar).

### Quanto tempo leva

O download depende da sua internet. A separação da voz leva o mesmo tempo de [Gerar automaticamente](05-referencia-melodica.md#passo-a-passo): cerca de 2,5 minutos para uma música de 4 minutos num notebook recente, e mais em computadores mais lentos. O app prepara **uma música por vez**; as que estão na fila de karaokê vêm primeiro.

Se você fechar o app no meio, o preparo recomeça da próxima vez que o app abrir, e nenhum arquivo pela metade fica na biblioteca.

## Onde ficam os arquivos

- **Vídeo final:** na pasta da biblioteca, numa subpasta `YouTube`, com o nome `Artista - Título [código do vídeo].mp4`. Por exemplo: `Banda Exemplo - Canção Inventada [abc123XYZ_-].mp4` *(nome de exemplo)*. Caracteres que o Windows não aceita em nomes de arquivo são trocados.
- **Arquivos temporários:** durante o preparo, o app usa uma pasta própria em `%APPDATA%\com.masterofnotes.karaoke\downloads\`. Ela é limpa ao terminar ou se algo der errado.
- **Na Biblioteca**, a música aparece com o selo **YouTube**. Na [página da música](03-biblioteca.md#tela-da-música-detalhes) há o link do vídeo de origem e, para karaokês, o do clipe usado na referência. Os links abrem no navegador.

Para tirar uma música do YouTube da biblioteca, apague o arquivo na subpasta `YouTube`, como faria com qualquer vídeo. O histórico e o ranking dela continuam guardados (veja [Renomeei ou mudei um vídeo de lugar](13-problemas-e-faq.md#renomeei-ou-mudei-um-vídeo-de-lugar-perdi-o-ranking)).
<!-- ❓ SPEC-015 R5 (um vídeo já salvo não é baixado de novo, source_url único) não diz o que acontece se o arquivo foi apagado e o link é adicionado de novo. Conferir com o Agente 1 antes de documentar. -->



## Espaço em disco

Cada vídeo fica na pasta da biblioteca, em até 1080p. O tamanho varia muito com a duração e a qualidade do vídeo: conte com **dezenas de MB por música**, às vezes mais de 100 MB num vídeo longo em alta resolução. Durante o preparo, o app precisa de espaço extra temporário para o download.

Se o disco estiver quase cheio, o download falha com uma mensagem, e nada fica pela metade. Libere espaço (por exemplo, apagando vídeos que você não usa mais) e use **Tentar de novo**.

## Quando parar de funcionar: Atualizar yt-dlp

O YouTube muda o site com frequência, e versões antigas do yt-dlp param de buscar ou baixar. Quando um download falha desse jeito, a mensagem de erro sugere atualizar.

1. Abra **Ajustes → YouTube**.
2. Clique em **Atualizar yt-dlp**. O próprio yt-dlp baixa a versão nova do site oficial e confere o arquivo antes de trocar.
3. O app mostra a versão nova. Tente de novo.

O ffmpeg não precisa disso: ele só muda quando sai uma versão nova do Master Of Notes.

## Internet e privacidade

O app só usa a internet aqui quando **você** busca, adiciona ou instala, ou quando a fila de karaokê que você montou precisa preparar uma música. O yt-dlp fala direto com o YouTube, sem login e sem cookies do navegador. Veja o que isso significa em [Privacidade](12-privacidade.md#internet).

---

[← Glossário](14-glossario.md) · [Índice](README.md) · [Próximo: Fila e celular →](16-fila-e-celular.md)
