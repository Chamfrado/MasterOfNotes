# SPEC-016 — Fila de karaokê com preparo automático e placar da noite

Decisões: [ADR-0005](../docs/adr/ADR-0005-youtube.md) (itens 4 e 5). Contrato: [contracts.md §2.5–2.8, §3, §4](../docs/architecture/contracts.md) + `ipc.ts` ("Preparation jobs", "Karaoke queue").

## SPEC
- **R1. Jobs de preparo.** Cada vídeo do YouTube tem **um** job (`song_jobs`, único por `source_url`). Etapas:
  - `waiting` → `downloading` → `preparing` → `ready`;
  - ou então `needs_original`, `no_reference` ou `failed`, sempre com `message` em pt-BR.

  O progresso de cada etapa (`stage` + `fraction`) é emitido como `queue://changed`.
- **R2. Ordem de trabalho.**
  - **Um job por vez,** compartilhando a trava de análise com a geração manual (SPEC-012 R4): enquanto uma roda, a outra espera ou recebe `busy`.
  - **Prioridade:** primeiro os jobs usados por itens da fila ativa, na ordem da fila; depois os demais, por criação.
  - **Fechar o app:** um job no meio volta para `waiting` ao abrir, e os temporários são apagados.
- **R3. Vídeo com voz** (nível da voz ≥ `NO_VOICE_DB`):
  - Grava a referência extraída como em SPEC-012 R2/R3: `extracted`/`experimental`, com `voice_level_db`; o aviso de voz fraca vale igual.
  - Gera o **instrumental**: estéreo 44,1 kHz, L − v e R − v, com a voz estimada no centro. O ffmpeg faz o remux com o vídeo baixado, e o resultado é o arquivo final da biblioteca. O original com voz **não** é guardado.
  - **Sem modelo de separação instalado:** o vídeo vai para a biblioteca como está, `no_reference` ("Instale o modelo de separação em Ajustes para preparar a referência").
- **R4. Vídeo de karaokê** (voz abaixo de `NO_VOICE_DB`):
  - O vídeo vai para a biblioteca como está e o job fica `needs_original`, até alguém escolher o **videoclipe oficial**.
  - **Onde escolher:** no PC, na fila e na Biblioteca; no celular, na fila (SPEC-017).
  - **Sugestões:** `suggestOriginalClips` busca `"<título sem karaoke/karaokê/playback/instrumental/sem voz> clipe oficial"`, até 5. Também dá para colar um link.
  - **Já ao adicionar:** se o resultado já tinha `looksKaraoke`, a UI pede o clipe na hora; a escolha é opcional.
  - **Com o clipe escolhido:** o app baixa só o áudio, separa, transcreve e alinha as notas ao áudio do karaokê (`align_offset_ms`).
    - Com confiança ≥ 0,5: referência `extracted`/`experimental` com esse offset; `songs.reference_source_url` = clipe; `ready`.
    - Abaixo disso: `no_reference` ("O karaokê parece estar em outro tom ou andamento que o clipe. Escolha outro clipe ou use Gravar cantando."), e dá para escolher outro clipe.
  - O áudio do clipe é temporário e apagado no fim.
- **R5. Fila.** Uma sessão `queue` ativa de cada vez, criada no primeiro `getQueue`.
  - Cada item tem quem canta (nome, 1 a 40 caracteres, sem espaços nas pontas) e uma música da biblioteca **ou** um link (job). A fila tem até 100 itens `queued`.
  - **Host (PC):** remove, reordena, pula e toca.
  - **"Cantar":** cria ou acha o participante pelo nome (`participants`, sem diferenciar maiúsculas), cria o round da sessão e abre o Player com `roundId` + `participantId`.
  - **Fim da música:** o round é concluído pelo fluxo que já existe, o item fica `done`, a tela volta para a fila e conta 10 s até a próxima música tocável, com "Cancelar".
  - **Item ainda não pronto** (job em andamento): não pode tocar. Item tocável **sem referência**: toca como treino, sem nota.
- **R6. Placar da noite.**
  - É a **melhor nota de cada pessoa** na sessão `queue`, contando qualquer performance pontuada (`score`) ligada a rounds da sessão, **competitiva ou não**. Ordem: melhor nota decrescente, depois quem chegou antes. Mostra o número de músicas.
  - **O ranking oficial da música não muda:** continua só com performances competitivas, isto é, referência validada (SPEC-007/012).
  - "Encerrar a noite" conclui a sessão; o placar fica no Histórico.
