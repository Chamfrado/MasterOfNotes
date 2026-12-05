# SPEC-018 — Pontuação pela letra (opcional)

Decisão: [ADR-0007](../docs/adr/ADR-0007-lyrics-scoring.md). Contrato: [contracts.md §2.9, §3](../docs/architecture/contracts.md) + `ipc.ts` ("Lyrics scoring"). Modelo de fala: [SPEC-019](SPEC-019-speech-model.md).

## SPEC
- **R1. Letras por música** (`song_lyrics`, migração 005):
  - linhas `{startMs, endMs, text}` em tempo da música;
  - fonte, idioma, status (`experimental`/`validated`), revisão;
  - uma letra ativa por música.

  Na página da música, a seção **Letra** mostra as linhas com o tempo, a fonte e o status, com estas ações:
  - Buscar letra (LRCLIB);
  - Legendas do YouTube (só em músicas do YouTube);
  - Gerar da voz;
  - Colar/Editar;
  - Ajustar tempo (± ms);
  - Trocar a ativa;
  - Validar.
- **R2. LRCLIB.**
  - **Busca:** `GET /api/get?track_name&artist_name&duration` e, se não achar, `/api/search?q=`.
    - Título e artista vêm dos metadados, sem "karaoke/karaokê/playback/instrumental/lyrics/letra/clipe oficial/official video" e sem parênteses ou colchetes de versão. O usuário pode corrigi-los.
    - Exige `settings.lyricsOnline`; sem o aceite, `lyrics_online_off`.
    - Timeout de 15 s e resposta de até 512 KB. Pelo cliente HTTPS do app, mandando só título, artista e duração.
  - **Uso:**
    - só `syncedLyrics` (LRC: várias tags por linha, `[offset:]`, linhas vazias ignoradas);
    - com só `plainLyrics`, o texto segue como colado (R5);
    - `instrumental: true` dá "Esta música não tem letra.".
  - **Ajuste ao vídeo:** o offset global vem da busca em ±30 s (passo de 50 ms) pela maior sobreposição entre as linhas e os trechos com nota da referência ativa. A confiança é a fração das linhas que caem sobre notas.
    - Sem referência, ou com confiança < 0,5: a letra entra `experimental` com o aviso "Confira o tempo da letra".
  - **No job do YouTube:** com o aceite ligado, a busca roda sozinha depois do preparo.
- **R3. Legendas do YouTube:**
  - `yt-dlp --skip-download --write-subs --write-auto-subs --sub-langs "pt.*,en.*" --sub-format vtt`, sempre com os mesmos argumentos de segurança da SPEC-015 R8;
  - o parser VTT tira as tags de palavra e as cues repetidas das legendas automáticas;
  - o tempo é o do vídeo, sem offset.
- **R4. Gerar da voz:** a fala é reconhecida (SPEC-019) na voz separada.
  - **YouTube:** no worker, enquanto a voz está em memória (`JobStage::Lyrics`), só quando nenhuma outra fonte existe.
  - **Biblioteca:** via `generateLyrics` (áudio da WebView, como na SPEC-012).
  - Os segmentos do reconhecedor viram linhas. O idioma é o detectado ou o da letra.
- **R5. Colar/Editar:** uma linha de texto vira uma linha de letra. Os tempos vêm:
  - do alinhamento palavra a palavra (programação dinâmica, com similaridade normalizada) contra a letra temporizada ativa, com interpolação para as palavras sem par;
  - sem letra temporizada, das frases da referência (lacunas ≥ 1,5 s entre notas), na proporção das sílabas (vogais).
- **R6. Modos** (`settings.lyricsScoring`):
  - **off** (padrão).
  - **gate** ("Afinação só vale com a letra certa"): cada nota vale `pontos × acerto da sua linha`. Notas fora de linha contam normalmente.
  - **combined** ("Nota combinada"): `0,7 × nota de afinação + 0,3 × 100 × acerto da letra`.

  O modo só vale se a música tiver letra ativa **e** o modelo de fala estiver instalado. Senão, a execução é só de afinação, com o motivo (`lyricsReason`) no Player.
- **R7. Fim da música:**
  - **Durante a música:** a voz do microfone, reamostrada para 16 kHz na thread de análise (nunca no callback), fica só em memória (no máximo 20 min).
  - **No fim:**
    1. a nota de afinação é calculada;
    2. o reconhecedor roda no buffer, com progresso no Resultado ("Analisando a letra…") e `intra_threads()` sem spinning;
    3. o buffer é descartado;
    4. a execução é gravada.
  - **Falha ou cancelamento:** grava como só afinação (`lyrics_mode = 'off'`), com `lyricsReason`.
  - **Na fila:** "Voltar para a fila" só aparece depois da análise.
