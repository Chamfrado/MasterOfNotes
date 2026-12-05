# SPEC-019 — Reconhecimento de fala offline (modelo)

Decisão: [ADR-0007](../docs/adr/ADR-0007-lyrics-scoring.md). Contrato: [contracts.md §2.10](../docs/architecture/contracts.md) + `ipc.ts` ("Speech recognition model"). Usado pela [SPEC-018](SPEC-018-lyrics-scoring.md).

## SPEC
- **R1. Escolha por medição** (T-019-01). Candidatos: whisper-base e whisper-small multilíngues, em fp32 e quantizado, export ONNX com encoder + decoder com cache KV. Medidos com acapellas reais CC BY, em pt e en, nunca commitadas:
  - acerto de palavras em voz limpa e em voz separada;
  - tempo de 3 min com `intra_threads()`;
  - memória de pico, sozinho e com a separação em paralelo;
  - anti-trapaça.

  A decisão fica em `docs/testing/speech-model.md`, com URLs + SHA-256 fixados.
- **R2. Instalação pelo app**, no padrão do `tools.rs`:
  - aceite obrigatório (`terms_not_accepted`);
  - download HTTPS com progresso;
  - tamanho + SHA-256 conferidos antes de usar;
  - troca atômica em `app_data/models/speech/<id>/`, sem nada pela metade;
  - grava `settings.speechModel`; "Remover" apaga a pasta e a configuração.
- **R3. `crates/speech`**, puro Rust + `ort`, reaproveitando o `environment()` do `song-analysis`:
  - **Áudio:** reamostrador 44,1/48 kHz → 16 kHz (FIR passa-baixa + interpolação) e log-mel de 80 bandas idêntico ao do Whisper.
  - **Decodificação:** greedy, com tokens de timestamp, idioma forçado ou detectado (`detect_language`), decodificação BPE de bytes, janelas de 30 s e supressão de alucinação por `no_speech_prob` e compressão.
  - **Sessão:** `with_intra_threads(intra_threads())`, `with_intra_op_spinning(false)`, sem arena.
  - **API:** `Recognizer::load(dir) -> Result`; `transcribe(&self, pcm16k, lang: Option<&str>, progress, cancel) -> Result<Transcript{language, segments: Vec<Segment{start_ms, end_ms, text}>}>`.
  - **Sem viés:** nunca usar texto esperado como prompt.
- **R4. Desempenho (Lei 08):**
  - nada roda durante a captura: a análise só acontece no fim da música ou no preparo;
  - meta: 4 min de voz analisados em ≤ 30 s com 3 threads, na máquina de referência, com a fila preparando em paralelo;
  - medido e registrado em `docs/testing/performance.md`.

Critérios:
- **Mel:** dado um trecho sintético, então o log-mel bate com a referência do Whisper (tolerância de 1e-3).
- **Reamostragem:** dada uma senoide de 1 kHz a 48 kHz, então a saída de 16 kHz tem a mesma frequência, sem alias acima de 8 kHz.
- **Hash:** dado um modelo baixado com hash errado, então ele é recusado e nada fica instalado.
- **Acapella CC:** o acerto de palavras fica no valor medido na T-019-01 (teste `#[ignore]` local).

## TASKS
| ID | Tarefa | Dono | Status |
|---|---|---|---|
| T-019-01 | Spike: protótipo + medição + escolha do modelo (`docs/testing/speech-model.md`) | Agente 2 | doing |
| T-019-02 | `crates/speech` (reamostrador, mel, decoder, idioma, timestamps) + testes | Agente 2 | todo |
| T-019-03 | Instalação do modelo pelo app (download, SHA, progresso, remover; comandos) | Agente 1 | todo |
| T-019-04 | Medição de desempenho (fim da música + fila preparando) | Agente 2 | todo |

## STATUS
- 2026-12-05 — Criada (coordenador). T-019-01 iniciada pelo Agente 2.
- 2026-12-05 — T-019-01 (Agente 2): protótipo em `crates/speech` (branch `agent-2/work`); decisão provisória **base mix** (encoder q + decoder fp32), ~22 s para 4 min com a fila preparando ([speech-model.md](../docs/testing/speech-model.md)). Pendente: acerto em voz cantada real (download bloqueado; com o proprietário).
- 2026-12-05 — T-019-01: base mix aprovado como provisório (coordenador); escolha final base × small após o teste com voz cantada. T-019-02 iniciada (Agente 2): `load(dir, model, threads)`, `known_speech_models()` com id = SHA-256 da lista de arquivos, `Resampler16k` em fluxo, gates de repetição (compressão > 4 + laço de n-grama) com teste para cada lado. Pendente: teste `#[ignore]` com acapella real.
