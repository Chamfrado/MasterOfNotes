# SPEC-015 — Ferramentas do YouTube e músicas por link

Decisão: [ADR-0005](../docs/adr/ADR-0005-youtube.md). Contrato: [contracts.md §2.6](../docs/architecture/contracts.md) + `ipc.ts` (seção "YouTube tools").

## SPEC
- **R1. Instalar as ferramentas.** Em Ajustes → "YouTube", o app mostra:
  - o que é cada ferramenta (yt-dlp e ffmpeg), versão, tamanho, licença resumida e link da fonte oficial;
  - o aviso de responsabilidade do ADR-0005.

  O usuário marca **"Entendo que baixar vídeos pode violar os termos do YouTube e direitos autorais; o uso é de minha responsabilidade"** e clica em Instalar. O app então:
  - baixa os dois da fonte oficial, com progresso;
  - confere o **SHA-256 fixado** no código e recusa se não bater (nada fica instalado pela metade);
  - instala em `app_data_dir/tools/` e grava `settings.youtubeTools`.

  Sem aceite, nada é baixado (`terms_not_accepted`). Remover apaga a pasta e a configuração.
- **R2. Atualizar o yt-dlp.** "Atualizar yt-dlp" roda `yt-dlp -U`, que verifica o checksum oficial, e mostra a versão nova. Quando um download falha de um jeito típico de mudança do YouTube, a mensagem sugere atualizar.
- **R3. Buscar.** `searchYoutube(q)` devolve até 8 resultados: título, canal, duração e `looksKaraoke`, que é verdadeiro quando o título contém karaoke/karaokê/playback/instrumental/"sem voz".
  - Consulta de 1 a 100 caracteres.
  - Timeout de 20 s.
  - Saída do yt-dlp limitada a 2 MB.
- **R4. Links aceitos.** Só `youtube.com/watch?v=<id>`, `youtu.be/<id>`, `m.youtube.com`, `music.youtube.com` e `youtube.com/shorts/<id>`, onde `id` tem 11 caracteres `[A-Za-z0-9_-]`. A URL é normalizada para `https://www.youtube.com/watch?v=<id>` e as playlists são ignoradas. Qualquer outra coisa dá `invalid_input`, com uma mensagem em pt-BR.
- **R5. Salvar na biblioteca por link.** "Adicionar do YouTube" (Biblioteca) aceita busca ou link colado.
  - Cria um **job de preparo** (SPEC-016) ou devolve o existente para o mesmo vídeo.
  - Exige a pasta da biblioteca definida (`no_library_folder`) e as ferramentas instaladas (`tools_not_installed`).
  - Um vídeo já salvo não é baixado de novo (`songs.source_url` é único).
- **R6. Arquivo e música.**
  - **Download:** vai para `app_data_dir/downloads/<job>/` em mp4, H.264 + AAC, no máximo 1080p, que é o que a WebView2 toca. Usa `--no-playlist`, sem cookies e sem login.
  - **Arquivo final:** `<biblioteca>/YouTube/<Artista - Título> [<id>].mp4`, com o nome saneado para Windows (caracteres proibidos, nomes reservados, até 120 caracteres).
  - **Entrada na biblioteca:** pelo caminho normal (id blake3), com `source_url`. Título e artista vêm dos metadados (`track`/`artist`, ou então `title`/`uploader`).
  - **Limpeza:** os temporários são apagados ao terminar ou falhar.
- **R7. Biblioteca e detalhes.** Música do YouTube tem o selo "YouTube"; a página da música mostra o link de origem e, quando houver, o do clipe usado na referência (abre no navegador pelo opener).
- **R8. Segurança (Lei 09).**
  - As ferramentas rodam por `std::process::Command`, com argumentos e sem shell; no Windows, com `CREATE_NO_WINDOW`. Só rodam depois de conferido o hash.
  - Nada que vem do usuário vira argumento livre: só a URL normalizada ou a consulta depois de `ytsearchN:`, sempre como argumento único.