- **R8. Acerto da letra** (`scoring-engine::lyrics`, puro, `LYRICS_ALGORITHM_VERSION = 1`):
  - **Normalização:** minúsculas, sem acentos (NFD + remoção das marcas, feito à mão para pt/en/es), só letras e dígitos, palavras separadas por espaço.
  - **Recorte por linha:** o texto reconhecido pelos segmentos que se sobrepõem à janela da linha ± 1 s.
  - **Alinhamento:** alinhamento global entre as palavras esperadas e as reconhecidas. Uma palavra acerta com similaridade Jaro-Winkler/Levenshtein normalizada ≥ 0,75.
  - **Voz ativa:** a linha só pontua se a fração de quadros vozeados do cantor na janela for ≥ 0,3. Isso evita pontos vindos do resíduo de voz da caixa.
  - **Resultado:** `ratio = Σ acertos / Σ palavras`. O resultado por linha (esperado, reconhecido, perdidas) vai para `ScoreResult.lyrics` e é gravado em `metrics_json`.
- **R9. Ranking.**
  - Com letra, a execução só entra no ranking com a chave `CompatKey` + `lyrics_mode` + revisão da letra + `LYRICS_ALGORITHM_VERSION`.
  - Ela só é competitiva com a referência **e** a letra `validated`.
  - O ranking da música tem um seletor de modo: só afinação / afinação com letra / combinada. Só afinação continua como antes.
  - O placar da noite usa a nota final da execução.
- **R10. Privacidade e textos (Lei 14):** Ajustes e o guia explicam o que fica em memória e o que sai do PC (só título, artista e duração, para o LRCLIB).

Critérios:
- **Anti-trapaça:**
  - dada uma voz real cantando a letra (acapella CC), então o acerto fica ≥ 80%;
  - dado "aaa"/"lalala" na melodia certa, então o acerto fica ≤ 15%, e no modo gate a nota fica ≤ 15;
  - dado silêncio com o instrumental e resíduo de voz vazando, então o acerto fica ~0.
- **Fala da letra sem melodia:** o acerto é alto e a nota de afinação é baixa.
- **LRC com introdução diferente:** dado um LRC sintético deslocado 4,2 s, então o offset estimado fica a ±100 ms.
- **Colar texto:** dada uma letra temporizada existente, então os tempos são transferidos e as linhas novas são interpoladas.
- **Ranking:** dadas execuções com letra e sem letra, então os rankings não se misturam.
- **Falha do reconhecedor:** então a execução é gravada como só afinação, com o aviso.
- **Privacidade:** depois de uma execução no modo letra, nenhum arquivo de áudio novo existe em `app_data`.

## PLAN
- **Agente 1:** `lyrics.rs` (CRUD, prioridade, R2 LRCLIB + parser LRC + offset, R3 legendas + VTT, R5 colar/alinhar, comandos) e a etapa `Lyrics` no `jobs.rs`.
- **Agente 2:** R4 (ASR no `prepare.rs` e o comando `generate_lyrics` no `analysis.rs`).
- **Agente 4:**
  - R6–R9: `scoring-engine::lyrics`, `ScoreResult.notes`/`lyrics`, o modo gate no `Scorer`;
  - buffer de 16 kHz + fluxo do fim (`performance.rs`/`live.rs`);
  - `CompatKey`/ranking (`crates/game`, `sessions.rs`);
  - correção do UltraStar (fronteira de palavra e quebra de linha, gravando a letra com `source = ultrastar`).
- **Agente 3:** Ajustes (modos, aceite do LRCLIB, modelo), seção Letra, Resultado, seletor no ranking, selo no Player; fake-backend, E2E, a11y.
- **Agente 5:** guia (capítulo novo, Privacidade, FAQ, CHANGELOG).

## TASKS
| ID | Tarefa | Dono | Status |
|---|---|---|---|
| T-018-10 | `lyrics.rs`: CRUD, prioridade, LRCLIB (busca, LRC, offset), legendas (yt-dlp + VTT), colar/alinhar, comandos; etapa `Lyrics` no job | Agente 1 | done |
| T-018-11 | `scoring-engine::lyrics` + modos + `ScoreResult`; UltraStar com palavras e linhas; goldens | Agente 4 | done |
| T-018-12 | Buffer de 16 kHz + análise no fim + persistência + ranking por modo (`live.rs`, `performance.rs`, `sessions.rs`, `game`) | Agente 4 | done |
| T-018-13 | UI: Ajustes, seção Letra, Resultado, ranking, Player; fake-backend + E2E + a11y | Agente 3 | done |
| T-018-14 | Guia: "Pontuação pela letra", Privacidade, FAQ, CHANGELOG | Agente 5 | done |
| T-018-16 | R4: comando `generate_lyrics` + letra pela voz no job quando não há outra fonte (lacuna achada pelo Agente 5) | Agente 1 | done |
| T-018-15 | Integração + E2E real + anti-trapaça real | Coordenador | done |

