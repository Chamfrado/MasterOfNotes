# SPEC-020 — Voz guia

Decisão: [ADR-0008](../docs/adr/ADR-0008-guide-vocal-tv-screen.md). Contrato: [contracts.md §2.11, §3](../docs/architecture/contracts.md) + `ipc.ts` ("Guide vocal").

## SPEC
- **R1. Armazenamento** (migração 006):
  - arquivo `app_data/guides/<song_id>.m4a`, AAC mono a 96 kbps (ffmpeg, `tools.rs`);
  - `songs.guide_offset_ms` = tempo do vídeo (ms) onde cai a amostra 0 da voz (NULL = sem voz guia):
    - 0 na biblioteca e no YouTube com voz;
    - no karaokê + clipe oficial, o deslocamento do clipe (o mesmo `offset_ms` da referência gerada);
  - gravação atômica (`.tmp` → renomear) e coluna gravada só depois do arquivo;
  - uma música que some da biblioteca mantém a voz guia, como mantém o histórico.
- **R2. Quando a voz guia é gerada:** sempre que a separação roda numa música com voz.
  - Job do YouTube, nos dois caminhos (SPEC-016 R3/R4). No caminho do clipe, `ClipReference` passa a carregar a voz.
  - "Gerar automaticamente" (SPEC-012) e "Gerar da voz" (SPEC-018 R4) da biblioteca.
  - Falhar ao gravar a voz guia **nunca** derruba a referência nem a letra: vai para o log.
- **R3. "Preparar voz guia" sob demanda** (`prepare_guide_vocal`), para músicas sem voz guia:
  - **biblioteca:** o token do `uploadSongAudio` (o mesmo áudio do "Gerar automaticamente");
  - **YouTube:** baixa de novo `reference_source_url` (karaokê + clipe) ou `source_url` para `downloads/`, separa e grava. Link morto → `video_unavailable` com a mensagem "O vídeo de origem não está mais disponível no YouTube.";
  - progresso por `Channel`, cancelável;
  - usa a mesma trava do `AnalysisState` (`busy` se houver outra geração). Não roda junto com o modo letra ao vivo (`lyrics_busy`);
  - sem as ferramentas do YouTube → `tools_not_installed` (a UI oferece instalar, com o aceite de sempre);
  - sem voz na música → `no_voice`, nada gravado.
- **R4. Apagar:**
  - `delete_guide_vocal(songId)` apaga o arquivo e zera a coluna;
  - `delete_all_guide_vocals()`;
  - `get_guide_vocal_usage()` → `{count, bytes}` para Ajustes.
- **R5. Tocar:**
  - `get_guide_vocal(songId)` devolve os bytes (`tauri::ipc::Response`) → Blob URL num `<audio>` oculto. O protocolo de assets continua só na pasta da biblioteca (Lei 09).
  - O `<audio>` espelha play/pause/seek do `<video>`. A cada tick do rVFC (250 ms), se `|audio.currentTime − (video − guideOffset)| > 50 ms`, reposiciona.
  - Antes do início da voz (vídeo < guideOffset) fica em silêncio.
- **R6. Ajuste da referência:** slider **"Voz guia"** (0–100%, estado local, começa em 50%) no alinhamento (`AlignPreview`) e na captura cantada (`SingCapture`). Sem voz guia, aparece o botão "Preparar voz guia".
- **R7. Player:** slider **"Voz guia"** ao lado do volume.
  - **Sempre começa em 0** em cada música e não é salvo.
  - Na 1ª vez acima de 0, numa execução competitiva, pede confirmação: "Com a voz guia, esta vez vira treino e não entra no ranking.".
  - Atalho: G liga e desliga (50%/0).
- **R8. Treino:**
  - `sync_performance(.., guide: bool)`: a 1ª chamada com `true` faz `competitive = false`, com o motivo "Voz guia ligada: esta vez é treino.";
  - ordem do motivo: busca → voz guia → áudio faltando;
  - a análise da letra é pulada (`lyricsReason`: "Com a voz guia ligada, a letra não é analisada.").
- **R9. Sincronia medida** (T-020-02): um clique sintético codificado pelo mesmo caminho (ffmpeg → AAC → `<audio>`) contra o `<video>`.
  - O atraso inicial do AAC (priming), se for constante, é compensado em `guide_offset_ms` na gravação.
  - Meta: |erro| ≤ 30 ms, com deriva ≤ 50 ms em 5 min.

