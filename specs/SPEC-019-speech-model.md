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
| T-019-01 | Spike: protótipo + medição + escolha do modelo (`docs/testing/speech-model.md`) | Agente 2 | done |
| T-019-02 | `crates/speech` (reamostrador, mel, decoder, idioma, timestamps) + testes | Agente 2 | done |
| T-019-03 | Instalação do modelo pelo app (download, SHA, progresso, remover; comandos) | Agente 1 | done |
| T-019-04 | Medição de desempenho (fim da música + fila preparando) | Agente 2 | done |

## STATUS
- 2026-12-05 — Criada (coordenador). T-019-01 iniciada pelo Agente 2.
- 2026-12-05, Agente 1: T-019-03 em `review`. `speech_model.rs` tem `get_speech_model_status`, `install_speech_model(acceptTerms, onProgress)` e `remove_speech_model`.
  - **Padrão do `tools.rs`:** download HTTPS com progresso, tamanho + SHA-256 de cada arquivo, staging `<id>.new` e troca atômica em `app_data/models/speech/<id>/`, depois `settings.speechModel`.
  - **Erros:** hash errado → `tool_checksum_mismatch` e nada instalado (teste com servidor local e arquivos sintéticos). Modelo em uso ao remover → `busy` com mensagem.
  - **Lista de modelos:** whisper-base "mix" do Agente 2 (T-019-01, provisória até a checagem com voz cantada): 5 arquivos, 232 MB, revisão do HF fixada. Tamanhos e SHA-256 conferidos de ponta a ponta pelo caminho do app (`real_install_pinned_model`, #[ignore], rodado em 2026-12-05). O `id` é o SHA-256 da lista `nome:sha256\n` ordenada por nome (regra do coordenador): `e627386c…8824`, recalculado pelo teste `package_id_matches_the_files`. Vira `speech::known_speech_models()` quando o crate entrar em main.
  - **`installed_dir(app)`** fica pronto para o reconhecedor carregar o modelo.
- 2026-12-05 — T-019-01 (Agente 2): protótipo em `crates/speech` (branch `agent-2/work`); decisão provisória **base mix** (encoder q + decoder fp32), ~22 s para 4 min com a fila preparando ([speech-model.md](../docs/testing/speech-model.md)). Pendente: acerto em voz cantada real (download bloqueado; com o proprietário).
- 2026-12-05 — T-019-01: base mix aprovado como provisório (coordenador); escolha final base × small após o teste com voz cantada. T-019-02 iniciada (Agente 2): `load(dir, model, threads)`, `known_speech_models()` com id = SHA-256 da lista de arquivos, `Resampler16k` em fluxo, gates de repetição (compressão > 4 + laço de n-grama) com teste para cada lado. Pendente: teste `#[ignore]` com acapella real.
- 2026-12-05 — T-019-04 (Agente 2), primeira medição ([performance.md §f](../docs/testing/performance.md)): captura no modo letra sem regressão; 4 min de voz reconhecidos em 20–22 s sozinho e 22,6–29,5 s com a fila preparando, mais 1,6–2,6 s para carregar o modelo (no limite: propor carregar uma vez por sessão). Pendente: refazer pelo caminho real do `live.rs` quando o Agente 4 integrar.
- 2026-12-05 — T-019-04 (Agente 2), caminho real (`perf_lyrics_end_of_song`, §f). O reconhecimento leva 18,3–21,2 s sozinho e 23,9–28,6 s com a fila preparando; numa rodada saturada por terceiros, 30,1–31,5 s. O carregamento único fica fora da meta, por decisão do coordenador. O fim da música espera 0,02–0,79 s pelo job de letra auto, que cede a vez. Itens (1) e (2) em review. Pendente (3): a letra cantada real (acapellas).
- 2026-12-05 — T-019-01/02 + T-019-04 item (3) (Agente 2): **escolha final base mix**.
  - 4 acapellas en CC BY: acerto de 85–98% limpo e 90–97% separado. "la"/"a" na mesma melodia: 0%.
  - O small ganha 0–13 pontos, mas leva ~3× o tempo e ~2× a memória.
  - O pt não foi medido com voz cantada (decisão do proprietário): vai ser conferido no uso real.
  - Teste `#[ignore]` `tests/acapella.rs`, já com a regra de acerto nova.
  - Com o noise gate do buffer ao vivo (QA #8, agora `audio_engine::NoiseGate`): 92–99%.
  - QA #4: o idioma é detectado na primeira janela com voz, só entre os idiomas do pacote. QA #15: avanço mínimo de 1 s por janela.
- 2026-12-05 — Coordenador: revisado e integrado, todas as tarefas `done`. Modelo final: base mix, com os idiomas pt e en no pacote.