## STATUS
- 2026-12-05 — Criada (coordenador). Migração 005 e `ipc.ts` já em `main`.
- 2026-12-05, Agente 1: T-018-10 em `review`. `lyrics.rs`, mais comandos e a etapa no job.
  - **Decisões aprovadas pelo coordenador** (entram no contrato):
    - a letra **manual** nasce `validated`; as outras fontes nascem `experimental`;
    - `shift_lyrics` faz revisão + 1 e volta para `experimental` (igual ao offset da referência);
    - uma fonte nova só desativa uma ativa **validada** se for manual. A busca automática nunca troca uma letra que o usuário validou.
  - **Prioridade:** sem ativa, a nova vira ativa. Com uma ativa não validada, a nova vira ativa se tiver prioridade maior ou igual (empate: vence a mais nova). Editar a manual ativa faz revisão + 1 na mesma versão.
  - **LRCLIB:**
    - Busca: `/api/get`, que exige o artista na API, e, se não achar, `/api/search`. Na busca vale a duração ±3 s: outra versão da música é pior que nada.
    - Títulos "Artista - Música" do YouTube viram artista + título; "VEVO" e "- Topic" saem do artista.
    - Em 429/503 não tenta de novo (o LRCLIB pede para respeitar o `Retry-After`).
    - User-Agent genérico do app (`MasterOfNotes/<versão>`).
  - **Ajuste do LRC:** uma linha de LRC vai até a próxima, então é mais longa que o trecho cantado e a sobreposição simples empata em uma faixa de offsets. Por isso a primeira metade de cada linha conta dobrado. O critério de 4,2 s ±100 ms é testado com as linhas exatas **e** com um LRC em texto analisado pelo `parse_lrc`.
  - **Legendas (desvio do R3, por segurança dos dados):** com `--sub-langs "pt.*,en.*"` + `--write-auto-subs`, o yt-dlp traria uma das cerca de 150 **traduções automáticas** do YouTube (conferido com o binário real em um vídeo CC: legendas digitadas com ids como `pt-EP72…` e automáticas com `en-orig` + traduções).
    - O app primeiro lê `-J`: o idioma original e as chaves das legendas.
    - Depois baixa só a faixa do idioma **original**, se for pt ou en: primeiro a digitada; senão `<lang>-orig`, senão `<lang>`.
    - Nunca baixa tradução.
    - Os argumentos de segurança da SPEC-015 R8 continuam. Anotações como `[Music]` e ♪ saem.
  - **Colar:**
    - Com letra temporizada ativa: alinhamento DP palavra a palavra (Levenshtein normalizado ≥ 0,75) e interpolação entre as âncoras.
    - Sem ela: as linhas se espalham pelas frases da referência (lacuna ≥ 1,5 s) na proporção das vogais.
    - Sem nenhuma das duas: `invalid_input` com orientação.
  - **Job:**
    - Depois do preparo, com o aceite ligado e sem letra ativa, busca no LRCLIB na etapa `JobStage::Lyrics`. O job nunca falha por causa da letra: só registra no log.
    - `add_to_library` passa a gravar a duração dos metadados.
    - `JobStage::Lyrics` foi adicionado no `prepare.rs` (exceção autorizada).
  - **UltraStar:** `lyrics::store_ultrastar` está pronto; o ponto de ligação está comentado em `reference::import`, à espera de `scoring_engine::import_ultrastar_lyrics` (T-018-11).
  - **Tipos locais até o `scoring-engine::lyrics` entrar:** `LyricLine` e `LyricsMode` (em settings), depois `pub use`. A normalização de palavras local troca pelo `normalize` do T-018-11.
