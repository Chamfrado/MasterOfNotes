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
| T-018-10 | `lyrics.rs`: CRUD, prioridade, LRCLIB (busca, LRC, offset), legendas (yt-dlp + VTT), colar/alinhar, comandos; etapa `Lyrics` no job | Agente 1 | todo |
| T-018-11 | `scoring-engine::lyrics` + modos + `ScoreResult`; UltraStar com palavras e linhas; goldens | Agente 4 | todo |
| T-018-12 | Buffer de 16 kHz + análise no fim + persistência + ranking por modo (`live.rs`, `performance.rs`, `sessions.rs`, `game`) | Agente 4 | todo |
| T-018-13 | UI: Ajustes, seção Letra, Resultado, ranking, Player; fake-backend + E2E + a11y | Agente 3 | review |
| T-018-14 | Guia: "Pontuação pela letra", Privacidade, FAQ, CHANGELOG | Agente 5 | todo |
| T-018-15 | Integração + E2E real + anti-trapaça real | Coordenador | todo |

## STATUS
- 2026-12-05 — Criada (coordenador). Migração 005 e `ipc.ts` já em `main`.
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
