# Changelog

Formato: [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/); versionamento: SemVer.

## [Unreleased]

### Alterado
- **Pontuação, versão 6 do cálculo.**
  - O app agora perdoa o pequeno atraso entre o vídeo e o microfone que ele mesmo causa: até 40 ms (milésimos de segundo), igual na música inteira. Antes, esse atraso podia tirar pontos de quem cantou no tempo, sobretudo em músicas com notas curtas. Como o app não distingue esse atraso de um atraso seu, quem canta sempre um pouco atrasado também ganha um pouco: entrando uns 150 ms atrasado, uns 6 a 7 pontos.
  - **Errar a nota continua custando o mesmo.** Atrasar uma nota e adiantar outra também.
  - Cantando do mesmo jeito, a nota agora varia no máximo 1,3 ponto de uma apresentação para outra por causa da sincronia (antes, de 4 a 7).
  - A **voz soprosa** (com muito ar) não é mais lida uma oitava abaixo, e o painel mostra a nota na oitava certa.
  - A sincronia entre o vídeo e o microfone ficou mais precisa: o app passa a acompanhar várias medições durante a música, em vez de confiar na primeira.
  - Cliques de teclado não contam mais como voz. Antes, eles podiam acender o aviso de vazamento e reprovar o teste de vazamento sem motivo.
  - **Cantar a música inteira em outro tom** custa só na afinação: o app mede o ritmo e a sustentação no seu tom. Meio tom acima ou abaixo, cantando bem, fica perto de 50 no Normal (antes, cerca de 30). Errar notas soltas continua custando ritmo e sustentação.
  - A nota final pode sair um pouco acima da parcial mostrada durante a música: o perdão do atraso e o ajuste ao seu tom são calculados no fim.
- **As notas antigas ficam guardadas.**
  - Nenhuma nota é recalculada ou apagada. As notas antigas ficam no histórico da música (**Suas apresentações**) com o selo **Versão anterior**.
  - Elas saem do ranking atual: **o ranking de cada música recomeça** com as notas feitas a partir desta versão.
  - Uma partida ou noite de fila começada antes de atualizar e continuada depois mistura notas das duas versões no placar. Um Duelo em que cada lado cantou numa versão fica sem vencedor.

### Melhorado
- Na revisão da referência, dá para **apagar as notas de um trecho** marcado no vídeo (um solo de instrumento, uma fala ou um efeito que a separação confundiu com a voz), com desfazer antes de salvar; ao validar, o aviso diz o que foi salvo (atraso, notas ou os dois).
- O rastro da voz na tela **não pisca mais uma oitava acima ou abaixo** quando o app erra a oitava por um instante; uma troca de oitava de verdade aparece um instante depois. A pontuação não muda.
- O resultado sai **mais rápido no fim da música**, com a mesma nota de antes.
- **Telas mais claras para quem começa:**
  - a referência melódica vazia oferece **Gerar automaticamente** (recomendado), **Gravar cantando** e **Importar arquivo**, e toda referência nova aparece como **Referência a conferir**;
  - o ajuste do alinhamento das notas passa a se chamar **atraso das notas**, e validar a referência é um clique só;
  - a tela inicial mostra a preparação em três passos (biblioteca, uma música com referência, microfone), e os testes do microfone dizem o que falta quando ainda não há música ou referência;
  - antes de cantar, a tela diz quando a apresentação não vai valer nota; **Sair** (ou Esc) no meio da música pergunta antes de descartar a apresentação;
  - apagar a voz guia pede confirmação;
  - a instalação do modelo de separação ficou em passos, com os detalhes técnicos recolhidos;
  - os botões da barra da Tela da TV dizem o que acontece com a nota ("Terminar e ver a nota", "Pular (sem nota)", "Sair (sem nota)");
  - a tela **Microfone** ficou em quatro tarefas numeradas, na ordem certa: microfone e nível, calibração, teste de vazamento (obrigatório para o ranking) e, só se a nota parecer atrasada, a latência;
  - **Adicionar do YouTube** aparece sempre na Biblioteca; sem a pasta escolhida, a janela explica por que ela é necessária e oferece escolhê-la;
  - o botão **Editar** do cartão da música virou **Detalhes**, que abre a tela da música (onde também se corrige título e artista);
  - a tela **Jogar** mostra também a **Fila** e diz, em cada modo, quando usar;
  - o Resultado explica cada medida numa linha (afinação, ritmo, sustentação, cobertura), e numa música sem nota não mostra mais **Ver ranking**;
  - o player mostra os atalhos de teclado antes de começar, e os botões dizem a tecla (**Pausar (Espaço)**);
  - os **Ajustes** ganharam um índice no alto, que leva direto a cada seção;
  - o aviso de versão nova traz o botão **Ver atualização**;
  - nas músicas do YouTube, a tela da referência explica por que não há **Alinhar automaticamente**;
  - em janela baixa ou com zoom grande, a letra não cobre mais as notas no player, e os botões da preparação na tela inicial não ficam espremidos.
