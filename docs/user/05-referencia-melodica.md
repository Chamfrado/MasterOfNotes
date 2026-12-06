# 5. Referência melódica

[← Microfone](04-microfone.md) · [Índice](README.md) · [Próximo: Cantar →](06-cantar.md)

## O que é e por que é necessária

O vídeo de karaokê tem imagem, música e letra, mas **não diz ao computador quais notas devem ser cantadas**. A **referência melódica** é essa lista de notas: qual nota, quando começa e quanto dura. É contra ela que o Master Of Notes compara a sua voz.

- **Sem referência, não há pontuação.** Você pode cantar, mas o resultado mostra só as medidas do treino (veja [Cantar](06-cantar.md#resultado)).
- A melodia vem de um arquivo, de alguém que a cante ou, se o vídeo tiver a voz do cantor, do próprio vídeo, com um modelo que você instala.

## De onde tirar a referência

Há quatro caminhos:

| Caminho | Quando usar | Selo da fonte |
|---|---|---|
| **Importar um arquivo** MIDI ou JSON | Quando você tem o arquivo da melodia. É o caminho **mais preciso**: as notas foram escritas uma a uma. | **MIDI** ou **JSON** |
| **[Importar um arquivo UltraStar](#arquivos-ultrastar-txt)** (`.txt`) | Quando você tem o arquivo UltraStar da música. As notas também foram escritas uma a uma, mas o tempo costuma seguir a gravação original, e não o seu vídeo: **alinhe depois de importar**. | **UltraStar** |
| **[Gravar cantando](#gravar-cantando)** | Quando você **não tem** o arquivo. Alguém que conhece bem a música canta a melodia junto com o vídeo e o app anota as notas. | **Cantada** |
| **[Gerar automaticamente](#gerar-automaticamente-a-partir-do-vídeo)** | Quando o vídeo **tem a voz do cantor** e você instalou o modelo de separação. O app separa a voz da música e anota as notas sozinho. É o caminho mais rápido, mas **pode errar**: revise antes de validar. | **Extraída** |

Vídeo de karaokê **só instrumental** (sem a voz do cantor) não tem a melodia dentro dele. Para esses, use um arquivo ou Gravar cantando.

Numa música sem referência, a tela da referência mostra o cartão **Sem referência** com três caminhos: *"A referência é a melodia que a sua voz segue para ganhar nota. Escolha um jeito de prepará-la:"*

- **Gerar automaticamente**, marcado como **Recomendado**: *"O app ouve a voz do vídeo e escreve as notas. Leva alguns minutos."* Sem o modelo de separação, o cartão explica o que falta e oferece **Instalar o modelo** (veja [Gerar automaticamente](#gerar-automaticamente-a-partir-do-vídeo));
- **Gravar cantando**: *"Você canta a melodia uma vez, junto com o vídeo."*;
- **Importar arquivo**: *"Se você já tem a melodia: MIDI (trilha da voz), UltraStar (.txt) ou JSON."*

Embaixo, **Cantar sem nota (treino)** abre o player mesmo assim.

Os arquivos aceitos:

- **MIDI** (`.mid` ou `.midi`): o formato mais comum de arquivos de música "por notas". Um MIDI costuma ter várias trilhas (bateria, baixo, voz…); você escolhe qual é a da voz.
- **JSON no formato `mon-melody v1`**: o formato próprio do Master Of Notes, uma lista de notas em texto.
- **UltraStar** (`.txt`): o formato de karaokê criado pela comunidade do UltraStar, com as notas e a letra da música. Veja [Arquivos UltraStar](#arquivos-ultrastar-txt).

**Use só arquivos que você tem o direito de usar.** O app não vem com referências de músicas e não baixa nenhum arquivo de referência, nem MIDI nem UltraStar.

## Importar

1. Na [Biblioteca](03-biblioteca.md), clique em **Referência** na música (ou, na tela da música, em **Preparar referência**).
2. Clique em **Importar arquivo** (ou em **Importar outra**, se a música já tem referência).
3. Escolha o arquivo `.mid`, `.midi`, `.json` ou `.txt` (UltraStar). Na janela de escolha, o filtro se chama **MIDI, JSON ou UltraStar (.txt)**.

![Tela da referência de uma música sem referência: o cartão Sem referência com "A referência é a melodia que a sua voz segue para ganhar nota. Escolha um jeito de prepará-la:" e os caminhos Gerar automaticamente (Recomendado), Gravar cantando e Importar arquivo, cada um com uma frase de explicação, e o botão Cantar sem nota (treino).](media/referencia-vazia.png)

### Escolher a trilha da voz (MIDI)

Se o MIDI tiver mais de uma trilha com notas, o app pergunta **Qual trilha é a voz?** e mostra o nome e o número de notas de cada uma. Escolha a da melodia cantada; ela costuma se chamar "Voz", "Vocal", "Melody" ou o nome do cantor. Trilhas sem nome aparecem como *Trilha 1*, *Trilha 2*…

![Janela "Qual trilha é a voz?" com as trilhas Bateria (412 notas), Baixo (236 notas), Voz (188 notas) e Trilha 4 (57 notas).](media/referencia-trilha.png)

*Nomes de trilha de exemplo.*

### Arquivos UltraStar (.txt)

O **UltraStar** é um formato de karaokê criado pela comunidade de fãs do jogo de mesmo nome. Um arquivo UltraStar é um texto (`.txt`) com as notas da melodia, a letra sílaba por sílaba e o andamento da música. Muita gente que faz karaokê já tem esses arquivos.

Ao importar um `.txt` UltraStar:

- as notas cantadas viram a referência, com a sílaba de cada uma;
- a letra também é guardada, como a letra da música, para a [pontuação pela letra](17-pontuacao-pela-letra.md);
- as **notas douradas** do UltraStar contam como notas normais (não há bônus);
- os trechos **livres** (freestyle) e **falados** (rap) ficam de fora, porque não têm uma altura certa para comparar: neles você não ganha nem perde pontos;
- arquivos antigos com acentos (de editores mais velhos) são lidos corretamente.

A referência entra **a conferir**, com o selo **UltraStar**.

**Dueto.** Se o arquivo for de dueto (duas vozes, P1 e P2), o app importa **só a parte do primeiro cantor** (incluindo os trechos que os dois cantam juntos) e mostra o aviso *"Arquivo de dueto: importamos a parte do primeiro cantor."*

**Alinhe depois de importar.** O arquivo UltraStar marca o tempo das notas em relação à **gravação original** da música, e não ao seu vídeo de karaokê. Se o vídeo tem uma introdução diferente, as notas ficam adiantadas ou atrasadas. Por isso, logo depois de importar, aparece abaixo do título da tela: *"Arquivos UltraStar costumam seguir o tempo da gravação original, não o deste vídeo. Use Alinhar automaticamente antes de validar."* Clique em **[Alinhar automaticamente](#alinhar-automaticamente)**: o app propõe o atraso das notas, e você confere sobre o vídeo antes de aplicar. O aviso some quando você usa Alinhar automaticamente (e também se sair da tela). Nas [músicas do YouTube](15-musicas-do-youtube.md), que não têm esse botão, o aviso termina com *"Ajuste o atraso das notas pelo vídeo antes de validar."*: alinhe à mão, como em [Alinhar com o vídeo](#alinhar-com-o-vídeo).

![Tela da referência logo depois de importar um UltraStar de dueto: abaixo do título, o aviso "Arquivos UltraStar costumam seguir o tempo da gravação original, não o deste vídeo. Use Alinhar automaticamente antes de validar."; os selos Referência a conferir e UltraStar; e os avisos "Arquivo de dueto: importamos a parte do primeiro cantor." e "Referência importada. Confira o alinhamento e valide."](media/referencia-ultrastar.png)

*Arquivo de exemplo, de autoria própria.*

Se o arquivo tiver um erro, a mensagem diz **em qual linha** ele está, por exemplo: *"Referência inválida: arquivo UltraStar, linha 12: altura: não é um número inteiro."* Abra o arquivo num editor de texto e confira essa linha. A lista de mensagens está em [Problemas e FAQ](13-problemas-e-faq.md#referência-melódica).

Ao importar, a referência entra como **Referência a conferir**: o app ainda não sabe se ela está alinhada com o seu vídeo.

## Gravar cantando

Sem o arquivo da melodia, dá para criar a referência **cantando**. A pessoa que grava canta a melodia junto com o vídeo, e o app anota cada nota: qual é, quando começa e quanto dura.

**A referência fica tão boa quanto quem cantou.** As notas gravadas viram o gabarito com que todo mundo vai ser comparado depois. Por isso:

- **Quem grava deve conhecer bem a melodia e cantar afinado.** Se errar uma nota na gravação, quem cantar certo depois perde ponto nessa nota.
- **Cante a melodia do cantor original**, sem enfeites nem improviso, e no tempo do vídeo.
- **Use fones de ouvido.** Sem fones, o microfone capta a música das caixas de som e o app pode anotar notas dos instrumentos.
- Prepare o [microfone](04-microfone.md) antes: dispositivo certo, calibração de ruído e latência.

**O app guarda só as notas, nunca a sua voz.** O som do microfone é analisado na hora e descartado, como no resto do app (veja [Privacidade](12-privacidade.md)).

### Passo a passo

1. Na tela da referência, clique em **Gravar cantando**.
2. Leia o painel **Gravar cantando** e clique em **Começar**.

   ![Painel "Gravar cantando" ao lado do vídeo: "Cante a melodia junto com o vídeo; o app grava só as notas, nunca a sua voz. Use fones de ouvido." e os botões Começar e Cancelar.](media/referencia-cantar.png)

3. Depois da contagem **3, 2, 1**, o vídeo toca do início. Enquanto o selo **Gravando notas** estiver aceso, cante a melodia. O medidor mostra que o microfone está ouvindo você.
4. Ao fim da música, a gravação para sozinha. Para terminar antes, clique em **Parar**.
5. O app mostra *"Salvando as notas…"* e volta para a tela da referência, com as notas desenhadas sobre o vídeo e os selos **Cantada** e **Referência a conferir**.

![Animação: gravar a referência cantando.](media/referencia-cantar.gif)

*Na animação: Começar, o vídeo toca com o selo Gravando notas e o medidor do microfone com Voz detectada; Parar; a tela volta com as notas sobre o vídeo, os selos Referência a conferir e Cantada e o aviso "Notas gravadas. Confira o alinhamento e valide." Notas e nível do microfone de exemplo.*

**Cancelar** descarta a gravação e não muda nada.

Se a música já tinha referência, o painel avisa: *"A referência atual fica no histórico; a nova nasce “a conferir”."* A referência anterior não é apagada, mas deixa de ser a usada nas apresentações.

Se o app detectar **menos de 3 notas** (microfone mudo, voz baixa demais, silêncio), nada é salvo: aparece o motivo e o botão **Gravar de novo**.

### Depois de gravar: revise e valide

Uma referência cantada entra **a conferir**, igual a um arquivo importado. Antes de valer ranking:

1. Dê play e confira as notas sobre o vídeo, como em [Alinhar com o vídeo](#alinhar-com-o-vídeo). Se as barras estiverem todas adiantadas ou atrasadas, ajuste o atraso das notas.
2. Se sobraram notas onde você não cantou (uma tosse, um barulho), [apague as notas desse trecho](#apagar-notas-de-um-trecho). Se as notas estiverem erradas (nota fora da melodia, trecho faltando), grave de novo: quando a referência ativa é cantada, o botão se chama **Gravar de novo**.
3. Quando estiver tudo certo, clique em **Validar alinhamento**. Veja [Validar](#validar).

## Gerar automaticamente (a partir do vídeo)

Se o vídeo tem a **voz do cantor**, o app pode criar a referência sozinho: ele **separa a voz da música** do vídeo e **anota as notas** que essa voz canta. Para isso, você precisa instalar antes um **modelo de separação** (veja abaixo).

### Quando funciona

- **Só em vídeos com a voz do cantor, em volume claro.** Num vídeo de karaokê só instrumental, não há voz para separar. Se o app não encontra uma voz clara (vídeo instrumental ou voz baixa demais na mixagem), não salva nada e avisa: *"Não encontramos uma voz clara neste vídeo: pode ser só instrumental ou a voz estar baixa demais. Use Gravar cantando ou importe um arquivo (MIDI ou UltraStar)."*
- **Quase nenhuma nota.** Se a voz é separada, mas rende menos de 3 notas, o app também não salva nada e avisa: *"Quase nenhuma nota foi encontrada na voz do vídeo. Use Gravar cantando ou importe um arquivo (MIDI ou UltraStar)."*
- **Voz fraca.** Se a voz existe, mas está fraca, o app gera a referência e, logo em seguida, mostra um aviso abaixo do título e dos botões da tela da referência. O aviso volta sempre que você abre a referência, até validá-la ou trocá-la por outra: *"A voz deste vídeo está fraca: a referência pode ter ficado incompleta. Revise as notas com atenção antes de validar."* Nesse caso, faltam notas com mais frequência.
- **A voz do vídeo vira o gabarito.** Se o cantor original enfeita, improvisa ou sai da melodia num trecho, a referência gerada copia isso.
- **Solos de instrumento podem virar notas.** Um solo com vibrato parecido com o da voz (sax, violino, gaita ou teclado imitando voz) pode ser confundido com o cantor, e as notas dele entram na referência, no começo ou no meio da música. Acordes, baixo, bateria e piano não passam. Ao revisar sobre o vídeo, confira os trechos sem canto: se houver notas onde ninguém canta, [apague as notas desse trecho](#apagar-notas-de-um-trecho).
- Coro, segunda voz ou muito efeito na voz também podem gerar notas erradas. Por isso a revisão no fim é obrigatória.

### Instalar o modelo de separação

O app **não vem com o modelo** e **não baixa nada sozinho**. O modelo é um arquivo `.onnx` feito por outros autores. Quem baixa é você, da fonte original:

Em **[Ajustes](10-ajustes-e-modo-tv.md#referência-automática) → Referência automática**, a instalação vem em quatro passos numerados:

1. **Leia a página do projeto (créditos e termos).** Hoje há um modelo aceito: **UVR-MDX-NET Voc_FT** (cerca de 64 MB), com a **Licença**. Em **Detalhes técnicos** ficam o nome do arquivo (`UVR-MDX-NET-Voc_FT.onnx`) e o SHA-256, uma espécie de impressão digital do arquivo. Clique em **Abrir página do projeto**: a página do projeto Ultimate Vocal Remover abre no navegador, com os créditos dos autores e os termos.
2. **Baixe o arquivo do modelo pelo navegador.** Se concordar com os termos, clique em **Baixar o arquivo do modelo**. O download acontece no seu navegador, direto do repositório de modelos do projeto. Espere terminar e não renomeie nem abra o arquivo.
3. **Aceite os termos.** Marque **Li e aceito os termos da fonte; o modelo é de terceiros e o uso é de minha responsabilidade.** Sem o aceite, o passo 4 avisa *"Marque o aceite no passo 3 para escolher o arquivo."*
4. **Escolha o arquivo baixado.** Clique em **Escolher arquivo baixado…** e escolha o arquivo. O app mostra *"Conferindo o arquivo…"* e verifica se ele é **exatamente** um dos modelos da lista. Se for, guarda uma cópia na pasta de dados do app, e a seção passa a mostrar *"<nome do modelo> · instalado em <data>"*. Um arquivo diferente (outro modelo, outra versão ou um download que veio corrompido) é **recusado**, com a explicação.

![Seção Referência automática em Ajustes, em quatro passos: 1. Leia a página do projeto (o modelo UVR-MDX-NET Voc_FT, 63,7 MB, a licença, Detalhes técnicos e Abrir página do projeto); 2. Baixe o arquivo do modelo pelo navegador (Baixar o arquivo do modelo e o aviso "O modelo é de terceiros…"); 3. Aceite os termos (a caixa "Li e aceito os termos da fonte…"); 4. Escolha o arquivo baixado (Escolher arquivo baixado…).](media/ajustes-modelo.png)

Para desinstalar o modelo, clique em **Remover** na mesma seção.

> **Modelo de terceiros: leia antes de baixar.** O modelo não é do Master Of Notes, e o app não o distribui. Ele é do projeto **Ultimate Vocal Remover (UVR)**. **Os autores não declararam uma licença para o modelo**: o código do UVR é aberto (licença MIT) e os autores pedem crédito, mas não há uma permissão clara para usar o arquivo do modelo, e não se sabe se o uso comercial é permitido. A decisão de baixar e usar o modelo é sua, sob os termos da fonte e sob a sua responsabilidade.

O modelo fica no seu computador. O app nunca envia o modelo nem o áudio para lugar nenhum.

### Passo a passo

1. Na tela da referência, clique em **Gerar automaticamente**. Sem o modelo instalado, o painel explica ali mesmo: *"Para gerar, o app precisa de um modelo de separação de voz (63,7 MB, uma vez só)."* O botão **Instalar o modelo** leva a **Ajustes → Referência automática**.
2. No painel **Gerar automaticamente**, clique em **Começar**.
3. O app trabalha em 4 etapas, com uma barra de progresso: **Etapa 1 de 4: Extraindo áudio**, **Etapa 2 de 4: Separando a voz** (com a porcentagem), **Etapa 3 de 4: Transcrevendo** e **Etapa 4 de 4: Salvando**.
4. Isso leva **cerca de 2,5 minutos para uma música de 4 minutos** num processador de notebook recente, e mais em computadores mais lentos ou ocupados com outros programas. Durante a separação, o app usa bastante memória: até cerca de 1,4 GB numa música comum e até cerca de 1,5 GB numa música muito longa (perto de 10 minutos). **Fique nesta tela**: o próprio painel avisa *"Fique nesta tela até terminar: se sair, a geração será cancelada."*
5. **Cancelar** interrompe o trabalho e não salva nada (*"Geração cancelada."*). Fechar o app também cancela.
6. No fim, a tela mostra as notas sobre o vídeo, com os selos **Extraída** e **Referência a conferir**, e o aviso *"Referência gerada em m:ss. Pode ter erros: confira sobre o vídeo e valide."*

![Animação: gerar a referência automaticamente.](media/referencia-gerar.gif)

*Na animação: o painel Gerar automaticamente com o aviso para ficar na tela; Começar; as etapas Extraindo áudio, Separando a voz, Transcrevendo e Salvando com a barra de progresso; no fim, as notas sobre o vídeo, os selos Referência a conferir e Extraída e o aviso "Referência gerada em…" Animação encurtada, com notas de exemplo: a geração real leva alguns minutos, e o aviso final mostra o tempo de verdade.*

Se a música já tinha referência, o painel avisa: *"A referência atual vai para o histórico; a nova nasce “a conferir”."* A anterior fica guardada e deixa de ser usada nas apresentações, como em Gravar cantando.

Se o app não encontra uma voz clara, o painel mostra o motivo, e nada é salvo:

![Painel Gerar automaticamente com a mensagem "Não encontramos uma voz clara neste vídeo: pode ser só instrumental ou a voz estar baixa demais. Use Gravar cantando ou importe um arquivo (MIDI ou UltraStar)." e os botões Tentar de novo e Cancelar.](media/referencia-sem-voz.png)

### Revise antes de validar

**A referência gerada pode ter erros**: notas que faltam, notas a mais (de um coro ou de um instrumento que passou junto com a voz) ou notas na altura errada. Ela **nunca é validada sozinha**. Se o app avisou que a voz estava fraca (*"A voz deste vídeo está fraca: a referência pode ter ficado incompleta. Revise as notas com atenção antes de validar."*), confira com atenção redobrada.

1. Dê play e acompanhe as notas sobre o vídeo do começo ao fim, como em [Alinhar com o vídeo](#alinhar-com-o-vídeo).
2. Se as notas acompanham a voz, clique em **Validar alinhamento**.
3. Se houver notas onde ninguém canta (um solo, uma fala, um efeito), [apague as notas desse trecho](#apagar-notas-de-um-trecho) e valide.
4. Se os erros estão no canto (notas faltando ou na altura errada), prefira outro caminho: o app não corrige uma nota de cada vez. Use **Gravar cantando** ou importe um arquivo (MIDI ou UltraStar).

O áudio do vídeo é analisado na memória e descartado. Ficam guardadas só as notas e a [voz guia](18-voz-guia.md) (a voz do cantor separada, cerca de 3 MB).

### Apagar notas de um trecho

Use quando a referência tem notas num trecho em que ninguém canta: um [solo de instrumento](#quando-funciona) que a separação confundiu com a voz, uma fala, um efeito ou um eco. Vale para qualquer referência (gerada, cantada ou importada). O app não corrige uma nota de cada vez: ele apaga todas as notas do trecho que você marca no vídeo.

1. Na tela da referência, toque o vídeo e pause um pouco antes do trecho. Em **Apagar notas de um trecho**, clique em **Marcar início**.
2. Avance até o fim do trecho e clique em **Marcar fim**. Ao lado aparece o trecho marcado (*"Início 0:12 · fim 0:15"*), e ele fica destacado sobre as notas do vídeo. Para corrigir, marque de novo.
3. Clique em **Apagar notas deste trecho**. A janela diz quantas notas saem, por exemplo *"Apagar 4 notas entre 0:12 e 0:15?"*, e lembra que o atraso das notas, a letra e a voz guia não mudam. Clique em **Apagar**.
4. As notas somem da prévia na hora, mas ainda não estão salvas: *"4 notas apagadas, ainda não salvas. Sobram 25."* Repita para outros trechos, se precisar. **Desfazer** devolve o último trecho apagado; clicando de novo, o anterior.
5. Clique em **Salvar notas** (*"Notas salvas. Confira e valide de novo."*). A referência volta a ficar **a conferir**. Ou pule este passo: **Validar alinhamento** salva as notas e valida de uma vez.

<!-- conferir após first-night: as setas no vídeo (T-022-40, d26eb8a) -->
**Só pelo teclado:** chegue ao vídeo com Tab. Com ele selecionado, Espaço toca e pausa, e ← e → voltam e avançam 5 segundos. Depois, siga com Tab até **Marcar início** e **Marcar fim** (passando pelos controles da voz guia, se houver); Shift+Tab volta ao vídeo. O leitor de tela lê o trecho marcado (*"Início 0:10 · fim 0:15"*). As notas sobre o vídeo são um desenho que ele não lê: quantas notas saem aparece no título da janela (*"Apagar 4 notas entre 0:10 e 0:15?"*). A janela abre com **Cancelar** selecionado: Enter ou Esc cancelam; para apagar, Tab até **Apagar** e Enter.

![Prévia da referência pausada em 0:14, num trecho instrumental: o trecho de 0:12 a 0:15 aparece destacado sobre as notas, com quatro notas falsas dentro dele. Abaixo, o painel Apagar notas de um trecho, com Marcar início, Marcar fim, "Início 0:12 · fim 0:15" e o botão Apagar notas deste trecho.](media/referencia-trecho-marcar.png)

![Janela "Apagar 4 notas entre 0:12 e 0:15?" com o texto "Dá para desfazer até salvar. O atraso das notas, a letra e a voz guia não mudam." e os botões Cancelar e Apagar.](media/referencia-trecho-apagar.png)

![Aviso "4 notas apagadas, ainda não salvas. Sobram 25." com os botões Salvar notas e Desfazer.](media/referencia-trecho-salvar.png)

*Notas de exemplo, na música de teste do projeto.*

Bom saber:

- Entra no trecho a nota cujo meio fica entre o início e o fim, do jeito que ela aparece sobre o vídeo (com o atraso das notas atual). Se o trecho não tem nenhuma nota, o botão fica desativado e aparece *"Nenhuma nota neste trecho."*
- A referência precisa de pelo menos 3 notas. Se sobrarem menos, **Salvar notas** e **Validar alinhamento** ficam desativados: *"A referência precisa de pelo menos 3 notas: desfaça para poder salvar."*
- Enquanto as notas apagadas não forem salvas, elas voltam se você sair da tela, clicar em **Salvar atraso** ou aplicar um atraso proposto. Salve as notas primeiro, ou ajuste o atraso e valide: **Validar alinhamento** salva os dois.
- Notas salvas não voltam com **Desfazer**. Se apagou demais, prepare a referência de novo.

## Alinhar com o vídeo

O MIDI e o vídeo raramente começam no mesmo instante. Às vezes o vídeo tem uma introdução mais longa, por exemplo. Por isso, confira o alinhamento:

1. Na tela da referência, dê play no vídeo. As **notas da referência aparecem desenhadas por cima do vídeo**: cada barra é uma nota (mais alta na tela = nota mais aguda), e a linha branca vertical marca o instante atual. A nota que está tocando agora, a que cruza a linha, fica **amarela**.
2. Compare com a voz do vídeo (ou com a letra destacada). Se as barras chegam **antes** da voz, aumente o atraso. Se chegam **depois**, diminua.
3. Ajuste com o controle **Atraso das notas** (até ±10 segundos) ou com os botões **−100 ms**, **−10 ms**, **+10 ms** e **+100 ms**. *Positivo atrasa as notas; negativo adianta.* Pelo teclado, com o controle selecionado, ← e → mudam 10 ms.
4. Clique em **Salvar atraso** (*"Atraso salvo. Confira e valide de novo."*). Para voltar ao valor salvo, use **Desfazer**. Se as notas já estão certas, dá para pular este passo: **Validar alinhamento** salva o atraso e valida num clique só (veja [Validar](#validar)).

![Animação: ajustar o atraso das notas.](media/referencia-alinhar.gif)

*Na animação: o vídeo tocando com as notas da referência por cima; três cliques em +100 ms alinham as barras com a música e depois Salvar atraso.*

Pelo teclado, chegue ao vídeo com Tab: Espaço toca e pausa. As notas desenhadas sobre o vídeo não são lidas pelo leitor de tela: **sem enxergar a tela**, use [Alinhar automaticamente](#alinhar-automaticamente) e, se puder, peça a alguém que confira antes de validar. As [músicas do YouTube](15-musicas-do-youtube.md) já vêm alinhadas ao vídeo.

Para ouvir o cantor original enquanto confere, use o controle **[Voz guia](18-voz-guia.md#ouvir-ao-conferir-a-referência)**. Ele ajuda muito num vídeo de karaokê, que não tem a voz.

Salvar um novo atraso das notas volta a referência para **a conferir** (*"Positivo atrasa as notas; negativo adianta. Salvar volta a referência para “a conferir”."*), porque o alinhamento mudou e precisa ser conferido de novo.

Numa referência **UltraStar**, a [letra](17-pontuacao-pela-letra.md#a-letra-da-música) que veio no arquivo se move junto com o atraso das notas e também volta a ser **Experimental**: valide de novo as duas. Uma letra de outra fonte (LRCLIB, colada…) não se move.

### Alinhar automaticamente

Em vez de procurar o atraso à mão, clique em **Alinhar automaticamente**, no cartão do atraso das notas. O app extrai o áudio do vídeo (*"Extraindo áudio do vídeo…"*), compara as notas da referência com a música (*"Calculando o alinhamento…"*) e **propõe** um atraso, por exemplo: *"Proposta: +1200 ms (confiança 92%). A prévia já usa esse valor."* Funciona com qualquer referência (MIDI, JSON, Cantada ou Extraída) e não precisa do modelo de separação.

O app só propõe: **nada é salvo sozinho**. Dê play e confira a prévia sobre o vídeo:

- se estiver certa, clique em **Aplicar** para salvar o atraso proposto (*"Atraso aplicado. Confira e valide de novo."*);
- se não estiver, clique em **Descartar** para voltar ao atraso anterior, e ajuste à mão.

![Tela da referência com as notas sobre o vídeo e, no cartão do atraso das notas, "Proposta: +40 ms (confiança 92%). A prévia já usa esse valor." com os botões Aplicar e Descartar.](media/referencia-alinhar-auto.png)

*Proposta e confiança de exemplo.*

Se o atraso atual já estiver certo, o app só avisa: *"O alinhamento atual já confere (confiança Y%)."*

**Quando não dá para alinhar.** O alinhamento automático compara as notas com a **melodia** da música. Se o áudio do vídeo não tem a melodia (um karaokê ou um instrumental), a confiança fica baixa e o app **não propõe nada**: não há prévia nem **Aplicar**, e o atraso atual continua o mesmo. Aparece *"Não foi possível alinhar com segurança: o áudio desta música não tem a melodia (instrumental ou karaokê). Ajuste pelo vídeo."* Nesse caso, alinhe à mão, como em [Alinhar com o vídeo](#alinhar-com-o-vídeo).

**Músicas do YouTube.** Nelas, o botão **Alinhar automaticamente** não aparece; no lugar dele, a tela diz *"Músicas do YouTube já vêm alinhadas ao vídeo. Para um ajuste fino, use o atraso das notas."* O arquivo baixado fica só com o instrumental, e as notas criadas no preparo já vêm no tempo do vídeo. Se precisar de um ajuste fino, use o controle **Atraso das notas** e os botões de ajuste, e clique em **Salvar atraso**.

## Validar

Quando as notas acompanharem a voz do vídeo, clique em **Validar alinhamento**. A referência passa a **Referência validada** e as apresentações dessa música **valem ranking** (desde que o [teste de vazamento](04-microfone.md#teste-de-vazamento) esteja aprovado): *"Referência validada: as apresentações valem ranking."*

Se você mexeu no atraso ou [apagou notas](#apagar-notas-de-um-trecho) e ainda não salvou, **Validar alinhamento** salva e valida de uma vez, e a mensagem diz o que salvou: *"Atraso salvo e referência validada…"*, *"Notas salvas e referência validada…"* ou *"Atraso e notas salvos e referência validada: as apresentações valem ranking."*

![Referência validada: selos Referência validada, JSON e 25 notas, e o aviso "Referência validada: as apresentações valem ranking."](media/referencia-validar.png)

Se a referência estiver errada (trilha errada, música diferente), clique em **Marcar inválida** (*"Marcar inválida: a música volta a não ter nota até você preparar outra referência."*). Aparece *"Referência marcada como inválida."* Até lá, você canta, mas não ganha nota. Prepare outra com **Importar outra**, [gravando cantando](#gravar-cantando) ou [gerando automaticamente](#gerar-automaticamente-a-partir-do-vídeo).

## A conferir x validada

| Pergunta | A conferir | Validada |
|---|---|---|
| Dá para cantar? | Sim | Sim |
| Mostra pontuação? | Sim | Sim |
| Vale ranking? | **Não** (treino) | **Sim** |
| Aparece em Festa, Duelo e Desafio? | Não | Sim |

Importar outra referência (ou gravar cantando, ou gerar automaticamente) cria uma referência nova. Salvar um novo atraso das notas ou salvar notas apagadas cria uma nova **revisão** dela (o número não aparece na tela). A referência anterior fica guardada no histórico. Notas feitas com uma referência ou revisão antiga ficam no histórico como **Versão anterior** e não se misturam com o ranking atual. Veja [Ranking e histórico](09-ranking-e-historico.md#versão-anterior).

---

[← Microfone](04-microfone.md) · [Índice](README.md) · [Próximo: Cantar →](06-cantar.md)