- **R7. Desempenho (Lei 08).**
  - O preparo roda em thread de fundo, com no máximo metade dos núcleos no ONNX (`intra_threads`).
  - Com um preparo rodando, a captura e a pontuação ao vivo precisam continuar dentro das metas de `docs/testing/performance.md`. **Medir antes da release.**
- **R8. Falhas (Lei 13).** Toda falha vira `failed`/`no_reference` com mensagem clara e opção "Tentar de novo" (`retrySongJob`), e é registrada no log com contexto. Nada que falhou deixa arquivo pela metade na biblioteca.

Critérios:
- **Vídeo com voz:** quando o job termina, então a biblioteca tem o arquivo com a voz removida, a referência está ativa (`extracted`/`experimental`) e o job fica `ready`.
- **Karaokê sem clipe:** então a música é tocável e o job fica `needs_original`; quando um clipe compatível é escolhido, a referência fica alinhada a ±50 ms (teste sintético com offset conhecido).
- **Karaokê em outro tom:** então o resultado é `no_reference` com a mensagem de R4.
- **Fila com A (pronta) e B (preparando):** o worker prepara B enquanto A toca.
- **Placar:** dadas duas performances da Ana (60 e 80, uma não competitiva) e uma do Beto (70), então o placar é Ana 80 (2 músicas) e Beto 70 (1).
- **Ranking oficial:** dada uma performance não competitiva, então ela não aparece no ranking oficial da música.

## PLAN
- **Agente 2:**
  - `crates/song-analysis`: `instrumental()` puro, `intra_threads` no `Separator::load`;
  - `src-tauri/src/prepare.rs`: separar a mistura estéreo → referência + instrumental, ou "sem voz"; referência a partir do clipe + alinhamento. Só PCM em memória, sem rede e sem banco;
  - medição da R7.
- **Agente 1:** `src-tauri/src/jobs.rs` (tabela `song_jobs`, worker, comandos dos jobs, evento), usando `youtube.rs`/`tools.rs` (SPEC-015) e `prepare.rs`.
- **Agente 4:**
  - `src-tauri/src/queue.rs` (comandos da fila, sessão `queue`, participante, round);
  - placar em `crates/game` (`night_scoreboard`, puro);
  - `sessions.rs` aceita sessões `queue` no Histórico.
- **Agente 3:** tela Fila, passo do clipe oficial, contagem para a próxima, placar; fake-backend e E2E.

## TASKS
| ID | Tarefa | Dono | Status |
|---|---|---|---|
| T-016-01 | `song-analysis`: `instrumental(left, right, vocals)` + `intra_threads` em `Separator::load`; testes sintéticos | Agente 2 | done |
| T-016-02 | `prepare.rs`: `prepare_song` (com voz / sem voz) e `reference_from_clip` (transcrição + alinhamento); testes sintéticos | Agente 2 | done |
| T-016-03 | Medição de desempenho: preparo + performance ao vivo (R7) | Agente 2 | done |
| T-016-04 | `jobs.rs`: worker, prioridade da fila, retomada ao abrir, temporários, comandos dos jobs, `queue://changed` | Agente 1 | done |
| T-016-05 | `queue.rs` + `crates/game::night_scoreboard` + sessões `queue` em `sessions.rs` | Agente 4 | done |
| T-016-06 | UI: tela Fila, escolha do clipe oficial, próxima música, placar; fake-backend + E2E + a11y | Agente 3 | done |
| T-016-07 | Guia: capítulo "Fila e celular" (parte da fila), FAQ | Agente 5 | review |

## STATUS
Criada em 2026-12-05 (coordenador).
- 2026-12-05 — T-016-01/02 em `review` (Agente 2).
  - `song-analysis` ganhou:
    - `Separator::load_with_threads`;
    - `instrumental`;
    - `align_audio_ms`, que alinha a gravação inteira (cromas × cromas).
  - **R4:** o alinhamento por notas contra um karaokê só com acompanhamento dá confiança de 0,00 a 0,02 (`docs/testing/auto-reference.md`). Por isso `reference_from_clip` alinha o instrumental do clipe (clipe − voz) com o áudio do karaokê. Essa troca foi aprovada pelo coordenador.
  - Confianças nos testes sintéticos:

    | Caso | Confiança |
    |---|---|
    | Mesmo áudio | 0,57 a 0,80 |
    | Karaokê re-sintetizado | 0,62 |
    | Outro tom | 0,01 a 0,12 |
    | Andamento 3% diferente | 0,08 |

  - O limiar de similaridade de 0,5 ainda não foi medido com clipes reais.