- **Acessibilidade:** correções de foco, rótulos e ordem de navegação pelo teclado nas telas novas. Com a Tela da TV aberta, ao navegar pelo teclado, um atalho no começo de cada tela leva direto à barra de controle da TV, e a contagem para a próxima música é anunciada uma vez só, sem repetir cada segundo.
- **Voz guia de clipe:** nas músicas do YouTube de karaokê preparadas com o clipe oficial, ajustar à mão o **atraso das notas** agora leva a voz guia junto. Antes, ela ficava fora do tempo das notas.

### Celular (pedidos pela fila)
- O celular mostra no alto onde a pessoa está na fila ("É a sua vez", "a sua música é a próxima", "faltam N músicas antes"), e os pedidos dela vêm marcados com (você).
- A resposta a um pedido aparece num aviso com a posição na fila ("Pronto! <nome> entrou na fila, na 4ª posição.").
- Sem conexão com o computador, a página diz o que conferir (mesmo Wi-Fi, app aberto), mostra de quanto tempo atrás é a fila na tela e desativa o formulário até voltar.
- Os pedidos não ficam mais travados quando o computador dorme ou some da rede: desistem em 10 segundos.
- A página explica onde achar o QR code (tela Fila do computador ou a TV, entre as músicas) e que basta escanear de novo se foi fechada ou se o código mudou.
- As janelas da página têm um botão ✕ "Fechar". Esc num campo de busca preenchido também fecha a janela, e o teclado do celular fecha depois de uma busca.
- O selo "Na fila de preparo" passou a se chamar "Esperando o preparo".
- Um pedido que falhou avisa que só se resolve no computador ("Peça a quem está no computador.").

### Segurança
- **A janela da TV ficou com menos poderes:**
  - ela só alcança os comandos de que precisa para tocar, mostrar e salvar a apresentação;
  - ela não consegue mais apagar vozes guia, reler a biblioteca nem mudar outros ajustes, além do volume do vídeo e do painel de feedback.

