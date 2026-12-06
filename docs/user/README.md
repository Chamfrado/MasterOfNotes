# Guia do usuário — Master Of Notes

O Master Of Notes é um karaokê para Windows que dá nota à sua voz, comparando nota por nota o que você canta com a melodia da música. Você usa os seus vídeos de karaokê ou músicas do YouTube, canta sozinho ou na festa (com fila pelo celular, duelo e placar), na tela do notebook ou da TV. Não tem conta nem nuvem: funciona offline, e a internet só é usada quando você pede.

> **Sobre as imagens deste guia:** todas as músicas, artistas e cantores que aparecem são **exemplos inventados**. As notas e pontuações nas imagens são **ilustrativas**: foram montadas para mostrar a tela, não vêm de alguém cantando.

## Comece por aqui

Se é a primeira vez, siga nesta ordem:

1. [Instalar o app](01-instalacao.md)
2. [Abrir pela primeira vez](02-primeira-execucao.md)
3. [Montar a biblioteca de músicas](03-biblioteca.md)
4. [Preparar a referência melódica de uma música](05-referencia-melodica.md): gerar a partir do vídeo, importar um arquivo (MIDI ou UltraStar) ou gravar cantando; depois, validar o alinhamento
5. [Preparar o microfone](04-microfone.md): calibrar e fazer o teste de vazamento
6. [Cantar](06-cantar.md)

