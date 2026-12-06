<div align="center">

# 🎤 Master Of Notes

**Karaokê para Windows que dá nota à sua voz de verdade, comparando nota por nota o que você canta com a melodia da música.**<br>
Use os seus vídeos de karaokê ou músicas do YouTube. Cante sozinho ou na festa, com fila pelo celular, duelo e placar, na tela do notebook ou da TV.<br>
Sem conta e sem nuvem: funciona offline, e a internet só é usada quando você pede.

[![Versão mais recente](https://img.shields.io/github/v/release/Chamfrado/MasterOfNotes?include_prereleases&label=vers%C3%A3o&color=ff4f8b)](https://github.com/Chamfrado/MasterOfNotes/releases)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6)
![Sem conta](https://img.shields.io/badge/sem-conta-2ea44f)
[![CI](https://github.com/Chamfrado/MasterOfNotes/actions/workflows/ci.yml/badge.svg)](https://github.com/Chamfrado/MasterOfNotes/actions/workflows/ci.yml)

## [⬇️ Baixar para Windows](https://github.com/Chamfrado/MasterOfNotes/releases/latest) · [📖 Guia do usuário](docs/user/README.md) · [❓ Problemas e FAQ](docs/user/13-problemas-e-faq.md)

<img src="docs/user/media/cantar-comecar.gif" alt="Animação: o player do Master Of Notes faz a contagem 3-2-1, começa a música e mostra o painel de afinação com a nota cantada e a avaliação ao vivo." width="820">

</div>

> **Em desenvolvimento ativo.** A pontuação foi calibrada e auditada com testes automáticos e com vozes CC. A validação com vozes reais está em andamento, e a regra da nota pode mudar nas próximas versões ([até onde dá para confiar](docs/user/07-pontuacao.md#até-onde-dá-para-confiar)).

---

## 💻 Requisitos

- **Windows 10 ou 11, 64 bits** (testado no Windows 11).
- **Microsoft Edge WebView2**, que já vem no Windows 11.
- **Um microfone.** Pode ser o do notebook, um headset ou um microfone USB. **Fones de ouvido** são recomendados: sem eles, o microfone pode captar a música das caixas.
- **Seus vídeos de karaokê** (MP4, MKV, WEBM, MOV) ou links do YouTube. O app não vem com músicas.
- **Opcional**, só se você quiser os recursos: o modelo de separação de voz (cerca de 64 MB) e 1,5 GB de memória livre para gerar a referência automática; as ferramentas do YouTube (cerca de 140 MB); o modelo de fala (cerca de 222 MB) para a pontuação pela letra. Tudo é baixado só com o seu aceite.

## ⬇️ Instalar

1. Na [página da versão mais recente](https://github.com/Chamfrado/MasterOfNotes/releases/latest), em **Assets**, baixe o arquivo que termina em **`_x64-setup.exe`**.
2. Execute o arquivo. Se o Windows mostrar **"O Windows protegeu o computador"**, clique em **Mais informações → Executar assim mesmo**. O aviso aparece porque o instalador não tem um certificado comercial, que é pago. Por isso, baixe só da página oficial de versões.
3. Siga o instalador, que está em português. Ele não pede senha de administrador.

Depois disso, o próprio app instala as atualizações, conferidas por assinatura digital. Detalhes, pastas e desinstalação estão em [Instalação](docs/user/01-instalacao.md).

## 🚀 Sua primeira música em 5 passos

1. **[Escolha a pasta de músicas](docs/user/03-biblioteca.md)** em **Biblioteca → Escolher pasta**. Os vídeos ficam onde estão.
2. **[Dê à música uma referência melódica](docs/user/05-referencia-melodica.md).** É a melodia que a sua voz vai seguir, e é ela que permite dar nota. No cartão da música, clique em **Referência** e escolha um caminho:
   - **Gerar automaticamente**, se o vídeo tem a voz do cantor;
   - **Importar arquivo**, se você tem um arquivo (MIDI ou UltraStar);
   - **Gravar cantando**, para criar a melodia com a sua própria voz.
3. **Confira as notas sobre o vídeo**: ajuste o atraso, se precisar, apague as notas de um trecho sem canto (um solo, uma fala) e clique em **Validar alinhamento**.
4. **[Prepare o microfone](docs/user/04-microfone.md)** na tela **Microfone**: escolha o dispositivo, calibre o ruído e faça o **teste de vazamento**, de preferência com fones.
5. **[Cante!](docs/user/06-cantar.md)** Clique em **Cantar**, depois em **Começar**, espere o 3-2-1 e solte a voz.

> **Só quer cantar agora?** Os passos 1 e 5 bastam. Sem referência validada ou sem o teste de vazamento, a apresentação vale como **treino**: a música toca e você canta normalmente, mas nada entra no ranking.

---

## ✨ O que ele faz

| Recurso | O que faz |
|---|---|
| 🎯 **Nota de verdade** | Não é volume nem sorteio. O app detecta a nota que você canta e compara com a [melodia de referência](docs/user/05-referencia-melodica.md): afinação, ritmo e sustentação. Vibrato e enfeites naturais não tiram ponto. [Saiba mais sobre a pontuação](docs/user/07-pontuacao.md) |
| 🎵 **Sua biblioteca** | Escolha uma pasta de vídeos e o app monta o catálogo, com busca. Ele se atualiza sozinho quando você adiciona ou remove arquivos. [Saiba mais sobre a biblioteca](docs/user/03-biblioteca.md) |
| ▶️ **Músicas do YouTube** | Busque ou cole um link. O app baixa o vídeo, tira a voz e prepara a referência sozinho. [Saiba mais sobre músicas do YouTube](docs/user/15-musicas-do-youtube.md) |
| 📱 **Fila pelo celular** | Na festa, os convidados põem músicas na fila pelo celular (QR code, mesmo Wi-Fi) sem parar a música que está tocando. O placar da noite junta as notas de todos. [Saiba mais sobre a fila pelo celular](docs/user/16-fila-e-celular.md) |
| 🎉 **Modos de jogo** | **Solo**, **Festa** (classificação pela média, justa com quem cantou menos), **Duelo** e **Desafio**. Uma partida interrompida pode ser retomada depois. [Saiba mais sobre os modos de jogo](docs/user/08-modos-de-jogo.md) |
| 📺 **Tela da TV** | O jogo aparece na TV e o notebook vira o controle. Há também **Texto grande** e navegação pelas setas, para usar com controle remoto. [Saiba mais sobre a tela da TV](docs/user/19-tela-da-tv.md) |
| 📝 **Pontuação pela letra** | Opcional: confere também se você cantou as palavras certas. O reconhecimento roda no seu computador. [Saiba mais sobre a pontuação pela letra](docs/user/17-pontuacao-pela-letra.md) |
| 🗣️ **Voz guia** | Para ensaiar, ouça a voz do cantor original por cima do vídeo. Com ela ligada, a apresentação vale como treino. [Saiba mais sobre a voz guia](docs/user/18-voz-guia.md) |
| 🏆 **Rankings e recordes** | Ranking por música e dificuldade, histórico de apresentações e recorde pessoal. [Saiba mais sobre rankings e histórico](docs/user/09-ranking-e-historico.md) |
| 🎙️ **Microfone sob controle** | Calibração de ruído, medição da latência e teste de vazamento. O teste garante que o app ouve você, e não a música das caixas. [Saiba mais sobre o microfone](docs/user/04-microfone.md) |

<table>
<tr>
<td width="33%"><img src="docs/user/media/biblioteca-grade.png" alt="Tela Biblioteca: cartões das músicas com selos de referência, formato e duração, e os botões Cantar, Referência e Detalhes."></td>
<td width="33%"><img src="docs/user/media/resultado.png" alt="Tela Resultado: nota 87,4, Novo recorde pessoal, e afinação 91%, ritmo 80%, sustentação 86%, cobertura 90%."></td>
<td width="33%"><img src="docs/user/media/festa-vencedor.png" alt="Tela da Festa encerrada: vencedora Ana com média 91 e a classificação final com média, total e rodadas."></td>
</tr>
<tr>
<td align="center"><sub>Biblioteca</sub></td>
<td align="center"><sub>Resultado</sub></td>
<td align="center"><sub>Festa</sub></td>
</tr>
</table>

<sub>As músicas, artistas, cantores e notas das imagens são exemplos inventados.</sub>

## 🚫 O que ele não faz

- **Não pede conta nem cadastro, e não tem nuvem.** Biblioteca, cantores, rankings e ajustes ficam só no seu computador. Não há envio de dados de uso.
- **Não precisa de internet para cantar e pontuar.** A rede só é usada quando você pede ou liga a opção: atualizações, YouTube, busca de letras (LRCLIB) e o download dos modelos e ferramentas. A fila pelo celular usa só a rede da sua casa e vem desligada.
- **Não grava a sua voz.** O áudio do microfone é analisado na hora e descartado. Na pontuação pela letra, ele fica na memória até o fim da música e não vai para o disco. [Privacidade](docs/user/12-privacidade.md)
- **Não vem com músicas, vídeos, letras nem referências.** Você usa o seu próprio conteúdo.
- **Não roda no macOS, no Linux nem no celular.** O celular serve só para pedir músicas na fila.
- **Não tem jogo pela internet.** Todos cantam no mesmo computador.

---

## 🎯 Como a nota é calculada (resumo)

**Nota = 65% afinação + 20% ritmo + 15% sustentação**, de 0 a 100, ponderada pela duração de cada nota.

- Cantar uma **oitava** acima ou abaixo vale igual: vozes graves e agudas competem de igual para igual.
- **Volume não conta.** Trechos instrumentais não tiram ponto. Nota que você não canta conta zero.
- Três dificuldades (**Fácil**, **Normal**, **Difícil**) mudam a tolerância de afinação.
- Notas de versões diferentes do cálculo ou da referência **não se misturam** no ranking.

Detalhes, exemplos e limites: [Como a pontuação funciona](docs/user/07-pontuacao.md).

---

## 📖 Guia do usuário

| Primeiros capítulos | Mais capítulos |
|---|---|
| 1. [Instalação e desinstalação](docs/user/01-instalacao.md) | 11. [Atualizações](docs/user/11-atualizacoes.md) |
| 2. [Primeira execução](docs/user/02-primeira-execucao.md) | 12. [Privacidade](docs/user/12-privacidade.md) |
| 3. [Biblioteca de músicas](docs/user/03-biblioteca.md) | 13. [Problemas e FAQ](docs/user/13-problemas-e-faq.md) |
| 4. [Microfone](docs/user/04-microfone.md) | 14. [Glossário](docs/user/14-glossario.md) |
| 5. [Referência melódica](docs/user/05-referencia-melodica.md) | 15. [Músicas do YouTube](docs/user/15-musicas-do-youtube.md) |
| 6. [Cantar](docs/user/06-cantar.md) | 16. [Fila e celular](docs/user/16-fila-e-celular.md) |
| 7. [Como a pontuação funciona](docs/user/07-pontuacao.md) | 17. [Pontuação pela letra](docs/user/17-pontuacao-pela-letra.md) |
| 8. [Modos de jogo](docs/user/08-modos-de-jogo.md) | 18. [Voz guia](docs/user/18-voz-guia.md) |
| 9. [Ranking e histórico](docs/user/09-ranking-e-historico.md) | 19. [Tela da TV](docs/user/19-tela-da-tv.md) |
| 10. [Ajustes, Texto grande e controle por setas](docs/user/10-ajustes-e-modo-tv.md) | |

## 🐞 Encontrou um problema?

Veja [Problemas e FAQ](docs/user/13-problemas-e-faq.md) ou [abra uma issue](https://github.com/Chamfrado/MasterOfNotes/issues).

## ⚖️ Conteúdo de terceiros

O app não inclui músicas, vídeos, letras nem referências de terceiros. Você é responsável pelos direitos do conteúdo que usa. Baixar vídeos do YouTube pode violar os termos do YouTube e direitos autorais. O app só faz isso depois do seu aceite, e o uso é de sua responsabilidade ([detalhes](docs/user/15-musicas-do-youtube.md)).

---

<details>
<summary><b>🛠️ Para desenvolvedores</b></summary>

Tauri 2 + React/TypeScript + Rust. A captura e a análise de voz são em Rust (YIN), a pontuação é determinística e versionada, e os dados ficam em SQLite local.

**Requisitos (Windows):** Node 22+, pnpm 10, Rust stable (MSVC), Visual Studio Build Tools, WebView2.

```sh
pnpm install
pnpm dev      # abre o app em modo de desenvolvimento
pnpm check    # tipos, testes TS, fmt, clippy e testes Rust
pnpm build    # gera o instalador
```

Documentação técnica: [AGENTS.md](AGENTS.md) · [leis do projeto](docs/project-laws.md) · [arquitetura](docs/architecture/overview.md) · [specs](specs/README.md) · [roadmap](docs/roadmap.md) · [CHANGELOG](CHANGELOG.md)

</details>