Critérios:
- **Instalação:** dado que o aceite não foi marcado, `installTools(false)` resulta em `terms_not_accepted` e nada é baixado.
- **Hash:** dado um arquivo baixado com hash diferente, então ele é recusado, nada fica instalado e a mensagem diz que o download veio corrompido.
- **Validação de URL:** dado `https://youtu.be/abcdefghijk?t=3`, a URL vira `https://www.youtube.com/watch?v=abcdefghijk`. Dado `https://evil.com/watch?v=abcdefghijk` ou um id com 10 caracteres, o resultado é `invalid_input`.
- **Salvar:** dado um link já salvo, quando adicionado de novo, então a música existente é devolvida sem novo download.
- **Ponta a ponta:** dado um vídeo de licença livre (teste local, Lei 19), então o mp4 cai em `<biblioteca>/YouTube/`, entra na biblioteca com `sourceUrl` e toca no Player.

## PLAN
- **Agente 1:**
  - `tools.rs`: lista fixa, download, checksum, instalação, update e remoção;
  - helpers do ffmpeg (decodificar e remux) em `tools.rs`;
  - `youtube.rs`: validação, busca, download, metadados e entrada na biblioteca.
  - HTTP: `reqwest`, já no grafo via updater; conferir as features. As versões fixadas devem ter pelo menos 2 semanas e vir de releases que não são apagadas.
- **Agente 3:** Ajustes → YouTube; Biblioteca → "Adicionar do YouTube" (busca, link, passo do clipe oficial quando `looksKaraoke`); selo e links na página da música.
- **Agente 5:** guia (capítulo novo e FAQ).

## TASKS
| ID | Tarefa | Dono | Status |
|---|---|---|---|
| T-015-01 | `tools.rs`: ferramentas fixadas (versão + SHA-256), download com progresso, checksum, instalar, atualizar o yt-dlp, remover; helpers do ffmpeg (decodificar mono/estéreo 44,1 kHz por pipe, remux de áudio) | Agente 1 | todo |
| T-015-02 | `youtube.rs`: validação e normalização de URL, busca, download de vídeo e de áudio, metadados, nome saneado, entrada na biblioteca com `source_url` | Agente 1 | todo |
| T-015-03 | UI: Ajustes → YouTube; Biblioteca → Adicionar do YouTube; selo e links de origem | Agente 3 | review |
| T-015-04 | Guia do usuário: capítulo "Músicas do YouTube", aviso de responsabilidade, FAQ | Agente 5 | review |

## STATUS
Criada em 2026-12-05 (coordenador), com as decisões do proprietário no ADR-0005.

- 2026-12-05, Agente 3: T-015-03 em `review`. Ajustes → YouTube (lista, aviso, aceite R1, instalar com progresso, atualizar, remover), Biblioteca → "Adicionar do YouTube" (busca ou link; karaokê pede o clipe oficial), seção "Do YouTube" com os preparos, selo e links na página da música. Vitest + `e2e/youtube.e2e.ts` (com axe). O backend real (T-015-01/02) ainda não existe: tudo testado contra o fake.
- T-015-04 `review` (Agente 5, 2026-12-05), só o texto. Capítulo novo [15-musicas-do-youtube.md](../docs/user/15-musicas-do-youtube.md), escrito a partir da SPEC-015/016 e do ADR-0005:
  - aviso de responsabilidade no topo (termos do YouTube proíbem baixar; direitos autorais; responsabilidade de quem usa);
  - instalar as ferramentas (aceite com o texto exato do R1, conferência do SHA-256, `tools\`, Remover);
  - Adicionar do YouTube (busca até 8 resultados ou link; formatos aceitos; playlist ignorada; vídeo já salvo não é baixado de novo);
  - preparo: com voz (a voz vira referência e o vídeo fica sem voz) e karaokê (clipe oficial, outro tom/andamento);
  - onde ficam os arquivos, espaço em disco, Atualizar yt-dlp.
  - Também: capítulo 12 (Internet e Rede local), FAQ do 13 e frases de "só internet para atualizações" no 01, 02, 10 e no índice. Verificador de links e âncoras ✅ (0 problemas em 17 páginas; teste negativo pega os erros).
  - ⏳ Capturas (`<!-- TODO screenshot -->`) e conferência dos rótulos reais depois que a UI do Agente 3 entrar em main.