- 2026-12-05 — T-018-11 e T-018-12 em `review` (Agente 4, `agent-4/work`).
  - **T-018-11:** `scoring-engine::lyrics` (R8: normalização, janela ±1 s, alinhamento em ordem com Levenshtein normalizada ≥ 0,75, voz ≥ 0,3) + `final_score` gate/combinada. `ScoreResult.notes`/`lyrics` (`serde(default)`; goldens de afinação e `ALGORITHM_VERSION` iguais). `import_ultrastar_lyrics` (palavras e linhas). Goldens sintéticos e critérios anti-trapaça em `tests/lyrics.rs`.
  - **T-018-12:**
    - modo em vigor no `start_performance` (`lyricsMode`/`lyricsReason`);
    - voz a 16 kHz só em memória, nos trechos tocados, ≤ 20 min, via `Capture::start_tapped` na thread de análise;
    - `finish_performance(onLyricsProgress)`: afinação → reconhecedor → descarte → gravação; falha ou cancelamento (`abort_performance`) → só afinação + `lyricsReason`;
    - `CompatKey` + ranking e histórico por modo/revisão/versão; com letra, só é competitiva com a letra `validated`.
  - **Pendente da integração:** `crates/speech` (Agente 2). O reconhecedor fica atrás do trait `Transcriber` (`SPEECH_ENGINE = false`): até lá, toda execução é só de afinação, com o motivo. O reamostrador provisório é linear: não meça a anti-trapaça com ele.
- 2026-12-05 — T-018-13 em `review` (Agente 3, `agent-3/work`):
  - **Ajustes → "Pontuação da letra":** os 3 modos com explicação, o aceite "Buscar letras na internet" (só título, artista e duração saem do PC), o texto de privacidade e o cartão do modelo de fala (tamanho, licença, página, aceite, instalar com progresso, remover). A seção `settings#lyrics` recebe o foco.
  - **Página da música → "Letra":**
    - linhas com tempo, fonte, idioma, versão e selo experimental/validada;
    - Buscar letra (título e artista editáveis, "Música errada?", pede o aceite) e Legendas do YouTube (só YouTube);
    - Gerar da voz (`withSongAudio`, progresso por etapa; sem modelo, leva a Ajustes);
    - Colar/Editar com idioma, Adiantar/Atrasar (ms), Validar e "Outras versões" → Usar esta;
    - aviso "Confira o tempo da letra" quando `offsetConfidence` < 0,5 e a letra ainda não foi validada. Atualiza sozinha com `lyrics://changed`.
  - **Player:** o selo "Modo letra" e o `lyricsReason`. No fim, a tela "Analisando a letra…" com progresso (`onLyricsProgress`) e Esc bloqueado. Só depois vem o Resultado, e por isso "Voltar para a fila" só aparece após a análise.
  - **Resultado:** a composição da nota no modo, o cartão "Letra: X de Y palavras (Z%)" expansível (linhas, ouvido, palavras perdidas, linha sem voz) e o `lyricsReason` quando a análise falha. "Ver ranking" abre no modo da execução.
  - **Ranking:** o seletor "Pontuação" (só afinação / afinação com letra / combinada). O padrão é o modo dos Ajustes.
  - **Testes:** fake-backend com os comandos de letra e de modelo de fala, Vitest e `e2e/lyrics.e2e.ts` (5 cenários, com axe).
- 2026-12-05 — Regra nova do coordenador: o modo letra exige o teste de vazamento aprovado. Sem ele, `lyricsMode` fica off e o `lyricsReason` é "Faça o teste de vazamento (Ajustes) para pontuar pela letra.". Feito na UI (a linha "Exige o teste de vazamento aprovado." em Ajustes), no fake e no E2E (6º cenário).
- 2026-12-05 — T-018-12, fechamento (Agente 4, `agent-4/speech`): o reconhecedor de verdade foi ligado.
  - `live.rs`: `speech::Recognizer` implementa `Transcriber` (só o código primário do idioma: "pt-br" → "pt"; `SpeechError::Cancelled` → cancelado). O modelo carrega da pasta instalada (`speech_model::installed_dir` + `known_speech_models()`, `intra_threads()`) e fica em cache entre execuções. O modo letra entra em vigor quando a configuração aponta um modelo conhecido com todos os arquivos.
  - `performance.rs`: o reamostrador agora é `speech::Resampler16k` (FIR em fluxo). O ~1 ms retido no filtro só desloca o trecho seguinte em ≤ 2 ms.
  - `speech_model.rs`: a lista vem de `speech::known_speech_models()`.
  - Teste `#[ignore]` `real_recognizer_transcribes_a_synthetic_voice`: carrega o modelo real (pasta instalada via `MON_SPEECH_MODEL_DIR`, ou a cópia de medição em `C:/tmp/mon-speech`) e transcreve uma vogal sintética de 4 s. Também confere o cancelamento.
