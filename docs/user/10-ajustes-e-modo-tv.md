# 10. Ajustes, Texto grande e controle por setas

[← Ranking e histórico](09-ranking-e-historico.md) · [Índice](README.md) · [Próximo: Atualizações →](11-atualizacoes.md)

Clique em **Ajustes** no menu. Cada mudança é salva na hora; não há botão de salvar.

No alto, uma fileira de botões (**Seções dos ajustes**) leva direto a cada cartão: Jogo, Tela e acessibilidade, Biblioteca, Atualizações, Referência automática e os demais.

<!-- Recapturar media/configuracoes.png: os Ajustes agora começam pelo índice das seções (T-022-05, UX-16). -->

![Início da tela Ajustes: as seções Jogo (Dificuldade, Painel de feedback no player) e Tela e acessibilidade (Texto grande, Reduzir movimento). Mais abaixo vêm Biblioteca, Atualizações, Referência automática, Pontuação pela letra, Tela da TV, Voz guia, YouTube e Celular.](media/configuracoes.png)

## Jogo

- **Dificuldade**: **Fácil**, **Normal** (padrão) ou **Difícil**. Define *quanto a afinação pode desviar para contar como acerto*. **O ranking separa por dificuldade.** Detalhes em [Como a pontuação funciona](07-pontuacao.md#afinação-e-os-cents).
- **Painel de feedback no player**: **Completo (nota e afinação)**, **Compacto (só pontuação)** ou **Oculto**. Também muda com a tecla **H** durante a música.

## Tela e acessibilidade

- **Texto grande**: *textos e botões maiores, para ver de longe. A tela da TV usa sempre texto grande.* Nas versões anteriores, ele se chamava **Modo TV**. Para usar a TV como uma segunda tela, com o jogo nela e o controle no notebook, veja [Tela da TV](#tela-da-tv).
- **Reduzir movimento**: diminui animações e transições.
  - **Seguir o sistema** (padrão): segue a opção de animações do Windows (*Configurações → Acessibilidade → Efeitos visuais → Efeitos de animação*).
  - **Sempre reduzir** ou **Nunca reduzir**: ignora o Windows.

<!-- Recapturar media/modo-tv.png: a tela Início agora tem a Preparação em três passos (T-022-05, UX-01). -->
![Tela Início com o Texto grande ligado: menu, título e botões bem maiores.](media/modo-tv.png)

## Biblioteca

- **Procurar também nas subpastas**: se ligado (padrão), as pastas dentro da pasta da biblioteca também entram na busca. Vale a partir da próxima atualização da biblioteca (botão **Atualizar** na [Biblioteca](03-biblioteca.md)).

## Atualizações

- **Verificar atualizações ao abrir**: *o app procura uma versão nova toda vez que abre. Nada é instalado sem você confirmar.* Desligado por padrão. *O app só usa a internet quando você pede ou liga a opção (YouTube, busca de letras, modelo de fala).* (Os detalhes estão em [Privacidade](12-privacidade.md#internet).)
- **Verificar agora**: procura uma versão nova neste momento. Veja [Atualizações](11-atualizacoes.md).

## Referência automática

Aqui você instala o **modelo de separação** usado por **Gerar automaticamente**. O app não baixa o modelo: o download acontece no seu navegador. A instalação vem em quatro passos numerados:

1. **Leia a página do projeto (créditos e termos).** Mostra o nome, o tamanho e a licença do modelo, os **Detalhes técnicos** (arquivo e SHA-256) e o botão **Abrir página do projeto**.
2. **Baixe o arquivo do modelo pelo navegador.** Botão **Baixar o arquivo do modelo**.
3. **Aceite os termos.** Marque **Li e aceito os termos da fonte…**.
4. **Escolha o arquivo baixado.** Botão **Escolher arquivo baixado…**. Enquanto o app confere o arquivo, aparece **Conferindo o arquivo…**.

Com o modelo instalado, aparecem o nome, a data da instalação e o botão **Remover**. Veja [Instalar o modelo de separação](05-referencia-melodica.md#instalar-o-modelo-de-separação), com o aviso sobre a licença.

## Pontuação pela letra

Liga a [pontuação pela letra](17-pontuacao-pela-letra.md), opcional:

- **Modo**: **Desligado** (padrão), **Afinação só vale com a letra certa** ou **Nota combinada** (70% afinação + 30% letra). *Exige o teste de vazamento aprovado.*
- **Buscar letras na internet**: deixa o app buscar letras no LRCLIB, um banco de letras gratuito. *Só o título, o artista e a duração da música saem do seu PC.* Desligado por padrão.
- **Modelo de reconhecimento de fala**: o nome, o tamanho (cerca de 222 MB), a licença (MIT) e a página do projeto. Marque **Aceito a licença do modelo de fala; ele é de terceiros.** e clique em **Instalar modelo de fala**: o app baixa e confere o modelo. Com o modelo instalado, aparecem a data da instalação e **Remover modelo de fala**.

![Cartão Pontuação pela letra: os três modos (Nota combinada marcado), o aviso de que sem o modelo de fala vale só a afinação, Buscar letras na internet ligado, o texto de privacidade e o modelo Whisper base (multilíngue) de 222 MB com o aceite e Instalar modelo de fala.](media/letra-ajustes.png)

O cartão também explica o que acontece com a sua voz no modo letra: ela fica só na memória até o fim da música e depois é descartada. Veja [Privacidade](17-pontuacao-pela-letra.md#privacidade).

## Tela da TV

O texto lembra que a TV precisa estar ligada como tela estendida. **Abrir na TV** abre a [tela da TV](19-tela-da-tv.md): o jogo vai para a TV, e o notebook vira o controle. Com a tela da TV aberta, o botão vira **Fechar a tela da TV**. Com uma tela só, aparece *"Conecte a TV como tela estendida (Windows + P → Estender)."*

![Cartão Tela da TV com o botão Abrir na TV.](media/ajustes-tela-da-tv.png)

## Voz guia

Mostra quantas músicas têm [voz guia](18-voz-guia.md) e o espaço que ocupam, por exemplo *12 músicas, 36,4 MB.* (cerca de 3 MB cada), ou *Nenhuma voz guia guardada.* O botão **Apagar todas** pede confirmação. As referências, as letras e o histórico ficam, e as vozes guia podem ser preparadas de novo pela página de cada música.

![Cartão Voz guia com "1 música, 3 MB." e o botão Apagar todas.](media/ajustes-voz-guia.png)

## YouTube

Aqui você instala as ferramentas que baixam músicas do YouTube (yt-dlp e ffmpeg). A seção mostra, para cada uma, a versão, o tamanho, a **Licença** e o link **Fonte oficial**, e o aviso de responsabilidade: os termos do YouTube proíbem baixar vídeos, e baixar pode violar direitos autorais. Para instalar, marque **Entendo que baixar vídeos pode violar os termos do YouTube e direitos autorais; o uso é de minha responsabilidade** e clique em **Instalar**. Com as ferramentas instaladas, aparecem a data da instalação, **Atualizar yt-dlp** (para quando o YouTube muda e o download para de funcionar) e **Remover**. Veja [Músicas do YouTube](15-musicas-do-youtube.md#instalar-as-ferramentas).

## Celular

O mesmo cartão **Celular** da tela **Fila**: **Ligar acesso pelo celular** mostra o QR code e o endereço em texto, com os botões **Gerar novo código** e **Desligar**. Vem desligado e não liga sozinho ao abrir o app. Veja [Pedir músicas pelo celular](16-fila-e-celular.md#pedir-músicas-pelo-celular), com o aviso do Firewall do Windows.

## Microfone e volume

O microfone, a calibração, a latência e o volume da música ficam na tela [Microfone](04-microfone.md), não em Ajustes.

## Usar só o teclado ou um controle remoto

Todo o app funciona sem mouse. Isso inclui controles remotos e teclados sem fio que enviam **setas**, **Enter** e **Esc**, comuns em TVs.

| Tecla | Fora do player | No player |
|---|---|---|
| **Setas** | Movem o foco para o botão ou cartão mais próximo naquela direção | ← → voltam ou avançam 5 s; ↑ ↓ mudam o volume |
| **Enter** | Aciona o botão em foco | Aciona o botão em foco |
| **Esc** | Volta para a tela anterior (ou fecha a janela aberta) | Sai do player (a apresentação é descartada) |
| **Tab** / **Shift+Tab** | Próximo / anterior, na ordem da tela | Idem |
| **Espaço** | Aciona o botão em foco | Pausa e continua |
| **H**, **F** | — | Painel de feedback, tela cheia |

O elemento em foco ganha um contorno bem visível.

![Animação: na Biblioteca, o foco passa de cartão em cartão com as setas e Enter abre a música.](media/navegacao-setas.gif)

---

[← Ranking e histórico](09-ranking-e-historico.md) · [Índice](README.md) · [Próximo: Atualizações →](11-atualizacoes.md)