- 2026-12-05 — **T-016-05 em `review`** (Agente 4):
  - `game::night_scoreboard`: melhor nota por pessoa; empate (décimos) divide o rank, e quem cantou antes fica na frente.
  - `sessions.rs`: sessões `queue` aparecem no Histórico, com `GameSession.mode` em `String` e `scoreboard`. Em sessões queue, `Round.score` usa a última performance pontuada, competitiva ou não.
  - `queue.rs`: os 7 comandos da fila, `queue_state`/`add` para o `lan.rs` e o evento `queue://changed`.
    - Um link cria ou reaproveita o job; o clipe é aplicado quando o job ainda não tem um.
    - O item só fica tocável fora de waiting/downloading/preparing.
    - A fila aceita até 100 itens `queued`, em uma transação: um erro não deixa job órfão.
  - **Exceção de dono, aprovada pelo coordenador:** `live.rs` (`persist`). Um round de sessão `queue` é concluído quando a música termina, competitiva ou não, com ou sem performance gravada. As outras sessões continuam como na SPEC-008. Testes em `live::tests::queue_rounds_complete_with_the_song`.
- 2026-12-05, Agente 3: T-016-06 em `review`. Tela Fila (adicionar da biblioteca/YouTube/link com o nome, preparo com progresso, clipe oficial, Tentar de novo, reordenar por botões/teclado, pular, remover, Cantar → Player com o round), volta do Resultado com contagem de 10 s e Cancelar, placar da noite, Encerrar a noite; sessões `queue` no Histórico, na tela da sessão e em Jogar. Fake-backend estendido (jobs, fila, `queue://changed`); Vitest + `e2e/queue.e2e.ts` (com axe).
- 2026-12-05, Agente 1: T-016-04 em `review`. `jobs.rs` tem:
  - **Worker:** uma thread de fundo que roda um job por vez e acorda pelo `JobSignal`.
  - **Retomada ao abrir:** jobs em downloading/preparing voltam para `waiting`, e `downloads/` é apagada.
  - **Prioridade:** itens `queued` da sessão `queue` ativa, na ordem da fila; depois o resto, por criação.
  - **Trava:** a trava de análise é compartilhada com a geração manual; o worker espera enquanto ela roda.
  - **Progresso:** `stage` e `fraction` são gravados no job e emitem `queue://changed`, no máximo a cada 2%.
  - **R3:** referência + instrumental remuxado como o arquivo final. Sem modelo, o vídeo entra como está e o job fica `no_reference`.
  - **R4:**
    - Sem clipe: `needs_original`.
    - Com clipe: baixa só o áudio e chama `reference_from_clip`.
    - Confiança ≥ 0,5 e |offset| ≤ 10 s: referência + `set_offset` + `songs.reference_source_url`.
    - Senão, `no_reference` com a mensagem da R4.
  - **R8:** um erro vira `failed` com a mensagem pt-BR e entra no log. Os temporários são apagados por job.
  - **Comandos:** `add_youtube_song` (com `title?`), `list_song_jobs`, `suggest_original_clips`, `choose_original_clip`, `retry_song_job`.
  - **Testes unitários:** prioridade, retomada, retry, estados, sugestões.
  - ⏳ **Não executado:** o fluxo de ponta a ponta com o modelo de separação real (R3/R4 com voz, clipe, ±50 ms). Esta máquina não tem modelo nem ONNX Runtime. O caminho sem modelo e os passos isolados (download, decode, remux, `add_to_library`) foram executados com as ferramentas reais.
  - ❓ **Decisão sem regra na spec:** "Tentar de novo" num job cuja música ficou na biblioteca com voz (por exemplo, instalou o modelo depois) gera **só a referência**. O arquivo fica como está; não é trocado pelo instrumental.
