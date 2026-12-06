# 18. Voz guia

[← Pontuação pela letra](17-pontuacao-pela-letra.md) · [Índice](README.md) · [Próximo: Tela da TV →](19-tela-da-tv.md)

<!-- RASCUNHO (T-020-06): texto pela SPEC-020. Conferir rótulos e mensagens com a UI do Agente 3 e pôr as capturas quando ela entrar em main. -->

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

Numa música sem voz guia, o lugar do controle mostra o botão **Preparar voz guia**. O app separa a voz da música e a guarda. O progresso aparece na tela, e dá para cancelar.

- **Música da biblioteca:** o app usa o áudio do próprio vídeo, como em Gerar automaticamente.
- **Música do YouTube:** o app **baixa o vídeo de novo**, separa a voz e apaga o download. Se o vídeo saiu do YouTube, aparece *"O vídeo de origem não está mais disponível no YouTube."* Nesse caso, essa música fica sem voz guia.

O que é preciso:

- **as [ferramentas do YouTube](15-musicas-do-youtube.md#instalar-as-ferramentas)**, também para as músicas da biblioteca, porque é o ffmpeg que grava a voz guia num arquivo pequeno. Sem elas, o app oferece instalar, com o aceite de sempre;
- o **[modelo de separação](05-referencia-melodica.md#instalar-o-modelo-de-separação)**, que tira a voz da música. Sem ele, o app avisa e leva você a **Ajustes → Referência automática**, como em Gerar automaticamente;
- **voz na música**: num vídeo de karaokê da biblioteca, que não tem a voz do cantor, não há o que guardar, e nada é gravado.

Preparar a voz guia pesa no computador. Por isso, não dá para preparar enquanto o app gera uma referência ou uma letra, enquanto alguém canta no [modo letra](17-pontuacao-pela-letra.md) ou enquanto a [tela da TV](19-tela-da-tv.md) toca uma música. Espere terminar e tente de novo.

## Ouvir ao conferir a referência

Na [tela da referência](05-referencia-melodica.md#alinhar-com-o-vídeo), o controle **Voz guia** aparece junto do alinhamento e da gravação cantada. Ele vai de 0 a 100% e começa em 50%.

Com a voz do cantor tocando por cima do vídeo, fica fácil ver se as notas desenhadas entram junto com ela. Isso ajuda a acertar o offset num vídeo de karaokê, que não tem voz.

## Ouvir ao cantar

No player, o controle **Voz guia** fica ao lado do **Volume**:

- **começa sempre em 0**, em cada música, e não fica salvo;
- a tecla **G** liga (50%) e desliga (0).

**Com a voz guia, a partida vira treino.** Ouvir o cantor original enquanto canta ajuda demais para valer ranking. Numa partida que vale ranking, a primeira vez que você sobe o controle aparece a pergunta: *"Com a voz guia, esta vez vira treino e não entra no ranking."* Se confirmar, a partida passa a ser treino, com o motivo *"Voz guia ligada: esta vez é treino."* Baixar o volume de volta para 0 não desfaz isso.

**No modo letra, a letra não é analisada.** O microfone ouviria a voz guia pelas caixas de som e daria pontos para ela. O Resultado mostra *"Com a voz guia ligada, a letra não é analisada."*

Antes de o cantor entrar (na introdução, por exemplo), a voz guia fica em silêncio. Ela acompanha o vídeo quando você pausa, continua ou pula um trecho.

## Espaço em disco e apagar

Cada voz guia ocupa **cerca de 3 MB**. Elas ficam em `%APPDATA%\com.masterofnotes.karaoke\guides\`.

- Para apagar a voz guia de uma música, use **Apagar voz guia**, na [página da música](03-biblioteca.md#tela-da-música-detalhes).
- Em **[Ajustes](10-ajustes-e-modo-tv.md)**, a seção da voz guia mostra quantas músicas têm voz guia e o espaço total, com um botão para apagar todas.

Uma música que some da biblioteca (você apagou ou moveu o vídeo) continua com a voz guia guardada, como acontece com o histórico.

## Privacidade e direitos

- A voz guia é a **voz da música**, tirada de um arquivo que você já tem. Ela fica **só no seu computador**.
- **O som do microfone continua nunca sendo gravado.** A voz guia não tem nada da sua voz.
- A voz guia é parte de uma obra de terceiros, como o vídeo, a referência e a letra. O uso é responsabilidade sua.

Veja também [Privacidade](12-privacidade.md).

---

[← Pontuação pela letra](17-pontuacao-pela-letra.md) · [Índice](README.md) · [Próximo: Tela da TV →](19-tela-da-tv.md)