### Corrigido
- **Mensagens de erro mais claras:** falhas do microfone, da separação de voz, de arquivos e de disco agora dizem o que aconteceu e o que fazer, sem texto técnico (o detalhe vai para o registro técnico). O mesmo vale quando o vídeo não começa a tocar, quando a janela de escolher arquivo ou o navegador não abrem, e nos erros sem explicação própria ("Algo deu errado. Tente de novo; se continuar, feche e abra o app.").
- **As telas falam a mesma língua:** "apresentação" para uma vez que alguém canta, "Medidas do treino" para o que se mede sem nota, "medição da latência" e "atraso das notas" em todas as telas, e as contagens no singular certo ("média de 1 rodada").
- **Disco cheio** agora é avisado como "O disco está cheio. Libere espaço e tente de novo.", inclusive nos downloads do YouTube, e nada fica gravado pela metade.
- **Arquivo de dados danificado:** o app abre e explica como restaurar a cópia de segurança, sem apagar nada. Um ajuste ilegível volta ao padrão, em vez de travar todas as telas.
- **Disco externo desconectado:** as músicas dele não são mais marcadas como "Formato incompatível", e o player diz que o arquivo não foi encontrado e pede para conectar o disco. Basta conectar o disco de novo: em alguns segundos o app percebe e atualiza a biblioteca sozinho, inclusive com as músicas copiadas para ele enquanto estava fora.
- **Duas cópias do app abertas:** abrir o app de novo com ele já aberto apagava os arquivos temporários de uma música do YouTube em preparo e começava o mesmo preparo duas vezes. Agora a segunda abertura só traz a janela que já está aberta para a frente.
- **Computador ocupado:** quando o Windows perde pedacinhos do som do microfone (com o computador muito carregado, por exemplo), o tempo da voz não escorrega mais em relação ao vídeo, nem por um instante. Os trechos perdidos contam como áudio faltando, não como silêncio.
- O registro técnico (log) não é mais apagado a cada 40 KB: agora guarda bem mais histórico (até cerca de 4 MB), o que ajuda a investigar um problema.
- **Música do YouTube retomada depois de fechar o app:** fechar o app no fim do preparo podia, ao abrir de novo, trocar a referência boa por uma ruim ou terminar com "Este vídeo é de karaokê (sem voz)". Agora a referência é mantida.
- **Biblioteca em outro disco:** adicionar uma música do YouTube travava a fila, a biblioteca e o celular enquanto o vídeo era copiado. Agora a cópia acontece sem travar o app.
- **Tentar de novo** numa música do YouTube cuja voz deu poucas notas terminava com um motivo errado ("Este vídeo é de karaokê (sem voz)"). Agora o app explica o que houve e pede o clipe oficial, sem separar a voz de novo.
- **Festa:** duas médias iguais na tela (por exemplo, "85,0" e "85,0") agora empatam, e o desempate vai para o total, como no Duelo e no placar da noite. Antes, uma diferença invisível nas casas decimais decidia a posição.
- **Download do YouTube que cai ou trava:** antes pedia para atualizar o yt-dlp, o que não resolvia. Agora diz: "A conexão com o YouTube caiu ou ficou lenta demais durante o download. Verifique a internet e tente de novo."
- **Remover** as ferramentas do YouTube ou o modelo de fala agora apaga também as sobras de instalações interrompidas. Antes, até cerca de 140 MB (ferramentas) e 230 MB (modelo) ficavam no disco.

### Aviso
- **O ranking de cada música recomeça nesta versão.** As notas antigas continuam no histórico, com o selo **Versão anterior** (veja *Alterado*).

## [0.4.0] - 2026-12-06

### Adicionado
- **Voz guia:** dá para ouvir a voz do cantor original por cima do vídeo, com volume ajustável.
  - Na tela da referência, para ver onde o cantor entra (ótimo em vídeos de karaokê).
  - No player, para não se perder no tom. Ela começa em 0 em cada música, e a tecla **G** liga e desliga. **Com a voz guia ligada, a apresentação vira treino**, e no modo letra a letra não é analisada.
  - O app guarda a voz guia sempre que separa a voz de uma música (preparo do YouTube, **Gerar automaticamente**, **Gerar da voz**). Para as músicas que você já tinha, use **Preparar voz guia**, na página da música. Cada uma ocupa cerca de 3 MB. Dá para apagar a de uma música na página dela, e **Ajustes** mostra o total e apaga todas.
- **Tela da TV:** com o notebook ligado numa TV como tela estendida (**Windows + P → Estender**), a TV mostra o jogo (vídeo, notas, letra, placar, a fila e o QR code do celular) e o notebook vira o controle, livre para montar a fila e navegar. Abra com **Abrir na TV**, em **Ajustes → Tela da TV** ou na **Fila**. Na fila, cada música começa sozinha na TV depois de uma contagem de 10 segundos.
- O player ganhou a **faixa das notas** e a **linha da letra** sobre o vídeo.

### Alterado
- **Esta versão atualiza o banco de dados do app.** Antes, ele guarda uma cópia de segurança (`masterofnotes.db.bak-v5`). Depois de atualizar, versões anteriores não abrem mais o banco.
- O ajuste **Modo TV**, que só aumenta textos e botões, agora se chama **Texto grande**, para não confundir com a nova Tela da TV.
- Se o som passar a sair pela TV (HDMI), refaça o teste de latência: as TVs costumam atrasar o som.