- 2026-12-05 — T-018-14 em `review` (Agente 5, `agent-5/work`). Capítulo novo [17-pontuacao-pela-letra.md](../docs/user/17-pontuacao-pela-letra.md):
  - os modos, os quatro requisitos (referência, letra ativa, modelo de fala, teste de vazamento) e a letra validada para o ranking;
  - a seção Letra: as cinco fontes e a prioridade entre elas, Buscar letra/"Música errada?", legendas (só o idioma original pt/en), Gerar da voz, Colar/Editar, "Confira o tempo da letra", Adiantar/Atrasar, Validar e Outras versões;
  - a análise no fim, o Resultado, o ranking por modo, as regras de comparação e a privacidade.

  Também foram atualizados:
  - os capítulos 12 (memória até o fim, o que fica gravado e os novos usos da internet), 13 (8 perguntas) e 14 (4 termos);
  - os capítulos 03, 05, 06, 07, 09, 10 e 16 e o índice.

  Os textos de UI e os motivos (`lyricsReason`) foram conferidos no código: Settings.tsx, LyricsSection.tsx, lyrics.tsx, Player/Result, `live.rs` e `lyrics.rs`.

  Capturas novas (6 PNG) geradas pelo `e2e/docs` com letras inventadas. `configuracoes` passou a mostrar só o topo, porque a página inteira passa do limite de PNG. A mídia soma 12,7 MB.

  O CHANGELOG [Unreleased] tem o rascunho da 0.3.0.
- 2026-12-05, Agente 1: T-018-16 em `review` (R4, "Gerar da voz").
  - **Comando `generate_lyrics`:** mesma trava e mesmo token/cancelamento do `generate_reference`. Faz a separação (`intra_threads`), depois a voz → 16 kHz → o reconhecedor **único** do app (cache do `live.rs`, via `with_recognizer`). As etapas são separating → recognizing → saving.
  - **Saída:** sem voz ou sem texto → `null`. Grava como `auto`/`experimental` com o idioma detectado (nunca há dica de idioma nem texto esperado). Fica ativa só se não houver outra fonte, pela regra do `store`.
  - **Job:** na etapa `Lyrics`, se o LRCLIB não achou (ou o aceite está desligado), a música não tem letra e o modelo está instalado, ele reconhece a voz que o preparo guardou em memória. Para isso, `Prepared::Voice` ganhou `vocals` (movido, sem cópia). A voz é descartada no fim da etapa, sempre. O job nunca falha por causa da letra.
  - **Privacidade:** a voz e a cópia de 16 kHz são descartadas antes de gravar; nenhum arquivo de áudio (teste confere a pasta).
  - **Alterações combinadas fora dos meus arquivos:**
    - `prepare.rs` (Agente 2): o campo `vocals`;
    - `live.rs` (Agente 4): `Transcriber::transcribe_detecting` (com implementação padrão; o `Recognizer` real devolve o idioma), `load_recognizer`/`with_recognizer` `pub(crate)`, e o `finish_lyrics` passa a usar o `with_recognizer` (mesmo comportamento).
  - **Testes:**
    - `Transcriber` falso: gravação, prioridade, vazio → `None`, cancelado/falha, pasta sem arquivo novo;
    - cache compartilhado;
    - `#[ignore]` real (modelo fixado + ONNX Runtime) com voz sintética: a cadeia inteira rodou em 1,2 s.
    - A detecção de idioma com fala real **não** foi exercitada.
- 2026-12-05, Agente 1: T-018-16b. O cantor tem prioridade sobre o job.
  - **Antes de começar:** o job não começa a reconhecer enquanto houver apresentação ao vivo com o modo letra, ou a análise do fim dela (`LiveState::lyrics_busy`). Ele espera checando a cada 200 ms e respeita o cancelamento do job.
  - **Durante o reconhecimento:** o `finish_lyrics` liga a flag `preempt` (RAII) antes de pegar o reconhecedor, e o reconhecimento do job usa como cancelamento "cancel do job OU preempt". Preemptado, a etapa da letra é abandonada (só log, sem nova tentativa); o "Gerar da voz" continua disponível.
  - **Teste:** com um `Transcriber` falso que gira até ser cancelado, o `finish_lyrics` pega o lock na hora. Sem o preempt, o mesmo teste falha mostrando os 10 s de espera.
  - **Achado no caminho:** se o reconhecedor entrasse em pânico, o vigia do cancelamento prendia o job para sempre. Agora ele termina por um guard de drop.
