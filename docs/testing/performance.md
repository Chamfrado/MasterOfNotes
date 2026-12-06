# Desempenho do caminho de áudio (T-006-07)

Dono: Agente 2. Metas: [strategy.md](strategy.md#performance-metas-a-medir-números-só-após-medição-no-ambiente-de-referência). Medido em 2026-11-19.

**Ambiente:** Intel Core i5-11400H (6 núcleos, 12 threads), 31,8 GB RAM, Windows 11 Home, rustc 1.99.1, microfone "Grupo de microfones (Realtek(R) Audio)" a 48 kHz (WASAPI compartilhado).
**Carga concorrente:** outros agentes compilavam durante as medições (carga total de 25% a 100%, registrada em cada execução). Os números são, portanto, pessimistas.
**Builds:**
- `release`: perfil release do workspace.
- `dev`: `audio-engine` e `scoring-engine` com `opt-level = 3`, como no `tauri dev`; o resto em debug.

**Como reproduzir:** testes `#[ignore]` em `apps/desktop/src-tauri/src/performance.rs` (os nomes começam com `perf_`).
- Comando: `cargo test -p master-of-notes perf_ -- --ignored --nocapture --test-threads=1`. Acrescente `--release` para o build release.
- `PERF_MINUTES` e `PERF_RUN_SECONDS` encurtam as execuções.
- Estatísticas do processo vêm de `Get-Process` (as mesmas do Gerenciador de Tarefas).
- Nesta medição os testes rodaram num crate-harness que inclui o `performance.rs` via `#[path]`, pela regra de disco (o Agente 2 não compila o app).

## Resumo

| Métrica | Meta | Medido | ✅ |
|---|---|---|---|
| CPU da análise (YIN) | < 15% de um núcleo | 2,0% (dev) / 2,3% (release), offline, 5 min | ✅ |
| CPU do processo em performance ao vivo de 5 min (captura + análise + scorer + driver + laço de medição) | < 15% de um núcleo | 3,8% (release) / 4,6% (dev) | ✅ |
| Latência callback → `on_tick` (release, 5 min) | parte da meta "frame → UI < 80 ms" | p50 2,9 · p95 5,6 · p99 8,0 · máx. 47 ms | ✅ |
| Latência som → `on_tick` do feedback (estrutural + medida) | idem | p50 44 · p95 47 · p99 49 ms | ✅ (sobram ~30 ms para IPC + render, ver abaixo) |
| Memória em 5 min ao vivo | sem crescimento anormal | +0,7 MB do meio ao fim (frames do scorer, esperado) | ✅ |
| 10 performances seguidas | sem crescimento de memória nem de threads | threads estáveis em 7; memória em platô de 2,1 MB | ✅ |
| `finish()`, cálculo | — | 0,03 ms (offline) / 0,05–0,15 ms (ao vivo) | ✅ |
| `finish()`, total (inclui liberar o dispositivo) | — | **43–503 ms**, quase tudo dentro do cpal/WASAPI | ⚠️ proposta abaixo |
| Com preparo de música em segundo plano (SPEC-016 R7) | áudio perdido < 5% (`MAX_MISSING_RATIO`), latência dentro das metas | máquina comum: até 0,49% e p99 até 9,1 ms; CPU 100% ocupada por outros: 2,96% (sem preparo: 3,46–5,11%) | ✅ com as correções da seção (e) |
| Fim da música no modo letra: 4 min de voz reconhecidos (SPEC-019 R4, seção (f)) | ≤ 30 s de reconhecimento com 3 threads, com a fila preparando (o carregamento único, na 1ª música com letra, fica fora por decisão do coordenador) | caminho real do app: 18,3–21,2 s sozinho, **23,9–28,6 s com a separação em paralelo** (30,1–31,5 s com a máquina saturada por terceiros); o carregamento soma 1,2–2,7 s; o fim da música espera 0,02–0,79 s pelo job de letra auto | ✅ (seção (f)) |
| Captura no modo letra (buffer de 16 kHz ligado) | sem regressão | CPU 2,87% contra 2,98%; p99 8,3 contra 6,5 ms; áudio perdido 0,14% contra 0,00% (5 min). Com preparo: 0,03% contra 0,39% | ✅ |

## (a) CPU e memória

**Offline, 5 min** (`perf_offline_5_minutes`): 300,5 s de melodia cantada (tom de 4 harmônicos sobre uma referência de 500 notas), 30 046 frames, pela análise real e pela sessão.

| Build | Análise | Sessão + scorer | `finish` (summary) | Score |
|---|---|---|---|---|
| dev | 5,88 s = 1,96% de um núcleo | 0,076 s = 0,025% | 0,030 ms | 100 (500/500) |
| release | 6,92 s = 2,30% | 0,035 s = 0,012% | 0,029 ms | 100 (500/500) |

A análise é igual nos dois builds, porque já roda com `opt-level = 3` no dev. A diferença entre eles é ruído da carga concorrente.

**Ao vivo, 5 min** (`perf_live_5_minutes_cpu_memory_and_tick_latency`, microfone real, syncs a cada 250 ms como a UI):

| Build | Duração | CPU do processo | Memória privada (início → meio → fim) | Threads | Ticks |
|---|---|---|---|---|---|
| release | 300 s | 11,5 s = 3,83% de um núcleo | 2,1 → 5,5 → 6,2 MB | 4 → 6 | 9 903 (33,0/s) |
| dev | 121 s | 5,5 s = 4,58% | 2,2 → 5,2 → 5,5 MB | 5 → 8 | 4 009 (33,2/s) |

- A CPU inclui o laço de medição, que amostra o contador a cada 0,5 ms. O custo real do produto é menor.
- Do meio ao fim, a memória cresce 0,7 MB, o que bate com os ~30 mil `VoiceFrame` (24 B) que o `Scorer` guarda numa música de 5 min. O resto da memória é fixo.

## (b) Latência callback → `on_tick`

**Método:**
- Um laço amostra `Capture::captured_samples()` (o contador do callback) a cada ~0,5 ms. Cada mudança é guardada com a última amostragem que ainda via o valor antigo e a primeira que vê o novo, e o callback entregou aquelas amostras nesse intervalo.
- Cada tick registra o instante e a última amostra do frame que o gerou.
- Latência = instante do tick − meio do intervalo em que o contador passou dessa amostra. Intervalos maiores que 5 ms (laço travado) são descartados e contados à parte.

| Build, duração, carga | p50 | p95 | p99 | máx. | n (descartados) | Período do driver p50 / p99 |
|---|---|---|---|---|---|---|
| release, 5 min, 70% | 2,9 ms | 5,6 | 8,0 | 47,2 | 9 332 (495) | 10,2 / 25,0 ms |
| dev, 2 min, 57–100% | 3,2 ms | 12,4 | 34,3 | 123,8 | 3 746 (206) | 10,2 / 24,3 ms |

**Experimentos de profiling** (release, 2 min cada, no método anterior, que tinha um viés de +~5 ms; servem só para comparar entre si):

| Experimento | Carga | p50 | p95 | p99 |
|---|---|---|---|---|
| A: base | 88% | 7,4 | 11,8 | 21,8 |
| B: processo em prioridade alta | 40% | 7,3 | 11,4 | 12,1 |
| C: espera ociosa da thread de análise de 1 ms (em vez de 5) | 25% | 5,5 | 11,3 | 24,3 |

Conclusões:
- A **mediana** é dominada pela espera ociosa de 5 ms da thread de análise. Com 1 ms, cai ~2 ms.
- A **cauda** (p99) é escalonamento do SO sob carga: some com prioridade alta.
- Os **máximos** de 130–190 ms do método antigo eram artefato: o laço de medição travava ~300 ms quando chamava o PowerShell. Isso foi corrigido.

**Do som ao `on_tick`:** o tick emitido ao analisar o frame k leva o feedback do frame k−2, porque a mediana do scorer precisa de 2 frames à frente. Somam-se:
- metade da janela de análise: 21,3 ms;
- o lookahead: 20 ms;
- callback → `on_tick`: p50 2,9 / p95 5,6 / p99 8,0 ms.

Total: **p50 44 · p95 47 · p99 49 ms**. O medidor (`LiveTick.mic`) chega 20 ms antes disso.

**Não medido aqui (⏳):**
- O buffer de captura do WASAPI antes do callback (tipicamente 10–20 ms em modo compartilhado). Ele entra na calibração de latência (T-004-07), não no relógio da UI.
- O caminho `Channel` → React → pintura (Agentes 1 e 3). Para caber na meta de 80 ms, sobram ≈ 30 ms no p95, cerca de dois quadros a 60 Hz.

## (c) Estabilidade: 10 performances seguidas

`perf_stability_10_runs`, release, 10 × 30 s com `LivePerformance` real (start → syncs → pausa → finish), carga de 100%.

| Execução | Threads (durante / depois) | Memória privada (durante / depois, MB) | Liberação do dispositivo | summary |
|---|---|---|---|---|
| 1 | 9 / 8 | 2,5 / 1,8 | 144,0 ms | 0,07 ms |
| 2 | 7 / 5 | 2,5 / 1,7 | 143,9 ms | 0,11 ms |
| 3 | 9 / 7 | 2,6 / 1,8 | 259,8 ms | 0,10 ms |
| 4 | 9 / 7 | 2,6 / 1,8 | 425,1 ms | 0,10 ms |
| 5 | 9 / 7 | 2,6 / 1,9 | 429,7 ms | 0,08 ms |
| 6 | 9 / 7 | 2,8 / 2,1 | 502,8 ms | 0,06 ms |
| 7 | 9 / 7 | 2,8 / 2,1 | 105,2 ms | 0,08 ms |
| 8 | 9 / 7 | 2,8 / 2,1 | 74,2 ms | 0,12 ms |
| 9 | 9 / 7 | 2,8 / 2,1 | 54,2 ms | 0,09 ms |
| 10 | 9 / 7 | 2,8 / 2,1 | 369,1 ms | 0,09 ms |

Linha de base antes da 1ª execução: 5 threads, 1,2 MB.

- **Threads:** a nossa thread de análise e a thread do stream do cpal são aguardadas (`join`) no drop. O que sobra é o pool de threads do Windows usado pelo WASAPI. Em quatro séries ele estabilizou em 7, 7, 10 e 7; um vazamento somaria uma thread por execução. O teste aceita até 5 a mais que após a 1ª execução.
- **Memória:** platô de 2,1 MB nas execuções 6–10. O teste falha se crescer ≥ 5 MB.

## (d) Custo do `finish()`

- O cálculo (`summary` + `Scorer::finish`) numa música de 5 min leva **0,03–0,15 ms**.
- **Liberar o dispositivo** leva **43–503 ms**. Medição temporária dentro do `audio-engine` (revertida) mostrou que 43–116 ms disso são o `drop` do stream do cpal, ou seja, a liberação do cliente WASAPI. A nossa parte (sinal de parada + espera ociosa de até 5 ms + `join`) fica em 3–26 ms. Sob carga de 100%, o total chegou a 0,5 s.

**Proposta (não implementada, aguardando o coordenador):** o `LivePerformance::finish` marca a sessão como encerrada (frames posteriores são ignorados), devolve o summary na hora e libera o dispositivo numa thread separada. O `finish` cai para < 1 ms. O custo: o próximo `start` pode concorrer com uma liberação ainda em andamento (o WASAPI permite; confirmar com o teste de estabilidade). Até lá, os commands devem chamar `finish`/`abort` fora da thread principal (command `async` ou `spawn_blocking`) para a UI não travar.

## (e) Com preparo de música em segundo plano (T-016-03, SPEC-016 R7)

Medido em 2026-12-05. Ambiente: o mesmo do início deste documento. Release, microfone real, 2 min por rodada.

**Método.** O teste `perf_live_5_minutes_cpu_memory_and_tick_latency` ganhou duas variáveis de ambiente:
- `PERF_PREPARE_MODEL=<.onnx instalado>` mantém a separação de voz rodando em loop numa thread de fundo, durante toda a medição. A separação é mais de 99% do custo do `prepare_song`.
- `PERF_PREPARE_THREADS` define as threads ONNX. O padrão é `prepare::intra_threads()`.

ONNX Runtime 1.31.1 (SHA-256 conferido) e `ORT_DYLIB_PATH` como em [auto-reference.md](auto-reference.md).

```sh
PERF_MINUTES=2 PERF_PREPARE_MODEL=…/534b…e111.onnx ORT_DYLIB_PATH=…/onnxruntime.dll   cargo test -p master-of-notes --release perf_live_5_minutes -- --ignored --nocapture --test-threads=1
```

"Carga" é a da CPU inteira (`Win32_Processor.LoadPercentage`), antes e depois da rodada. A métrica decisiva é o **áudio perdido**: amostras que o driver nunca entregou. Acima de 5%, a performance vira treino (SPEC-006 v3 N2). Em nenhuma rodada o ring descartou amostras: o problema estava antes dele, na thread do driver.

**Causa encontrada.**
- O cpal 0.15.3 tenta pôr a thread de captura do WASAPI em `THREAD_PRIORITY_TIME_CRITICAL`, mas passa o *id* da thread como handle e ignora o erro (`src/host/wasapi/stream.rs:324-333`).
- Medido dentro do callback: prioridade **0 (normal)**.
- Com isso, a captura disputa a CPU de igual para igual com as threads do ONNX e com qualquer outro programa. Os workers do ONNX também giravam ocupados enquanto esperavam (*spinning*).

**Correções:**
1. `audio-engine`: no primeiro callback, `SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL)`; uma falha vai para o log.
2. `song-analysis`: `with_intra_op_spinning(false)`.
3. `prepare::intra_threads()` = ¼ dos núcleos lógicos, no mínimo 1. Dá 3 nesta máquina.

**Máquina comum** (outros agentes compilando; carga entre parênteses):

| Configuração | Separação (× tempo real) | Áudio perdido | Latência p99 | Ticks/s |
|---|---|---|---|---|
| Sem preparo (12–79%) | — | 0,00–0,88% | 5,7–17,5 ms | 33,1–33,4 |
| Sem preparo, carga de 100% de outros agentes | — | 2,88% | 12,3 ms | 32,5 |
| 6 threads, antes das correções (80–88%) | 1,15–1,54× | 1,86–**5,28%** ❌ | 21,4–33,9 ms | 31,6–32,6 |
| 6 threads, antes das correções (12%) | — | 0,15% | 6,1 ms | 33,4 |
| 3 threads, antes das correções (13–46%) | 1,32× | 0,23–0,67% | 10,1–14,5 ms | 33,2–33,4 |
| 2 threads, antes das correções (34–56%) | 0,88× | 2,26% | 22,4 ms | 32,7 |
| 1 thread, antes das correções (32–100%) | 0,59–0,60× | 0,03–0,47% | 9,7–21,5 ms | 33,0–33,4 |
| 3 threads, só a correção de prioridade (13–30%) | 1,47× | 0,13% | 5,8–6,0 ms | 33,4 |
| **3 threads, prioridade + sem spinning** (7–74%) | **1,26–1,45×** | **0,03–0,49%** | **5,8–9,1 ms** | 33,4 |

**CPU 100% ocupada por outros programas** (12 loops ocupados em prioridade normal, um por núcleo lógico). É o pior caso, reproduzível:

| Configuração | Separação | Áudio perdido | Ticks/s |
|---|---|---|---|
| Sem preparo, antes / depois da correção de prioridade | — | 3,46% / 5,11% | 32,2 / 31,6 |
| 3 threads, antes das correções | 0,49× | **33,08%** ❌ | 22,1 |
| 3 threads, só a correção de prioridade | 0,63× | 15,71% ❌ | 28,1 |
| **3 threads, prioridade + sem spinning** | 0,63× | **2,96%** ✅ | 32,3 |
| 6 threads, antes das correções | 0,73× | **35,31%** ❌ | 21,0 |
| 6 threads, só a correção de prioridade | 0,70× | 5,85% ❌ | 31,3 |

Nesta carga, o laço de medição da latência também fica sem CPU: mais de 90% das amostras de latência são descartadas por incerteza. Por isso a tabela não mostra latência.

**Conclusões:**
- Antes das correções, o preparo **reprova** a R7 quando a máquina está carregada: 5,28% numa rodada real e mais de 33% na saturação.
- Com as três correções:
  - Na máquina comum, a captura fica como sem preparo: 0,03–0,49%, com p99 de callback → `on_tick` de 9,1 ms. Som → feedback ≈ 41 ms estruturais + 9 ms, dentro da meta de 80 ms.
  - Com a CPU saturada por outros programas, o preparo não piora a captura além do que a própria saturação já causa: 2,96% contra 3,46–5,11% sem preparo.
- **Tempo de preparo de uma música de 4 min:**
  - máquina comum: 2,8–3,2 min, a 1,26–1,47× do tempo real;
  - CPU saturada: ~6,3 min, a 0,63×.
  - Ou seja, numa noite normal a próxima música da fila fica pronta enquanto a atual toca.
- 6 threads só ganham velocidade com a máquina livre (1,54× contra 1,3–1,5×), pelo dobro da CPU, e perdem mais áudio sob carga. 1 ou 2 threads deixam o preparo mais lento que a música (0,6–0,9×).

**Limites (❓):**
- Uma rodada de 2 min por configuração; a carga dos outros agentes variou entre as rodadas.
- A carga controlada são loops ocupados, não compilação real.
- Às 08:15, numa rodada de 6 threads com prioridade + sem spinning, o WASAPI informou que o dispositivo não estava mais disponível ("The requested device is no longer available") 1,2 s depois do início.
  - O stream não se recuperou: não chegou mais áudio. O teste falhou com mensagem clara (`err.is_none()`) e sem travar.
  - A causa foi externa, e a rodada foi descartada. Por isso não há número para 6 threads sem spinning.
- Só um computador. Máquinas com 4 núcleos ou menos ficam com 1 thread, e lá a separação deve ser mais lenta que o tempo real. Isso não foi medido.

## (f) Modo letra: captura e fim da música (T-019-04, SPEC-019 R4)

Medido em 2026-12-05, release, com a máquina do início deste documento. O app instalado do proprietário estava aberto e ocioso: as rodadas só começaram depois de 30 s com ele abaixo de 0,5 núcleo.

### Captura com o buffer de 16 kHz

A captura usa `PERF_LYRICS=1`, que liga o caminho real do modo letra: `Capture::start_tapped`, depois `Session::on_voice`, depois `speech::Resampler16k`, e o buffer vai para a memória. É o teste `perf_live_5_minutes_cpu_memory_and_tick_latency`.

| Configuração | CPU do processo | Latência p50 / p95 / p99 / máx. | Áudio perdido | Ticks/s | Buffer de voz |
|---|---|---|---|---|---|
| 5 min, sem letra | 2,98% de um núcleo | 2,8 / 5,3 / 6,5 / 49,6 ms | 0,00% | 33,4 | — |
| 5 min, com letra | 2,87% | 2,8 / 5,3 / 8,3 / 38,4 ms | 0,14% | 33,3 | 299,9 s, 19,2 MB |
| 2 min, preparo em fundo, sem letra | — (270%, a separação) | 3,0 / 5,5 / 6,9 / 23,2 ms | 0,39% | 33,3 | — |
| 2 min, preparo em fundo, com letra | — (268%) | 3,0 / 5,6 / 8,6 / 23,4 ms | 0,03% | 33,4 | 121,5 s, 19,2 MB |

- O ring nunca descartou amostras.
- O reamostrador não aparece na CPU: a diferença de ±0,1 ponto fica dentro do ruído entre rodadas.
- O áudio perdido varia entre 0,00% e 0,39% nas duas configurações, muito abaixo do limite de 5%.
- **Conclusão: sem regressão** ✅.

### Fim da música: reconhecimento de 4 min de voz

O harness é `crates/speech/examples/spike.rs`, com o modelo de `known_speech_models()` (base, encoder quantizado + decoder fp32), 3 threads (`intra_threads()`), sem spinning e sem arena. A entrada são 4 min de fala densa: JFK em laço, 589 tokens, mais do que uma letra cantada costuma ter (o pior caso).

"Com separação" = o `Separator` rodando sem parar em outra thread do mesmo processo, também com 3 threads. É o cenário da fila preparando a próxima música.

| Rodada | Sozinho: reconhecer / carregar / pico | Com separação: reconhecer / carregar / pico |
|---|---|---|
| 1 | 21,97 s / 1,62 s / 828 MB | 29,42 s / 2,41 s / 2 009 MB |
| 2 | 21,55 s / 1,57 s / 829 MB | 29,48 s / 2,57 s / 2 005 MB |
| 3 | 20,31 s / 1,64 s / 828 MB | 22,61 s / 1,97 s / 2 000 MB |

Outros números:
- A reamostragem da gravação inteira levaria 0,26–0,32 s, mas no app ela já acontece durante a captura (`Resampler16k`), então não entra no fim da música.
- Por token: 19–21 ms sozinho, 20–29 ms com separação. O encoder leva ~0,8 s por janela de 30 s sozinho e ~1,0 s com separação.

**Conclusão: ⚠️ no limite.**
- Só o reconhecimento cabe nos 30 s nas 3 rodadas, mas por 0,5 s em duas delas.
- Somando o carregamento do modelo (2,0–2,6 s com separação), o fim da música passa da meta: ~31,4–32 s.
- Propostas, da mais simples para a mais complexa:
  1. **Carregar o `Recognizer` uma vez por sessão no modo letra e reaproveitá-lo** entre as músicas. Ele ocupa ~0,4 GB residente ❓ e a meta fica só com o reconhecimento.
  2. Carregar o modelo no início da música, em segundo plano. São ~2 s de CPU durante a captura, e a Lei 08 pede nada pesado durante a captura; isso precisa de uma medição própria.
- Letras cantadas reais têm menos tokens que JFK em laço. O tempo cai junto com o número de tokens: o decoder é ~55% do total. Isso deve ser confirmado com as acapellas ⏳.

**Decisão do coordenador (2026-12-05):** a meta de 30 s vale só para o reconhecimento. O `Recognizer` fica em cache entre as músicas (`live.rs`, `with_recognizer`), então o carregamento (~1–3 s) só acontece na primeira música com letra da sessão, e esse custo único foi aceito. Pré-carregar durante a captura fica de fora (Lei 08).

### Fim da música pelo caminho real do app

O teste é `perf_lyrics_end_of_song` (`performance.rs`, `#[ignore]`, release). Ele roda `live::with_recognizer` → `live::analyze_lyrics` com o modelo instalado, como no fim da música no modo letra. A voz são os mesmos 4 min de fala densa (JFK em laço, já em 16 kHz), com o modo `Combined`.

Cada rodada faz três passadas:
- 1ª: carrega o modelo.
- 2ª: usa o reconhecedor em cache.
- "preempção" (`PERF_PREEMPT=1`): um job em outra thread segura o reconhecedor, reconhecendo a mesma voz (como a letra auto da T-018-16). Depois de 10 s chega o fim da música, que levanta `preempt_flag`. O tempo medido é a espera até o job largar o lock, somada ao reconhecimento.

"Com separação" = `PERF_PREPARE_MODEL` ligado, com o `Separator` rodando em outra thread, 3 threads ONNX. Antes de cada rodada, o script esperou a carga total da máquina ficar abaixo de 25% em 3 leituras seguidas (no máximo 10 min). A carga vem de outros processos: builds de outros agentes e o app instalado do proprietário, que não foi tocado.

| Rodada | Carga antes / depois | 1ª: carregar + reconhecer | 2ª (cache) | Preempção: espera pelo job + reconhecer | Pico | Separação |
|---|---|---|---|---|---|---|
| 1 sozinho | 24% / 62% | 1,41 + 20,41 s | 20,84 s | 0,79 + 21,22 s | 779 MB | — |
| 2 sozinho | **77%** (não baixou) / 30% | 1,24 + 18,76 s | 20,64 s | 0,34 + 20,33 s | 779 MB | — |
| 3 sozinho | 6% / 20% | 1,39 + 19,00 s | 18,76 s | 0,68 + 18,29 s | 779 MB | — |
| 1 com separação | 23% / **96%** | 2,74 + 30,06 s | 29,70 s | 0,37 + 31,52 s | 1 934 MB | 0,81× tempo real |
| 2 com separação | 21% / 40% | 2,48 + 25,70 s | 26,40 s | 0,02 + 28,64 s | 1 967 MB | 0,98× |
| 3 com separação | 21% / 28% | 2,22 + 24,55 s | 24,32 s | 0,34 + 23,87 s | 1 989 MB | 1,03× |

Em todas as passadas: 22 segmentos reconhecidos, e o job preemptado terminou como `Cancelled` (cedeu a vez).

**Conclusão: ✅ dentro da meta, que vale só para o reconhecimento.**
- Reconhecimento sozinho: 18,3–21,2 s.
- Com separação, nas rodadas em que a máquina ficou quieta (2 e 3): 23,9–28,6 s.
- A rodada 1 com separação passou da meta (30,1 e 31,5 s) com a máquina saturada por terceiros (96% de carga ao fim, separação a 0,81× do tempo real). Leio como contaminação, não como o caso típico ❓.
- O carregamento único soma 1,2–1,4 s sozinho e 2,2–2,7 s com separação.
- A preempção custa pouco: o fim da música esperou 0,02–0,79 s até o job largar o lock. Isso fica dentro do < 1 s visto no teste unitário da T-018-16b. **Esse é o resultado do item (2).** Os tempos absolutos são indicativos, porque a máquina estava compartilhada com outros processos.

### Limites (❓)

- Uma máquina, 3 rodadas. Duas delas (1 com separação, 2 sozinho) estavam contaminadas por carga de terceiros, mostrada na tabela.
- O pior caso é a fala densa: a letra cantada real ainda não foi medida (acapellas ⏳).
- Dois reconhecedores nunca rodam juntos: o job da letra auto cede o lock ao fim da música. Por isso o pico com separação continua ~2 GB, como no harness.
- A memória privada da rodada "preparo + letra" começou em 570 MB, contra 119 MB sem letra. A separação já tinha alocado antes do início da medição; não é o buffer de voz, que tem 19,2 MB.

## (g) Sincronia da voz guia (T-020-02, SPEC-020 R9)

**Pergunta:** o atraso inicial (priming) do AAC desloca a voz guia em relação ao `<video>`? A meta é |erro| ≤ 30 ms, com deriva ≤ 50 ms em 5 min.

**Material:** tudo sintético, em `C:/tmp/mon-guide`, fora do repositório. O ffmpeg é o fixado nas ferramentas do YouTube (9.1 essentials).
- **Voz guia:** 330 s com um pulso de 5 ms a 2 kHz a cada 10 s, a partir de 1 s. Codificada pelo mesmo caminho do `guide.rs`: f32le mono 44,1 kHz → AAC 96 kbps em mp4, `+faststart`.
- **Vídeo:** H.264 com AAC estéreo 128 kbps e os mesmos pulsos.

**Como foi medido:**
- **Motor:** Edge 158, o mesmo Chromium do WebView2 158 instalado, via Playwright, com a janela aberta e a saída de áudio real.
- **Decodificação:** `decodeAudioData` mede onde cai o primeiro pulso.
- **Ao vivo:**
  - `<video>` e `<audio>` passam pelo mesmo `AudioContext` (`MediaElementSource`).
  - Um `AudioWorklet` marca o início de cada pulso no quadro exato.
  - A lógica da R5 roda por cima: espelha play e busca, e a cada 250 ms reposiciona se a diferença passar de 50 ms.

| Caso | Resultado |
|---|---|
| `decodeAudioData`, voz guia e vídeo, a 44,1 e a 48 kHz | 1º pulso em +0,04 ms; duração exata (330 000 ms) |
| Ida e volta pelo ffmpeg (`guide::tests::round_trip_keeps_duration_and_offset`) | duração +0,0 ms, pulso +0,0 ms |
| Ao vivo, offset 0, 5 min, com uma busca para 50,5 s | 30 de 30 pulsos a **0,0 ms**; nenhuma correção da deriva |
| Voz guia iniciada 120 ms atrasada | 1 correção no tick seguinte; depois, 0,0 ms |
| Offset 2340 ms (karaokê + clipe): a voz começa no meio do vídeo | +8,7 ms em todos os pulsos |

**Conclusão:**
- **Priming:** não é preciso compensar, e `guide_offset_ms` é gravado como veio. O ffmpeg grava a lista de edição (edit list) no mp4, e o WebView descarta o priming tanto no `<audio>` quanto no `decodeAudioData`.
- **Erro restante:** só o início de um `<audio>` parado com o vídeo já tocando, ~9 ms. Fica abaixo do limiar de 50 ms, então a correção nunca o mexe, e dentro da meta de 30 ms.
- **Deriva:** nenhuma em 5 min, porque os dois relógios são o mesmo relógio de áudio.

**Limites (❓):**
- Foi medido no Edge, não dentro do WebView2 do app (mesma versão do Chromium).
- O som saiu pela saída padrão; HDMI não foi medido. A latência da saída vale igual para o vídeo e para a voz guia, porque os dois saem pelo mesmo caminho.

## Melhorias opcionais (nenhuma meta exige)

- Acordar a thread de análise com `Thread::unpark` no callback, em vez de esperar 5 ms ociosa: −2 a −3 ms na mediana (experimento C).
- Prioridade "Pro Audio" (MMCSS) para a thread de análise: corta a cauda sob carga (experimento B).