### Privacidade
- A **voz da música** (a voz guia) agora fica guardada no seu computador, em `%APPDATA%\com.masterofnotes.karaoke\guides\`. Ela é tirada de um arquivo que você já tem e não sai do computador. **O som do microfone continua nunca sendo gravado.**
- **Preparar voz guia** numa música do YouTube baixa o vídeo de novo (e apaga o download no fim).

### Corrigido
- Músicas do YouTube não baixavam quando o nome do usuário do Windows tem acento (por exemplo, `C:\Users\João`): o download terminava com "Não foi possível falar com o YouTube".

## [0.3.0] - 2026-12-05

### Adicionado
- **Pontuação pela letra (opcional):** além da afinação, o app pode conferir se você cantou **as palavras certas**. Cantar "lalalá" na nota certa deixa de pontuar. Há dois modos, em **Ajustes → Pontuação da letra**:
  - **Afinação só vale com a letra certa:** cada nota vale os pontos da afinação vezes o quanto da letra daquela linha você cantou;
  - **Nota combinada:** 70% afinação + 30% letra.
- **Letra da música:** a página de cada música ganhou a seção **Letra**, com várias formas de conseguir uma letra:
  - **Buscar letra**, no LRCLIB, um banco de letras gratuito na internet (só com o seu aceite);
  - **Legendas do YouTube**, nas músicas baixadas de lá (só no idioma original do vídeo, português ou inglês, nunca uma tradução);
  - **Gerar da voz**, nas músicas da biblioteca, que reconhece a letra na voz da própria música (nas músicas do YouTube, a fila faz isso no preparo);
  - **Colar letra** / **Editar**;
  - importar um arquivo **UltraStar**, que agora traz também a letra.

  O app acerta o tempo das linhas sozinho e deduz o idioma (português, inglês ou espanhol) pelo texto, para o reconhecedor ouvir no idioma certo. Numa referência UltraStar, mudar o offset leva a letra junto. Você pode **adiantar** ou **atrasar** a letra, **validar** e voltar a uma versão anterior.
- **Modelo de reconhecimento de fala** (Whisper base, licença MIT, cerca de 222 MB): o app baixa o modelo em **Ajustes**, com o seu aceite, e confere cada arquivo antes de usar. O reconhecimento roda no seu computador, sem internet, em português e inglês.
- No fim de uma música no modo letra, a tela **Analisando a letra…** confere as palavras. O **Resultado** mostra como a nota foi feita e o cartão **Letra: X de Y palavras**, linha por linha, com o que o app ouviu e o que faltou.
- O **Ranking** ganhou o seletor **Pontuação** (**Só afinação**, **Afinação com letra**, **Combinada**): cada modo tem o seu ranking.
- A fila consegue sozinha a letra das músicas do YouTube que ainda não têm: busca no LRCLIB (com **Buscar letras na internet** ligado) e, se não achar, reconhece a letra na voz da própria música (com o modelo de fala instalado). Se alguém estiver cantando no modo letra, esse reconhecimento é pulado, e a música fica pronta na hora.

### Melhorado
- Para valer ranking no modo letra, a letra precisa estar **validada**. Uma letra que você validou **nunca é trocada** por uma busca automática.
- O modo letra exige o **teste de vazamento** aprovado, para que a voz do cantor original vazando pelas caixas não conte como se você tivesse cantado.
- Se faltar algo (letra, modelo ou teste de vazamento), a música vale só pela afinação, e o player explica o motivo. Se a análise da letra falhar, a apresentação é gravada só com a nota da afinação. O mesmo vale com **Pular análise da letra**, para quem não quer esperar.

### Alterado
- **Esta versão atualiza o banco de dados do app.** Antes, ele guarda uma cópia de segurança (`masterofnotes.db.bak-v4`). Depois de atualizar, versões anteriores não abrem mais o banco.
- O app passa a usar a internet também para buscar letras no LRCLIB (só com **Buscar letras na internet** ligado, que vem desligado) e para baixar o modelo de fala (quando você clica em **Instalar modelo de fala**). Na busca de letra, **só o título, o artista e a duração** da música saem do computador.

### Corrigido
- **Alinhar automaticamente** não aplica mais um deslocamento errado em músicas sem a voz do cantor. Quando o áudio não tem a melodia (karaokê ou instrumental), o app não propõe nada e mantém o offset atual. Nas músicas do YouTube o botão não aparece, porque as notas já vêm no tempo do vídeo.

### Privacidade
- No modo letra, a sua voz fica **só na memória** do computador até o fim da música, para o app reconhecer as palavras, e depois é descartada. Ela **nunca vai para o disco**. Ficam gravados só a nota e o texto reconhecido perto das linhas da letra; trechos ouvidos longe de qualquer linha da letra não são guardados.

### Aviso
- As letras são obras de terceiros. O app não vem com nenhuma: elas ficam só no seu computador, e o uso é responsabilidade sua.

### Problemas conhecidos
- O reconhecimento de fala erra mais com voz rouca ou gritada, sotaque forte e trechos muito rápidos, e só funciona em português e inglês.
- O LRCLIB é um serviço comunitário, sem garantia de funcionamento. Quando ele está fora do ar, as letras já guardadas continuam valendo, e você pode colar a letra ou usar as outras fontes.

## [0.2.0] - 2026-12-05

### Adicionado
- **Músicas do YouTube:** na Biblioteca, **Adicionar do YouTube** busca pelo nome ou aceita um link colado, e o app baixa o vídeo para a sua pasta de músicas (subpasta `YouTube`). Depois de baixada, a música funciona como qualquer outra: toca sem internet, tem ranking e histórico.
  - **Vídeo com a voz do cantor:** o app tira a voz (o vídeo vira karaokê) e usa essa voz para criar a referência das notas.
  - **Vídeo de karaokê:** você escolhe o videoclipe oficial da música, e o app cria a referência a partir dele. Só o áudio do clipe é baixado, e ele é apagado depois.
  - É preciso instalar o modelo de separação antes; sem ele, a música é baixada, mas fica sem referência (toca só como treino).
- **Ferramentas do YouTube (yt-dlp e ffmpeg),** instaladas pelo próprio app em **Ajustes → YouTube**, só depois do seu aceite. **Atualizar yt-dlp** resolve quando o YouTube muda e os downloads param de funcionar.
- **Fila de karaokê** (novo item **Fila** no menu): cada pessoa pede a sua música, da biblioteca ou do YouTube, e o app prepara as próximas enquanto alguém canta. Depois do Resultado, **Voltar para a fila** conta 10 segundos até a próxima música (dá para cancelar). O **Placar da noite** mostra a melhor nota de cada pessoa; ao **Encerrar a noite**, ele fica no Histórico.
- **Pedir músicas pelo celular:** no cartão **Celular** (na Fila ou em Ajustes), **Ligar acesso pelo celular** mostra um QR code. Quem está no mesmo Wi-Fi vê a fila e pede músicas pelo navegador do celular, sem instalar nada. O celular não pode remover, reordenar nem tocar músicas.
- A página de uma música baixada do YouTube mostra o link de origem e o do clipe usado na referência; os links abrem no navegador.

### Melhorado
- O placar da noite conta todas as notas da noite, inclusive as de treino, mas o **ranking oficial das músicas não muda**: só conta com a referência validada.
- Uma referência que você **validou nunca é substituída** pelo preparo automático.
- O clipe oficial só pode ser trocado enquanto a música espera, precisa do clipe ou ficou sem referência; uma música pronta mantém a referência dela.
- Vídeos com mais de 20 minutos, transmissões ao vivo e estreias são recusados com uma explicação. Transmissões ao vivo também não aparecem na busca.
- Nomes de quem canta com caracteres invisíveis são recusados, e **Érica** e **ÉRICA** contam como a mesma pessoa no placar. Música pulada não conta no placar da noite.
- O preparo de músicas em segundo plano foi ajustado para atrapalhar o mínimo possível o microfone de quem está cantando (a captura do microfone ganhou prioridade no Windows).

### Alterado
- **Esta versão atualiza o banco de dados do app.** Antes, ele guarda uma cópia de segurança (`masterofnotes.db.bak-v3`). Depois de atualizar, versões anteriores não abrem mais o banco.
- O app passa a usar a internet também quando você busca ou baixa músicas do YouTube e quando instala ou atualiza as ferramentas. Sem internet, tudo que já está no computador continua funcionando.

### Segurança
- O acesso pelo celular vem **desligado**, só funciona dentro da rede local e exige o código do QR, que muda a cada vez e pode ser trocado em **Gerar novo código**. O servidor do celular aguenta pedidos malformados e limita abusos (pedidos e buscas por minuto).
- As ferramentas do YouTube são baixadas só dos sites oficiais, e cada arquivo é conferido antes de ser usado.
- Na primeira vez que você ligar o acesso pelo celular, o Windows **pode pedir** aprovação de administrador no firewall: libere só em redes privadas.

### Aviso
- **Os Termos de Serviço do YouTube proíbem baixar vídeos sem permissão,** e baixar pode violar direitos autorais. O app avisa e pede o seu aceite antes de instalar as ferramentas; a responsabilidade por cada uso é sua.

### Problemas conhecidos
- Em computadores com 4 núcleos de processador ou menos, preparar uma música do YouTube pode levar mais tempo que a própria música. Ponha os pedidos com antecedência.
- Músicas baixadas do YouTube ficam sem duração na Biblioteca até a primeira vez que tocam.
- O encaixe entre um karaokê e o clipe oficial ainda não foi testado com um par real. Se ele falhar, a música fica sem referência, com uma mensagem: escolha outro clipe ou use Gravar cantando.

## [0.1.7] - 2026-11-23

### Melhorado
- O aviso de **voz fraca** de uma referência gerada automaticamente agora fica salvo: ele volta sempre que você abre a referência, até validá-la ou trocá-la. Antes, sumia ao sair da tela. Referências geradas em versões anteriores não têm esse aviso.

### Segurança
- Atualizadas duas bibliotecas internas com falhas conhecidas (`cookie` e `url`). Nenhuma das duas era explorável no uso normal do app.

### Interno
- O CI passa a checar vulnerabilidades e licenças das dependências a cada mudança e toda semana.
- Pequenas limpezas de código, sem mudança visível.

## [0.1.6] - 2026-11-23

### Corrigido
- Se o microfone for desconectado ou falhar no meio de uma música, o app agora para a partida e explica o que aconteceu. Antes, o vídeo continuava tocando sem pontuar nada. Na tela **Microfone**, o medidor dá lugar à mensagem de erro.

### Interno
- Limpeza de código repetido e sem uso (auditoria de simplicidade); a pontuação não mudou.

## [0.1.5] - 2026-11-23

### Segurança
Correções vindas da revisão de segurança independente (nenhuma era explorável sem uma falha anterior na interface):
- A instalação do modelo de separação confere o arquivo **depois** de copiá-lo para a pasta do app, para que ele não possa ser trocado no meio da instalação.
- Mensagens de erro de arquivos UltraStar não repetem mais trechos do arquivo; indicam só a linha.
- A leitura de arquivos de referência nunca passa do limite de 5 MB, mesmo que o arquivo cresça durante a leitura.
- O app só abre links do site do projeto no GitHub.
- Não é mais possível escolher uma unidade inteira (ex.: `C:\`) como pasta de músicas.

## [0.1.4] - 2026-11-23

### Adicionado
- **Importar referência UltraStar (.txt):** o formato da comunidade de karaokê, com notas e letra sílaba por sílaba. Notas douradas contam como normais; freestyle e rap ficam de fora. Em duetos, o app importa a parte do primeiro cantor e avisa. Arquivos antigos com acentos são lidos corretamente. Depois de importar, o app sugere **Alinhar automaticamente**, porque esses arquivos costumam seguir o tempo da gravação original, não o do vídeo.
- Erros em arquivos UltraStar indicam a linha com problema.

### Alterado
- **Esta versão atualiza o banco de dados do app.** Antes, ele guarda uma cópia de segurança (`masterofnotes.db.bak-v1`). Depois de atualizar, versões anteriores não abrem mais o banco.
- A mensagem de banco criado por versão mais nova passa a usar o nome correto do produto, "Master Of Notes".
- O arquivo `THIRD-PARTY-NOTICES.txt` (na pasta do programa) agora traz os avisos de licença de todos os componentes de código aberto incluídos no app, inclusive as fontes.

### Segurança
- O processo de publicação de versões foi reforçado: a chave que assina as atualizações fica restrita aos passos que a usam, e as ferramentas de terceiros do build são fixadas por versão exata.

## [0.1.3] - 2026-11-20

### Adicionado
- **Gerar automaticamente** a referência melódica a partir do próprio vídeo, sem MIDI. O app separa a voz da música e transcreve as notas (leva cerca de 2,5 minutos para uma música de 4 minutos). Funciona em vídeos **com voz**; em karaokê só instrumental, o app avisa que não encontrou uma voz clara. A referência gerada nasce experimental: revise e valide.
  - Usa um **modelo de separação de voz de terceiros**, que você mesmo baixa (o app mostra a página do projeto e o link do arquivo, e não baixa nada sozinho). Só modelos conhecidos são aceitos (o arquivo é conferido). A licença dos pesos do modelo não é declarada pelos autores: o uso é decisão e responsabilidade de quem baixa.
  - Avisa quando a voz do vídeo está fraca e a referência pode ter ficado incompleta.
- **Alinhar automaticamente:** o app encontra sozinho o deslocamento entre a referência (MIDI, JSON, cantada ou gerada) e o vídeo e propõe o ajuste com o nível de confiança; você decide se aplica. Ele avisa quando não tem certeza (por exemplo, se o andamento da referência for diferente do vídeo).

### Componentes de terceiros
- O instalador passa a incluir o **ONNX Runtime** da Microsoft (licença MIT), usado só para a referência automática. O aviso de licença está em `THIRD-PARTY-NOTICES.txt`, na pasta do programa.

## [0.1.2] - 2026-11-19

### Adicionado
- **Gravar cantando:** sem o arquivo MIDI da música, alguém que conhece a melodia canta junto com o vídeo e o app cria a referência a partir das notas cantadas. O app guarda só as notas, nunca a voz. Depois é só revisar sobre o vídeo e validar.
- Medição de latência agora avisa quando a medida ficou imprecisa e recomenda repetir.

### Corrigido
- Atualizações: em vez de erro, o app mostra "Nenhuma versão nova pelo canal de atualizações automáticas" e um link para a página de versões.
- Esta é a primeira versão **normal** (não pré-release): a partir dela, a verificação automática de atualização funciona também para quem instalou a 0.1.1.
- O selo "Gravando notas" não cobre mais o vídeo.

## [0.1.1] - 2026-11-19 (pré-release)

Primeira versão pública. Pré-release: a pontuação foi calibrada e auditada com vozes sintéticas; a validação com microfone e voz reais ainda está em andamento.

### Adicionado
- Catálogo local: escolha uma pasta com vídeos (MP4, WEBM, MOV, MKV; AVI é reconhecido, mas não toca) e o app monta a biblioteca, com busca e atualização automática quando arquivos mudam.
- Player com contagem regressiva, tela cheia, volume, painel de afinação ao vivo (modos completo/compacto/oculto) e atalhos de teclado.
- Microfone: escolha do dispositivo, medidor ao vivo, calibração de ruído, teste de vazamento (obrigatório para valer ranking) e medição de latência automática ou manual.
- Referência melódica: importação de MIDI (com escolha da trilha) ou JSON, alinhamento visual sobre o vídeo e validação.
- Pontuação vocal (algoritmo v5): afinação 65%, ritmo 20%, sustentação 15%; vibrato e gestos expressivos não são penalizados; oitava acima/abaixo vale; volume não conta.
- Modos Solo, Festa (classificação por média), Duelo (só compara apresentações comparáveis) e Desafio, com participantes locais e retomada de partida.
- Ranking por música e dificuldade, histórico de apresentações (com "Versão anterior"), detalhes da música e recordes.
- Ajustes, Modo TV e navegação por setas (controle remoto).
- Atualizações automáticas assinadas, sempre com consentimento.
- Guia do usuário em `docs/user/`.

### Privacidade
- O áudio do microfone é analisado na hora e nunca é gravado.

## [0.1.0] - 2026-11-19 (não publicada)
- Build interna de validação do processo de release.