- 2026-12-05, Agente 1: correções da QA independente da v0.3.0 (branch `agent-1/qa-fixes`).
  - **#1 (LRC hostil):**
    - o `parse_lrc` guarda cada texto uma vez, já cortado em `MAX_LINE_CHARS`;
    - aceita no máximo 64 carimbos por linha e `4 × MAX_LINES` no total;
    - acha o próximo carimbo por ordenação + dedup + busca binária;
    - os carimbos de palavra (`<mm:ss>`) saem em tempo linear (o `>` só é procurado nos 16 bytes seguintes).
    - Teste: ~500 KB, com linhas de 4.000 tags + 40 KB de texto, 30 mil carimbos iguais e 20 mil `<`. Roda em < 1 s, com a saída limitada.
  - **#4 (idioma):**
    - toda letra gravada sem idioma (LRCLIB, UltraStar, colada) recebe pt/en/es inferido pelas palavras funcionais do texto;
    - a inferência só vale com ≥ 3 acertos e mais que o dobro do 2º idioma; senão fica `null`;
    - é metadado, não prompt (ADR-0007);
    - o UltraStar lê o `#LANGUAGE` (nome em inglês ou nativo, CP1252 incluído) e tem precedência sobre a inferência.
  - **#5:** o `set_offset` de uma referência UltraStar desloca junto a letra ativa `ultrastar` da música pela diferença de offset (revisão + 1, volta a `experimental`). Os comandos de importar e de offset emitem `lyrics://changed`. Uma letra de outra fonte não se move.
  - **#6:** com `lyrics_busy()` (cantor no modo letra ou análise do fim), o job **pula** o reconhecimento pela voz (só log), sem esperar. A música B fica tocável na hora. A preempção durante o reconhecimento continua.
  - **#13:** o `[offset:]` do LRC é limitado a ±24 h.
  - **#14:** uma cue VTT depois de 24 h é descartada antes do `as u32`, e o fim é limitado a 10 s após o início.
  - **#16:** se a gravação da letra do UltraStar falhar, o erro vai para o log e o import devolve a referência.
  - **Fora dos meus arquivos:** só o teste do pulo em `live.rs`, que substituiu `background_recognition_waits_for_the_singer`.
- 2026-12-05, Agente 3: itens da QA independente (T-018-13, `agent-3/lyrics-skip-analysis`).
  - **#15:** a tela "Analisando a letra…" ganhou o botão **Pular análise da letra**. Ele chama `abortPerformance()`. O backend cancela a análise e grava a apresentação só com a nota de afinação, com o `lyricsReason` "A análise da letra foi cancelada…", que aparece no Resultado.
    - O fake agora age como o `live.rs`: durante a análise, o abort só cancela a análise e não descarta a apresentação.
    - Testes: um teste unitário no Player e um E2E novo (com axe).
  - **#18:**
    - O texto de uso da internet (dica em Ajustes → Atualizações e card da Home) passou a dizer "O app só usa a internet quando você pede ou liga a opção (YouTube, busca de letras, modelo de fala)".
    - A origem do modelo de fala deixou de ser "o site oficial". Agora diz: conversão ONNX da onnx-community no Hugging Face (pesos da OpenAI, licença MIT).
- 2026-12-05, Agente 5: guia do usuário depois da QA da v0.3.0 (T-018-15, `agent-5/qa-docs`).
  - Caps. 02, 10, 12 e 13: "só usa a internet quando você pede ou liga a opção"; LRCLIB sozinho no preparo, com o aceite ligado; origem do modelo de fala (onnx-community no Hugging Face).
  - Cap. 17 + FAQ: **Pular análise da letra**; a fila pula a letra pela voz com alguém cantando no modo letra; idioma deduzido (pt/en/es, `#LANGUAGE`); a letra do UltraStar segue o offset (também no cap. 05); novos limites (refrão repetitivo, Festa/Desafio); regras de comparação (ordem, cada palavra ouvida uma vez, palavras a mais custam), sem números.
  - Capturas refeitas: inicio-primeira-vez, letra-ajustes, letra-analisando. CHANGELOG [Unreleased] atualizado.