Critérios:
- **Ida e volta:** dado um sinal sintético de 10 s, quando codificado e lido, então a duração bate ±25 ms e `guide_offset_ms` é o esperado.
- **Atomicidade:** dado um ffmpeg que falha, então nenhum arquivo nem coluna ficam pela metade.
- **Treino:** dada uma execução competitiva, quando `sync_performance(guide=true)`, então o resultado sai treino com o motivo da voz guia, e o modo letra é pulado.
- **Volume no Player:** dada uma música aberta no Player, então a voz guia começa em 0, e a confirmação aparece na 1ª subida.
- **Deriva:** dado um `<audio>` 120 ms atrasado, então o próximo tick o reposiciona.

## TASKS
| ID | Tarefa | Dono | Status |
|---|---|---|---|
| T-020-01 | `guide.rs` (codificar, gravar atômico, ler bytes, apagar, uso) + ganchos em `analysis.rs`/`prepare.rs` + `prepare_guide_vocal` | Agente 2 | review |
| T-020-02 | Medição da sincronia do AAC + compensação do priming | Agente 2 | review |
| T-020-03 | Teste da migração 006; gancho do guia no `jobs.rs` (dois caminhos) | Agente 1 | review |
| T-020-04 | `sync_performance(guide)` → treino + pular a letra | Agente 4 | review |
| T-020-05 | UI: `useGuideVocal`, sliders (Reference/Player), confirmação, Preparar/Apagar, uso em Ajustes, fake + testes | Agente 3 | todo |
| T-020-06 | Guia: "Voz guia", Privacidade, CHANGELOG | Agente 5 | todo |

## STATUS
- 2026-12-05 — Criada (coordenador), no plano aprovado da v0.4.0.
- 2026-12-05 — T-020-01 em review (Agente 2):
  - `guide.rs`: comandos, gravação atômica, ganchos de `analysis.rs`, `ClipReference.vocals`.
  - Os ganchos de `analysis.rs` pulam músicas do YouTube e músicas que já têm voz guia.
  - Testes: ida e volta com o ffmpeg real (duração e pulso +0,0 ms); um ffmpeg que falha não grava nada.
- 2026-12-05 — T-020-02 em review (Agente 2):
  - O priming do AAC é descartado pelo WebView, então não há compensação.
  - Ao vivo: 0,0 ms em 5 min com uma busca, e +8,7 ms quando a voz começa no meio do vídeo ([performance.md §g](../docs/testing/performance.md)).
- 2026-12-05, Agente 1: T-020-03 em `review`.
  - **Teste da migração 006:** banco da 0.3.0 (v5, com letra e execução no modo letra) → v6.
    - as mesmas linhas, com `songs.guide_offset_ms` = NULL;
    - `.bak-v5` igual ao banco antes da migração;
    - a coluna aceita 0, valores negativos e NULL;
    - reabrir a v6 não faz novo backup.
  - **Gancho no `jobs.rs`** (`Ctx::save_guide` → `guide::save`, fora da trava do banco; falha = `log::warn`, o job segue) nos três caminhos com voz:
    - vídeo novo com voz → offset 0, depois do `add_song` (o id da música só existe ali);
    - música já na biblioteca sem original (retry) → offset 0;
    - karaokê + clipe → `ClipReference.vocals` com `offset_ms` do clipe, **só** quando o clipe passa no teste de confiança e de offset. Com `MSG_MISMATCH`, nada é gravado, porque o offset não vale.
  - A voz guia é gravada antes da etapa da letra, que reusa os mesmos vocais (`&[f32]`, sem cópia).
  - **Testes:** `cargo test -p master-of-notes` 193 passed, 0 failed; clippy e fmt ok. O gancho não tem teste automático: o `guide::save` exige o `AppHandle` real. Fica para o E2E real de um job.
- 2026-12-05 — T-020-04 (Agente 4), entregue para revisão:
  - `sync_performance(.., guide)`: a 1ª chamada com `true` torna a execução treino (`performance.rs` `Session::guide`);
  - o motivo `REASON_GUIDE` entra depois do da busca e antes do do áudio faltando;
  - numa execução com letra, a voz de 16 kHz é descartada na hora (`lyricsReason` = `REASON_GUIDE_LYRICS`); a afinação continua pontuada;
  - o fake (`e2e/fake-backend.ts`) segue a mesma regra;
  - teste: `guide_vocal_makes_training_after_the_seek_reason_and_skips_lyrics`.