Só quer cantar agora? Os passos 1, 2, 3 e 6 bastam: sem a referência validada e o teste de vazamento, a apresentação vale como [treino](06-cantar.md#valendo-ranking-ou-treino), fora do ranking.

## O que o app não faz

- Não pede conta nem cadastro, e não manda nada para a nuvem: tudo fica no seu computador ([Privacidade](12-privacidade.md)).
- Não precisa de internet para cantar e pontuar.
- Não grava a sua voz.
- Não vem com músicas, vídeos, letras nem referências.
- Não roda no macOS, no Linux nem no celular (o celular só pede músicas na [fila](16-fila-e-celular.md)).

## Sumário

### 1. [Instalação e desinstalação](01-instalacao.md)
- O que é preciso (Windows 64 bits — testado no Windows 11 —, WebView2, microfone, fones de ouvido recomendados)
- Baixar e executar o instalador; instalação só para o seu usuário, sem pedir senha de administrador
- Onde o app fica instalado e onde ficam os seus dados
- Desinstalar: o que é removido e o que fica (seus dados)

### 2. [Primeira execução](02-primeira-execucao.md)
- A tela **Início** e o menu do topo (**Início · Jogar · Fila · Biblioteca · Microfone · Ranking · Ajustes**)
- A pergunta sobre atualizações (**Sim, verificar** / **Agora não**) e o que cada resposta faz
- A seção **Preparação**: os três passos (**Biblioteca**, **Uma música com referência** e **Microfone**) e como saber que estão prontos
- Voltar para a tela anterior com **Esc**

### 3. [Biblioteca de músicas](03-biblioteca.md)
- **Escolher pasta**: o app só guarda o caminho; os vídeos continuam onde estão
- Formatos aceitos (MP4, MKV, WEBM, MOV, AVI) e por que nem todo arquivo toca
- O selo **Formato incompatível** e o que fazer (converter para MP4 com vídeo H.264 e áudio AAC)
- **Procurar também nas subpastas**, **Atualizar** e **Trocar pasta**
- **Buscar músicas** (título, artista ou arquivo, sem diferenciar acentos) e o modo de exibição **Grade** / **Lista**
- Os selos de referência: **Sem referência**, **Processando referência**, **Referência a conferir**, **Referência validada**, **Referência inválida**
- **Detalhes**: corrigir título e artista na tela da música
- A tela de detalhes da música: **Informações**, **Reprodução**, **Referência melódica**, **Recordes**, **Suas apresentações**

### 4. [Microfone](04-microfone.md)
- As quatro tarefas, na ordem da tela:
  1. **Microfone e nível**: **Dispositivo de entrada** e o medidor **Nível ao vivo** (o selo **Voz detectada**)
  2. **Calibração de ruído**: 3 segundos de silêncio; as mensagens do resultado
  3. **Teste de vazamento** (obrigatório para o ranking), com o **Volume da música**: como fazer, o que significam **Aprovado**, **Reprovado**, **Refazer** e **Não feito**
  4. **Latência** (só se a nota parecer atrasada): **Medir latência** (palmas junto com os cliques) e **Ajuste fino da latência**

### 5. [Referência melódica](05-referencia-melodica.md)
- O que é e por que, sem ela, não há pontuação
- De onde tirar: arquivo MIDI (`.mid`/`.midi`) ou JSON no formato `mon-melody v1`, UltraStar (`.txt`), cantando a melodia ou a partir do vídeo
- **Preparar referência**: as três opções (**Gerar automaticamente**, **Gravar cantando**, **Importar arquivo**) e **Cantar sem nota (treino)**
- Importar um arquivo e escolher a trilha da voz (**Qual trilha é a voz?**)
- Arquivos **UltraStar** (`.txt`): o que são, dueto e por que alinhar depois
- **Gravar cantando**: criar a referência cantando a melodia, quando não há arquivo
- **Gerar automaticamente** a partir do vídeo (com o modelo de separação que você baixa) e **Alinhar automaticamente**
- **Apagar notas de um trecho**: tirar notas falsas (solo, fala, efeito) marcando o trecho no vídeo, com **Desfazer** e **Salvar notas**
- Alinhar com o vídeo: **Atraso das notas**, botões de ajuste fino, **Salvar atraso**, **Desfazer**
- **Validar alinhamento** (libera o ranking) e **Marcar inválida**
- A conferir x validada: o que muda

### 6. [Cantar](06-cantar.md)
- Abrir o player (**Cantar**), **Começar**, contagem 3-2-1
- Controles e atalhos: **Pausar (Espaço)** / **Continuar (Espaço)**, barra de posição (← →), **Volume** (↑ ↓), **Painel** (H), **Tela cheia (F)**, **Sair (Esc)**
- O painel de feedback: completo, compacto, oculto
- Avisos antes de começar e **Começar como treino**; **Sair sem salvar?** no meio da música
- Valendo ranking x treino: **Pular trecho?**, o selo **Treino — fora do ranking**
- Aviso de microfone captando a música
- A tela **Resultado**: nota, **Afinação**, **Ritmo**, **Sustentação**, **Cobertura**, **Novo recorde pessoal!**

### 7. [Como a pontuação funciona](07-pontuacao.md)
- Nota de 0 a 100: afinação pesa mais, depois ritmo e sustentação
- Dificuldades **Fácil**, **Normal**, **Difícil**: quanto a afinação pode desviar
- Cantar uma oitava acima ou abaixo vale igual
- Por que cantar mais alto não aumenta a nota
- Notas que você não canta contam zero
- Música sem referência: só as medidas do treino, fora do ranking

### 8. [Modos de jogo](08-modos-de-jogo.md)
- A tela **Jogar** (com o atalho para a **Fila**) e os **Participantes**
- **Solo**, **Festa**, **Duelo**, **Desafio**: regras de cada um e como criar
- Rodadas: **Cantar**, **Pular**, **Voltar para a fila**, **Encerrar**
- **Continuar de onde parou** depois de fechar o app

### 9. [Ranking e histórico](09-ranking-e-historico.md)
- **Ranking** por música e por dificuldade
- **Recordes** e **Recorde pessoal de** na tela da música
- **Suas apresentações**, os selos **Treino** e **Versão anterior**
- **Histórico de partidas**

### 10. [Ajustes, Texto grande e controle por setas](10-ajustes-e-modo-tv.md)
- Cada opção da tela **Ajustes**, com o índice das seções no alto
- **Texto grande** (antes, Modo TV) para ver de longe
- **Reduzir movimento**
- Usar só o teclado ou um controle remoto que envia setas, Enter e Esc

### 11. [Atualizações](11-atualizacoes.md)
- Verificar ao abrir (opcional) ou **Verificar agora**; o aviso **Ver atualização**
- **Baixar atualização**, **Instalar e reiniciar**, **Depois** / **Mais tarde**
- O que acontece com seus dados ao atualizar

### 12. [Privacidade](12-privacidade.md)
- O áudio do microfone nunca é gravado (no modo letra, a voz fica na memória até o fim da música e é descartada)
- A voz guia: a voz **da música** fica guardada no computador
- O que fica salvo no computador e onde
- Quando o app usa a internet (atualizações e letras do LRCLIB, se você permitir; YouTube, as ferramentas e o modelo de fala, quando você pede)
- O acesso pelo celular na rede da casa: desligado por padrão, com código secreto

### 13. [Solução de problemas e perguntas frequentes](13-problemas-e-faq.md)
- O vídeo não toca; a música não aparece; o microfone não é encontrado
- **Voz detectada** não acende; a nota parece atrasada; o teste de vazamento reprova
- A apresentação virou treino; a música não aparece na Festa, no Duelo ou no Desafio
- YouTube parou de baixar (**Atualizar yt-dlp**), música "Sem referência", karaokê em outro tom, disco cheio
- O celular não abre a página (mesmo Wi-Fi, Firewall do Windows, rede privada)
- A letra não contou na nota, o app reconheceu errado, como editar a letra, o LRCLIB fora do ar
- Voz guia (treino, "o vídeo de origem não está mais disponível") e tela da TV (tela estendida, som atrasado na TV, testes bloqueados)
- Mensagens de erro e o que fazer, com o texto exato do app: disco cheio, arquivo de dados danificado (como restaurar a cópia), arquivo de música não encontrado, falhas ao gerar a referência

### 14. [Glossário](14-glossario.md)
A conferir, afinação, apresentação, atraso das notas, cents, clipe oficial, cobertura, Esperando o preparo, ffmpeg, latência, letra ativa, LRCLIB, média da Festa, medição da latência, medidas do treino, modelo de fala, modo letra, offset, oitava, partida, placar da noite, referência melódica, ritmo, sustentação, tela da TV, texto grande, treino, trilha MIDI, vazamento, versão anterior, voz guia, yt-dlp.

### 15. [Músicas do YouTube](15-musicas-do-youtube.md)
- **Aviso de responsabilidade**: os termos do YouTube proíbem baixar vídeos, e baixar pode violar direitos autorais
- Instalar as ferramentas (**Ajustes → YouTube**): yt-dlp e ffmpeg, com aceite e conferência do arquivo
- **Adicionar do YouTube**: buscar ou colar o link
- Vídeo com voz (a voz vira a referência, e o vídeo fica sem voz) e vídeo de karaokê (escolher o clipe oficial)
- Onde ficam os arquivos, espaço em disco e **Atualizar yt-dlp**

### 16. [Fila e celular](16-fila-e-celular.md)
- Montar a fila: quem canta e a música (da biblioteca ou do YouTube)
- Os estados: preparando, pronta, sem referência, precisa do clipe oficial, falhou
- **Cantar**, a próxima música automática (10 segundos, **Cancelar**) e **Encerrar a noite**
- Placar da noite x ranking oficial (só a referência validada conta no oficial)
- Pedir músicas pelo celular: QR code, mesmo Wi-Fi, o aviso do Firewall do Windows (libere só em rede privada), o que o celular pode e não pode fazer, **Gerar novo código**

### 17. [Pontuação pela letra](17-pontuacao-pela-letra.md)
- Os dois modos: **Afinação só vale com a letra certa** e **Nota combinada** (70% afinação + 30% letra)
- O que é preciso: letra ativa, modelo de fala instalado e teste de vazamento aprovado; letra validada para valer ranking
- Instalar o modelo de fala (**Ajustes → Pontuação pela letra**)
- A seção **Letra** da música: **Buscar letra** (LRCLIB), **Música errada?**, **Legendas do YouTube**, **Gerar da voz** (músicas da biblioteca), **Colar letra** / **Editar**, **Adiantar** / **Atrasar**, **Validar letra**, **Outras versões**, e o aviso **Confira o tempo da letra**
- A análise no fim da música, o Resultado linha por linha e o ranking separado por modo
- Privacidade: a voz fica só na memória até o fim da música; só título, artista e duração vão para o LRCLIB

### 18. [Voz guia](18-voz-guia.md)
- A voz do cantor original por cima do vídeo, com volume ajustável, na tela da referência e no player
- De onde vem (preparo do YouTube, **Gerar automaticamente**, **Gerar da voz**) e **Preparar voz guia** nas músicas antigas
- No player começa em 0 e a tecla **G** liga e desliga; com a voz guia, a apresentação vira treino e a letra não é analisada
- Cerca de 3 MB por música; apagar uma ou todas

### 19. [Tela da TV](19-tela-da-tv.md)
- O jogo na TV e o controle no notebook: **Windows + P → Estender**
- Abrir em **Ajustes → Tela da TV**; o que a TV mostra ao cantar, no resultado e entre músicas
- A barra de controle no notebook: **Pausar**, **Terminar e ver a nota**, **Pular (sem nota)**, **Sair (sem nota)**, volumes; **Pular sem salvar?** / **Sair sem salvar?**
- O que fica bloqueado enquanto a TV canta
- Som pela TV (HDMI): refaça a medição da latência
