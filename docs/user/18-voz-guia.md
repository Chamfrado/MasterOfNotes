# 18. Voz guia

[← Pontuação pela letra](17-pontuacao-pela-letra.md) · [Índice](README.md) · [Próximo: Tela da TV →](19-tela-da-tv.md)

A **voz guia** é a voz do cantor original, separada da música. Você pode ouvi-la por cima do vídeo, com o volume que quiser:

- **ao conferir a referência melódica**, para ver onde o cantor entra;
- **ao cantar**, para não se perder no tom.

Ela é útil sobretudo em vídeos de karaokê e nas músicas do YouTube, que tocam sem a voz.

## De onde vem a voz guia

O app guarda a voz guia sempre que separa a voz de uma música, sem nenhum passo a mais:

- no preparo de uma [música do YouTube](15-musicas-do-youtube.md), tanto no vídeo com a voz do cantor quanto no karaokê com o clipe oficial (aí a voz vem do clipe);
- em **[Gerar automaticamente](05-referencia-melodica.md#gerar-automaticamente-a-partir-do-vídeo)**, na tela da referência;
- em **[Gerar da voz](17-pontuacao-pela-letra.md#gerar-da-voz)**, na seção Letra.

Uma música que você já tinha antes desta versão ainda não tem voz guia. Para ela, use **Preparar voz guia** (veja abaixo).

Se o app não conseguir guardar a voz guia, a referência e a letra são salvas normalmente. Só a voz guia fica faltando, e você pode prepará-la depois.

## Preparar voz guia

Numa música sem voz guia, o botão **Preparar voz guia** aparece em dois lugares: no cartão **Voz guia** da [página da música](03-biblioteca.md#tela-da-música-detalhes) (com o selo *Sem voz guia*) e na [tela da referência](#ouvir-ao-conferir-a-referência), no lugar do controle. O app separa a voz da música e a guarda.

O progresso aparece por etapas (*Extraindo o áudio*, *Baixando o vídeo de novo*, *Lendo o áudio*, *Separando a voz*, *Gravando a voz guia*), com o botão **Cancelar**. Sair da tela também cancela. Se der errado, o motivo aparece na tela e o botão vira **Tentar de novo**.

![Cartão Voz guia na página da música, com o selo Sem voz guia, o texto "A voz original da música, separada do vídeo e guardada só neste computador", a etapa Separando a voz… com a barra de progresso e o botão Cancelar.](media/voz-guia-preparar.png)

- **Música da biblioteca:** o app usa o áudio do próprio vídeo, como em Gerar automaticamente.
- **Música do YouTube:** o app **baixa o vídeo de novo**, separa a voz e apaga o download. Se o vídeo saiu do YouTube, aparece *"O vídeo de origem não está mais disponível no YouTube."* Nesse caso, essa música fica sem voz guia.

O que é preciso:

- **as [ferramentas do YouTube](15-musicas-do-youtube.md#instalar-as-ferramentas)**, também para as músicas da biblioteca, porque é o ffmpeg que grava a voz guia num arquivo pequeno. Sem elas, aparece *"Instale as ferramentas do YouTube em Ajustes → YouTube."* e o botão **Instalar as ferramentas**, que leva até lá;
- o **[modelo de separação](05-referencia-melodica.md#instalar-o-modelo-de-separação)**, que tira a voz da música. Sem ele, aparece *"Instale o modelo de separação em Ajustes → Referência automática."*;
- **voz na música**: num vídeo de karaokê da biblioteca, que não tem a voz do cantor, não há o que guardar. Aparece *"Não encontramos uma voz clara nesta música: não há voz guia para guardar."* e nada é gravado.

Preparar a voz guia pesa no computador. Por isso, não dá para preparar enquanto o app gera uma referência ou uma letra, enquanto alguém canta no [modo letra](17-pontuacao-pela-letra.md) (*"Espere terminar a apresentação com pontuação pela letra e prepare a voz guia em seguida."*) ou enquanto a [tela da TV](19-tela-da-tv.md) toca uma música (o botão fica desativado, com o motivo embaixo). Espere terminar e tente de novo.

## Ouvir ao conferir a referência

Na [tela da referência](05-referencia-melodica.md#alinhar-com-o-vídeo), o controle **Voz guia** aparece embaixo do vídeo, no alinhamento e na [gravação cantada](05-referencia-melodica.md#gravar-cantando). Ele vai de 0 a 100% e começa em 50%. Mexer nele aqui não muda nada no player.

![Tela da referência da Música de teste: o vídeo com as notas desenhadas por cima e, logo abaixo, o controle Voz guia em 50%; à direita, o atraso das notas.](media/voz-guia-referencia.png)

Com a voz do cantor tocando por cima do vídeo, fica fácil ver se as notas desenhadas entram junto com ela. Isso ajuda a acertar o atraso das notas num vídeo de karaokê, que não tem voz.

## Ouvir ao cantar

No player, o controle **Voz guia (G)** fica ao lado do **Volume**, na barra de controles. Ele só aparece nas músicas que têm voz guia.

- **começa sempre em 0**, em cada música, e não fica salvo;
- a tecla **G** liga (50%) e desliga (0).

**Com a voz guia, a apresentação vira treino.** Ouvir o cantor original enquanto canta ajuda demais para valer ranking. Numa apresentação que vale ranking, a primeira vez que você sobe o controle aparece a pergunta **Ligar a voz guia?**: *"Com a voz guia, esta vez vira treino e não entra no ranking."* **Continuar valendo** deixa a voz guia desligada. Com **Ligar e virar treino**, a apresentação passa a ser treino, com o motivo *"Voz guia ligada: esta vez é treino."* Baixar o volume de volta para 0 não desfaz isso.

![Player com a janela "Ligar a voz guia?": "Com a voz guia, esta vez vira treino e não entra no ranking.", com os botões Continuar valendo e Ligar e virar treino.](media/voz-guia-confirmar.png)

**No modo letra, a letra não é analisada.** O microfone ouviria a voz guia pelas caixas de som e daria pontos para ela. O Resultado mostra *"Com a voz guia ligada, a letra não é analisada."*

Antes de o cantor entrar (na introdução, por exemplo), a voz guia fica em silêncio. Ela acompanha o vídeo quando você pausa, continua ou pula um trecho.

## Espaço em disco e apagar

Cada voz guia ocupa **cerca de 3 MB**. Elas ficam em `%APPDATA%\com.masterofnotes.karaoke\guides\`.

- Para apagar a voz guia de uma música, use **Apagar voz guia** no cartão **Voz guia** da [página da música](03-biblioteca.md#tela-da-música-detalhes). O app pergunta antes, **Apagar a voz guia?**: *"Para usar de novo, será preciso prepará-la outra vez, o que leva alguns minutos."* Clique em **Apagar voz guia** para confirmar (ou **Cancelar**). Aparece *Voz guia apagada.*
- Em **[Ajustes](10-ajustes-e-modo-tv.md#voz-guia)**, o cartão **Voz guia** mostra quantas músicas têm voz guia e o espaço total (por exemplo, *12 músicas, 36,4 MB.*). O botão **Apagar todas** pede confirmação. As referências, as letras e o histórico ficam.

![Cartão Voz guia em Ajustes: o texto sobre os cerca de 3 MB por música, "1 música, 3 MB." e o botão Apagar todas.](media/ajustes-voz-guia.png)

Uma música que some da biblioteca (você apagou ou moveu o vídeo) continua com a voz guia guardada, como acontece com o histórico.

## Privacidade e direitos

- A voz guia é a **voz da música**, tirada de um arquivo que você já tem. Ela fica **só no seu computador**.
- **O som do microfone continua nunca sendo gravado.** A voz guia não tem nada da sua voz.
- A voz guia é parte de uma obra de terceiros, como o vídeo, a referência e a letra. O uso é responsabilidade sua.

Veja também [Privacidade](12-privacidade.md).

---

[← Pontuação pela letra](17-pontuacao-pela-letra.md) · [Índice](README.md) · [Próximo: Tela da TV →](19-tela-da-tv.md)