- 2026-12-05, Agente 3 (interpretação da R5, aceita pelo coordenador): no fim da música aparece o Resultado com a nota; "Voltar para a fila" volta à Fila e só então começa a contagem de 10 s (com "Cancelar"). A sugestão do clipe antes de existir job usa no TS a mesma limpeza da R4 (karaoke/karaokê/playback/instrumental/sem voz) + " clipe oficial".
- 2026-12-05 — T-016-03 em `review` (Agente 2): a R7 foi medida (`docs/testing/performance.md` §e).
  - **Antes das correções, a R7 reprovava sob carga.** Com a máquina carregada, 5,28% do áudio do microfone se perdia; com a CPU saturada, mais de 33%.
  - Causa: a thread de captura rodava em prioridade normal. O cpal 0.15.3 erra o handle quando tenta subir a prioridade.
  - Correções:
    - prioridade TIME_CRITICAL no primeiro callback de captura (`audio-engine`);
    - `with_intra_op_spinning(false)` (`song-analysis`);
    - `intra_threads` = ¼ dos núcleos lógicos (3 em 6/12).
  - Resultado na máquina comum: 0,03–0,49% de áudio perdido, p99 de 5,8–9,1 ms e preparo a 1,26–1,47× do tempo real.
  - Com a CPU saturada por outros programas: 2,96% de áudio perdido, contra 3,46–5,11% sem preparo.
- 2026-12-05, Agente 1: T-018-03 (QA independente) corrigido em `jobs.rs` e `youtube.rs`.
  - **M2:** `choose_original` só aceita os status `waiting`, `needs_original` e `no_reference`.
    - `ready` é recusado com "já está pronta"; `failed` manda usar "Tentar de novo".
    - `waiting` continua aceito porque o celular e a fila escolhem o clipe logo depois de adicionar o link (testes do `queue.rs`/`lan.rs`), e ainda não existe referência a rebaixar.
    - No worker, uma referência ativa `validated` nunca é substituída: o job fica `ready` e a substituição só vai para o log.
  - **B4:** download com `--match-filter "!is_live & duration <=? 1200"` e `--max-filesize 2G`.
    - O motivo da recusa vem do `pre_process`, que o yt-dlp imprime antes do filtro: "Vídeo longo demais (máximo de 20 minutos)." ou "Transmissões ao vivo e estreias não são aceitas.".
    - Conferido com o binário real: acima do limite, sai com código 0 sem arquivo; dentro dele, baixa.
  - **B5:** o worker relê o job depois de esperar a trava das ferramentas.
  - **I2:** ao abrir, o `resume` apaga só os `*.part` de `<biblioteca>/YouTube/`.
- T-016-07 `review` (Agente 5, 2026-12-05), só o texto. Parte da fila em [16-fila-e-celular.md](../docs/user/16-fila-e-celular.md):
  - montar a fila (nome de 1 a 40, biblioteca ou YouTube, até 100);
  - tabela de estados (preparando, pronta, sem referência, precisa do clipe oficial, falhou);
  - o que o computador faz (remover, reordenar, pular, tocar), Cantar, contagem de 10 s com Cancelar, retomada ao abrir;
  - placar da noite × ranking oficial, com o exemplo do critério (Ana 80 com 2 músicas, Beto 70);
  - Encerrar a noite → Histórico.
  - FAQ: placar sem ranking, sem referência, outro tom, disco cheio.
  - ⏳ Capturas e rótulos reais (onde fica a tela Fila; nome da sessão no Histórico) depois da UI em main.
- T-016-07 `review` (Agente 5, 2026-12-05), com a UI em main (e39d4cf; conferido de novo sobre 2efa051): capítulo 16, parte da fila: Fila no menu do topo; selos reais (Na fila de preparo, Baixando, Preparando, Pronta, Pronta sem nota (treino), Sem referência, Precisa do clipe oficial, Falhou, Cantando agora); botões (Cantar, ↑ Subir, ↓ Descer, Pular, Remover, Escolher clipe oficial, Tentar de novo); fluxo Resultado → Voltar para a fila → Próxima música (10 s, Cantar agora, Cancelar); Placar da noite com as colunas reais; diálogo Encerrar a noite. Capítulos 02 (menu) e 09 (Histórico: modo Fila, Melhor da noite). Capturas: fila; regeneradas menu-principal, inicio-primeira-vez, inicio-pronto. Verificador de links: 17 páginas, 0 problemas. Mídia total: 12,2 MB.
- Agente 5, rodada final sobre main 3db6f2e (UI congelada): todas as capturas do guia regeneradas uma vez (21 grupos ✅, 63 arquivos, 12,3 MB); comportamentos da QA no guia (limite de 20 min, ao vivo/estreias, regras de troca do clipe, referência validada preservada, regras do nome, pulada fora do placar) e a aprovação de administrador do Firewall; CHANGELOG [Unreleased] escrito. Verificador de links: 17 páginas, 0 problemas.