- 2026-12-05 — Correções da QA independente da v0.3.0 (Agente 4, `agent-4/qa-fixes`). `LYRICS_ALGORITHM_VERSION` continua 1, porque a v1 nunca foi publicada.
  - **#2 (cantor honesto):** a voz ativa da linha passa a ser medida do início da primeira nota ao fim da última nota da linha (nota = linha que contém o ponto médio). Só a linha sem nota usa o trecho inteiro. Uma linha de LRC seguida de pausa instrumental não fica mais abaixo de 0,3, e no gate as notas dela mantêm os pontos. É o mesmo trecho que a varredura de vazamento (`lyrics_voiced_gate_evidence`) já media.
  - **#3 (anti-trapaça):**
    - um alinhamento só para a música inteira (LCS): as palavras esperadas, em ordem de linha, contra as reconhecidas, em ordem de tempo;
    - cada palavra reconhecida acerta uma vez só, e os pares nunca se cruzam;
    - um par só vale se o segmento da palavra reconhecida tocar a janela de ±1 s da linha esperada;
    - a palavra reconhecida que sobra é extra da linha mais próxima (pelo tempo estimado dentro do segmento);
    - cada extra além de metade das palavras da linha (arredondada para cima) cancela um acerto.
  - **#7 (Lei 14):** o `metrics_json.transcript` guarda só os segmentos que tocam alguma linha ±1 s (`scoring_engine::scored_segments`). Teste: recalcular com o que foi guardado dá o mesmo resultado.
  - **#8:** no buffer de 16 kHz, cada trecho de 10 ms abaixo do noise gate (`noise_floor + gate_margin`, o mesmo da afinação) vira zero, a não ser nos 150 ms seguintes a um trecho acima do gate. Esse tempo de espera protege o fim das palavras.
  - **#10:** numa música com mais de 20 min, as linhas que terminam depois do fim do buffer ficam fora da pontuação. No gate, as notas delas contam normalmente.
  - **#12:** os números por extenso (pt/en: 0–20 e as dezenas) comparam como dígitos ("dois" = "2"). A normalização mostrada em "Faltou" não muda. Compostos ("vinte e dois" × "22") continuam errando.
  - **Testes (goldens novos):** linha de LRC de 10 s, que agora pontua; spam de stopwords nas 4 linhas (ratio 0); letra em ordem inversa num segmento só (3/18 = 0,17, e a ordem certa no mesmo segmento dá 1,0); uma palavra paga uma linha só; poucos extras não custam nada; a janela impede que uma palavra pague outra linha; números; transcrição filtrada; gate de ruído; corte de 20 min. O refrão ×3 honesto continua 21/21, e os goldens antigos não mudaram.
  - **Mutação:** cada uma de 6 regressões introduzidas de propósito (sem penalidade de extras, voz ativa na linha inteira, sem restrição de janela, sem corte de 20 min, transcrição inteira, sem gate) derruba um teste.
  - **Limites conhecidos:**
    - quem canta o número certo de palavras curtas comuns na linha ainda pode acertar algumas delas (parecido com cantar parte da letra);
    - o gate não olha para a frente, então uma consoante fraca antes da primeira vogal de uma palavra pode ser cortada;
    - #11, #9 e #17 ficaram como o coordenador decidiu.
  - **Contrato:**
    - `score_lyrics(lines, recognized, notes: &[NoteScore], voiced)` ganhou `notes` (= `ScoreResult::notes`);
    - entrou `scored_segments(lines, recognized)`.
- 2026-12-05, Agente 3 (`agent-3/lyrics-extra-words`), QA v0.3.0 #3:
  - Na linha do cartão da letra no Resultado, quando `extraWords` passa de metade das palavras da linha, aparece "Palavras a mais: N (tiram pontos)".
  - Assim, um "X de Y" menor que Y − |Faltou| fica explicado.
  - O fake devolve `extraWords: 0`.
  - Testes: Vitest, uma linha dentro da tolerância e outra acima.
- 2026-12-05 — `extraWords` (Agente 4, `agent-4/extra-words`): `LyricsLineResult.extra_words` (`#[serde(default)]`, `extraWords` no JSON) = as palavras reconhecidas sem par que foram contadas para a linha. São as mesmas que a penalidade do #3 usa. Linha gravada antes do campo lê 0. Testes: spam (≥ 10 extras por linha), extras honestos [2, 2, 0, 0] e serde (nome e valor padrão).
- 2026-12-05, Agente 3 (`agent-3/qa-n3b-n7`), re-QA da v0.3.0 (T-018-15):
  - **N3-B:** "Palavras a mais" só aparece em linha vozeada. Numa linha não vozeada, o "extra" é vazamento da voz-guia e não tira pontos.
  - **N7:** "Pular análise da letra" só aparece depois da primeira mensagem de progresso do `finish_performance`. O `whisper.rs` manda `progress(0.0)` antes da primeira janela.
    - Um abort que chegasse ao Rust antes de o finish pegar a apresentação a descartaria inteira (`no_performance`).
  - **Testes:** Player.test e Result.test. Sem as correções, os dois falham (conferido).
- 2026-12-05, Agente 1: re-QA N4 (T-018-15). A letra UltraStar não perde mais linhas com o offset.
  - **Antes:** o `set_offset` aplicava o `lyrics::shift` na letra gravada. As linhas empurradas para antes de 0 se perdiam, e uma falha do shift deixava a letra fora de sincronia.
  - **Agora:**
    - a letra `ultrastar` fica gravada no tempo do arquivo e é lida com o offset da referência UltraStar mais recente da música (`lyrics::SELECT`), como as notas da referência;
    - o `set_offset` só faz revisão + 1 e volta a letra a `experimental`, sem erro possível no caminho;
    - um ajuste manual por cima (`shift_lyrics`) é gravado de volta no tempo do arquivo e sobrevive às mudanças de offset;
    - o `live.rs` passa a ler a letra ativa por `lyrics::active`, para que a pontuação veja o mesmo offset.
  - **Teste:** offset −10 s mostra só a linha que sobra; de volta a 0, as linhas e a versão são as originais. Também cobre o ajuste manual por cima e uma letra manual, que não se move. A contraprova (sem o offset na leitura) falha.
