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
  - **YouTube:** baixa de novo `reference_source_url` (karaokê + clipe) ou `source_url` para `downloads/`, separa e grava. Link morto → `video_unavailable` com a mensagem "O vídeo de origem não está mais disponível no YouTube.". No karaokê + clipe, o clipe passa pelo mesmo teste de confiança e de offset do job (`prepare::clip_matches`). Se não passa → `clip_mismatch` ("Não deu para alinhar o clipe com o vídeo de karaokê: a voz guia não foi gravada."), e nada é gravado (QA v0.4.0 Q3);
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
| T-020-01 | `guide.rs` (codificar, gravar atômico, ler bytes, apagar, uso) + ganchos em `analysis.rs`/`prepare.rs` + `prepare_guide_vocal` | Agente 2 | done |
| T-020-02 | Medição da sincronia do AAC + compensação do priming | Agente 2 | done |
| T-020-03 | Teste da migração 006; gancho do guia no `jobs.rs` (dois caminhos) | Agente 1 | done |
| T-020-04 | `sync_performance(guide)` → treino + pular a letra | Agente 4 | done |
| T-020-05 | UI: `useGuideVocal`, sliders (Reference/Player), confirmação, Preparar/Apagar, uso em Ajustes, fake + testes | Agente 3 | done |
| T-020-06 | Guia: "Voz guia", Privacidade, CHANGELOG | Agente 5 | done |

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
- 2026-12-05, Agente 3: T-020-05 em `review` (`agent-3/work`).
  - **`src/player/guide.ts`:**
    - `useGuideVocal(video, song, volume)`: um `<audio>` oculto com o Blob URL do `getGuideVocal`, carregado uma vez por música e revogado ao sair;
    - `syncGuide`, uma função pura: espelha play/pause/seek, reposiciona quando a deriva passa de 50 ms (no rVFC a cada 250 ms) e fica em silêncio antes de `guideOffsetMs`, depois do fim e com MediaError.
  - **Player:** slider "Voz guia (G)" ao lado do volume, só quando a música tem voz guia.
    - Começa em 0 e não é salvo.
    - Na 1ª subida numa execução competitiva, pede confirmação.
    - G alterna entre 50% e 0.
    - O `syncPerformance(.., guide)` vai também na hora da 1ª subida. Depois disso a vez fica treino, mesmo que o volume volte a 0.
  - **Reference:** "Voz guia" local, a 50%, no alinhamento e na captura cantada. Sem voz guia, aparece "Preparar voz guia".
  - **Página da música:** cartão "Voz guia" com "Apagar voz guia" ou "Preparar voz guia".
    - Biblioteca: o upload do áudio, como no "Gerar automaticamente". YouTube: token null.
    - Progresso por etapa. "Cancelar" (e sair da tela) chama `cancelGenerateReference`.
    - `tools_not_installed` → "Instalar as ferramentas" (Ajustes → YouTube).
  - **Ajustes:** cartão "Voz guia" com o total (N músicas, X MB) e "Apagar todas", com confirmação.
  - **Fake:** bloco "SPEC-020 guide vocal (Agente 3)". O `sync_performance(guide)` é do Agente 4.
  - **Testes:** Vitest (guide, Player, Reference, SongDetails, Settings) e `e2e/guide-vocal.e2e.ts` (5 cenários, com axe).
- 2026-12-05 — Agente 5 (T-020-06, `agent-5/v040-docs`): rascunho do guia pela spec, com o cap. 18 "Voz guia", Privacidade (cap. 12), FAQ, glossário, caps. 05/06/15 e CHANGELOG [Unreleased]. Faltam as capturas e a conferência dos rótulos com a UI do Agente 3.
- 2026-12-05, Agente 5: T-020-06 em `review` (`agent-5/v040-docs`).
  - Rótulos e mensagens conferidos com a UI e o Rust em main (dfe4d0b): página da música (cartão **Voz guia**, etapas do preparo, **Tentar de novo**, **Instalar as ferramentas**), mensagens `tools_not_installed`, `model_not_installed`, `no_voice` e `busy`, **Voz guia (G)** no player, **Ligar a voz guia?**, Ajustes (*N músicas, X MB.*, **Apagar todas**).
  - Capturas novas: `voz-guia-preparar`, `voz-guia-referencia`, `voz-guia-confirmar`, `ajustes-voz-guia`; `cantar-controles` refeita com **Voz guia (G)**.
  - Faixa das notas e linha da letra no cap. 06. Rascunhos removidos (caps. 13, 18, CHANGELOG).
- 2026-12-05 — Coordenador: E2E real ([e2e-v0.4.0.md](../docs/testing/evidence/e2e-v0.4.0.md)).
  - Gerada com a referência, apagar, preparar (cancelar e completo), uso e sincronia no Player (deriva final de 9 ms depois de uma busca): todos ✅.
  - O único áudio em disco é `guides/<id>.m4a`.
  - Não exercitados no app real: o motivo de treino da voz guia (coberto pelo teste Rust e pelo fake) e o gancho do job do YouTube.
  - Guia do usuário integrado (T-020-06, 9e2d3f9).
- 2026-12-05, Agente 3: correções de UI do QA v0.4.0 em `review` (`agent-3/qa-v040`).
  - **Q6:** a voz guia acompanha o `playbackRate` do vídeo (evento `ratechange`), por causa do menu de velocidade no alinhamento.
  - **Q11:** uma voz guia que não toca (`play()` rejeitado, fora `AbortError`, ou `error` no `<audio>`) para de vez: sem novas tentativas, sem slider, com o aviso "A voz guia não pôde tocar neste computador.", e nunca vira treino (nem pela barra remota).
  - **`clip_mismatch`:** o cartão mostra a mensagem do Rust sem o botão de instalar (caso no Vitest).
  - **Q10:** o preparo é cancelado quando a TV começa a cantar (ver SPEC-021).
- 2026-12-06 — Coordenador: integrado e **publicado na v0.4.0** (tag 45970a2). Todas as tarefas `done`.
- 2026-12-06 — T-022-20 (Agente 2): voz guia gravada de voz real separada (acapellas CC + acompanhamento sintético, 13,9 min), AAC → decodificação do ffmpeg: 0,00 ms contra a voz original em todas as janelas de 10 s (meta 30 ms); a separação também 0,00 ms. Teste ignorado `guide::tests::real_separated_voice_stays_in_sync`. Limite conhecido: o modelo de separação trata instrumento com vibrato de voz como voz (notas falsas na referência gerada); aviso no guia (caps. 05 e 13).
