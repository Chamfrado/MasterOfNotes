# ADR-0005 — Músicas a partir de links do YouTube (yt-dlp + ffmpeg)

- **Status:** **Aceita** · 2026-12-05 · coordenador (Agente 0), por decisão do proprietário.
- **Leis afetadas:** 10 (Offline First), 15 (serviço externo), 19 (direitos autorais), 09 (segurança).

## Contexto
- Baixar vídeos à mão é o maior atrito do produto. O proprietário quer salvar músicas na biblioteca colando um link do YouTube, com ranking e histórico como qualquer outra música.
- A fila (SPEC-016) precisa da referência melódica pronta **antes** da vez da pessoa. Para isso o app precisa do **áudio** da música, e o player oficial embutido do YouTube não dá acesso ao áudio.

## Decisão (do proprietário, 2026-12-05)
1. **O app baixa o vídeo com o yt-dlp** e o grava na pasta da biblioteca (`<biblioteca>/YouTube/`). A partir daí a música é um arquivo local comum: toca offline, tem ranking e histórico.
2. **Ferramentas de terceiros baixadas pelo app, com aceite:**
   - o yt-dlp (Unlicense) e o ffmpeg, que junta áudio e vídeo e decodifica o áudio para a análise;
   - vêm dos sites oficiais, com versão e SHA-256 fixados no código;
   - só baixa depois que o usuário marca o aceite, como no modelo de separação (SPEC-012 R1);
   - **nada disso vai no instalador nem no repositório.**
3. **O yt-dlp se atualiza** pelo próprio mecanismo verificado (`yt-dlp -U`, que confere o SHA2-256SUMS oficial), porque o YouTube quebra versões antigas com frequência. O ffmpeg só muda com uma release do app.
4. **Vídeo com voz:** o app separa a voz (modelo de separação do usuário). Ela vira a referência, e o vídeo da biblioteca fica **com a voz removida**, o que faz dele um karaokê e evita que a voz da caixa de som pontue (risco A2).
5. **Vídeo de karaokê (sem voz):** não tem referência própria. A pessoa escolhe o **videoclipe oficial**; o app baixa só o áudio dele, separa, transcreve e alinha ao karaokê. O áudio do clipe não é guardado.

## Risco aceito pelo proprietário
- **Os Termos de Serviço do YouTube proíbem baixar conteúdo** sem permissão do YouTube ou do detentor dos direitos. O uso pode violar direitos autorais conforme o conteúdo e a jurisdição. **A responsabilidade da decisão é do proprietário**, e a de cada uso é do usuário, avisado no app antes do aceite e no guia.
- **O repositório é público.** Nele não entra nenhum vídeo, áudio, letra ou ferramenta de terceiros (Lei 19 mantida). Os testes usam respostas sintéticas do yt-dlp; o teste real é local, com conteúdo de licença livre (Creative Commons), e nunca é commitado.

## Consequências
- **Lei 10 (Offline First):** a rede passa a ser usada também para buscar, baixar e instalar as ferramentas. É sempre por ação explícita do usuário ou da fila que ele montou, e tudo que já foi baixado funciona offline.
- **Lei 09:** processos externos sempre por `Command` com argumentos, sem shell, e só com URL já validada (YouTube, videoId de 11 caracteres). Os nomes de arquivo são saneados, e as ferramentas só são executadas depois de conferido o hash.
- **Espaço em disco:** vídeos até 1080p na pasta da biblioteca.
- **Manutenção:** quando o YouTube muda, a mensagem de erro orienta a usar "Atualizar yt-dlp" (Lei 13).

## Alternativas consideradas
- **Player oficial embutido (IFrame API):** dentro dos termos, mas sem acesso ao áudio, então sem referência automática, e exige internet durante a música. Rejeitada pelo proprietário.
- **Ferramentas dentro do instalador:** o instalador passaria de ~9 MB para ~110 MB, viriam obrigações de licença do ffmpeg e o yt-dlp ficaria velho entre releases. Rejeitada.
- **Usuário instala as ferramentas e aponta o caminho:** mais atrito. Rejeitada.