- 2026-12-05 — Re-QA N1, N2 e N6 (Agente 4, `agent-4/reqa`, T-018-15). `LYRICS_ALGORITHM_VERSION` continua 1.
  - **N1 (limite):** `score_lyrics` tem tempo e memória limitados para qualquer entrada.
    - **Limites:** até 8 000 palavras reconhecidas (em ordem de tempo); as linhas, em ordem, enquanto as esperadas forem ≤ 4 000 e o custo das comparações ≤ 10 M. O custo é Σ (letras + 1) × (letras + 1) por par comparado, o que o Levenshtein paga. Uma música de 4 min custa ~0,2 M.
    - **Linhas além do limite:** não pontuam (`wordsTotal` 0, como o `full_until`). No gate, as notas delas contam normalmente.
    - **LCS:** agora esparsa (LIS sobre os pares candidatos), O(pares · log) e sem a tabela n × m. O laço L × n por linha saiu (as palavras de cada linha são uma faixa contígua), e o texto "Ouvido" ficou limitado a 500 caracteres.
    - **Medido:** 2 000 linhas × 150 palavras de 1 letra contra 3 000 reconhecidas, tudo na mesma janela: 0,7 s em debug, 0,19 s em release, pico de 50 MB. A mesma forma com palavras de 40 letras: 10 ms em debug, 13 MB.
  - **N2:**
    - (a) só os extras além das faltas da linha contam para a penalidade, porque a palavra trocada já é uma falta;
    - (b) cada palavra reconhecida tem o tempo interpolado dentro do seu segmento e só conta para as linhas cuja janela ±1 s contém esse tempo. Isso vale para os pares, os extras, o "Ouvido" e o `scored_segments`, que guarda só os segmentos com alguma palavra numa janela.
    - O `extraWords` mantém o formato: as palavras reconhecidas sem par contadas para a linha.
  - **N6:** o `finish_performance` levanta o `preempt` antes de tirar a execução de `running`, sob o mesmo lock (`take_for_finish`), e só quando a execução tem letra.
  - **Testes:**
    - troca de palavra (1 certa + 3 trocadas = 1 acerto, 3 extras);
    - comentário depois da linha (segmento de 2,5–8 s): 3/3, 0 extras, e não é guardado;
    - janela por palavra (±10 ms nas bordas);
    - os dois casos hostis (`tests/lyrics_bounds.rs`, com alocador que mede o pico);
    - spam 0; ordem inversa 2/18; refrão ×3 21/21; goldens antigos iguais.
  - **Mutação:** sem (a), sem a faixa por janela e sem os limites (o teste hostil não termina), cada um derruba um teste.
  - **Sem teste automático:**
    - o N6 precisa de microfone para montar um `Running`, e foi conferido por leitura;
    - a interpolação de (b) pode tirar a última palavra de uma linha quando um único segmento cobre a linha e uma pausa longa depois dela. Isso ainda não foi medido com canto real.
- 2026-12-05, Agente 3 (`agent-3/qa-n3b-n7`, depois do N2 do Agente 4), T-018-15:
  - **O que mudou:** "Palavras a mais" passou a seguir a regra líquida do `scoring_engine::lyrics`. A frase aparece quando `max(0, extraWords − missed.length) > ceil(wordsTotal/2)` e a linha foi vozeada.
  - **Número mostrado:** N é o valor líquido, porque uma palavra trocada já aparece em "Faltou".
  - **Teste:** "1 certa e 3 trocadas" (extraWords 3, 3 faltas) não mostra a frase. Com a regra antiga, o teste falha (conferido).
- 2026-12-05 — Coordenador: integração fechada para a v0.3.0.
  - QA independente feito, com re-revisão: os 18 achados estão corrigidos ou aceitos, e os N1–N7 foram corrigidos ([qa-v0.3.0.md](../docs/testing/evidence/qa-v0.3.0.md)).
  - E2E real: o cenário 4b não foi refeito, por decisão do proprietário ([e2e-v0.3.0-lyrics.md](../docs/testing/evidence/e2e-v0.3.0-lyrics.md)).
  - Todas as tarefas estão `done`.
