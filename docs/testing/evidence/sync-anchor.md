# Precisão da âncora de sincronização (T-022-11)

Agente 4, 2026-12-06. Branch `agent-4/improve-anchor`.

**Pergunta:** de onde vem o erro de até 40 ms entre o relógio do vídeo e o contador de amostras do microfone? Dá para levar o p95 a ≤ 15 ms e assim baixar o `SYNC_TOLERANCE_MS`?

## Como a âncora funciona hoje (antes desta tarefa)
- O `Player.tsx` chama `sync_performance` nos eventos `play`, `pause`, `seeking` e `seeked`, sempre com `video.currentTime`.
- O `startVideoSync` (`sync.ts`) também chama a cada 250 ms, com o `mediaTime` do `requestVideoFrameCallback`.
- No Rust, `Session::sync` liga `video_ms` ao `captured_samples` do momento em que o IPC chega.
- A primeira chamada vira a âncora. Uma nova âncora só acontece quando o erro passa de `RESYNC_MS` (40 ms).
- Resultado: qualquer erro de até 40 ms na primeira amostra vale até o fim da música.

## 1. Medição no navegador (Chromium, o motor do WebView2)
**Teste:** `apps/desktop/e2e/anchor-timing.e2e.ts`. É só medição e roda só com `MEASURE_ANCHOR=1`:

```sh
MEASURE_ANCHOR=1 E2E_PORT=1445 pnpm --filter desktop exec playwright test anchor-timing --project chromium
```

**Montagem:**
- A página grava o próprio clipe: canvas a 60 fps mais um tom de 440 Hz, para o relógio da mídia seguir o áudio, como numa música de verdade.
- O clipe toca 40 vezes, sempre partindo de uma posição pausada.
- **Verdade de cada tentativa:** `c = mediana(expectedDisplayTime − mediaTime)` depois dos primeiros 500 ms.
- **Erro:** em ms de vídeo; + significa que a amostra diz que o vídeo está mais adiantado do que está.

| Amostra | n | p5 | p50 | p95 | faixa |
|---|---|---|---|---|---|
| `play`: `currentTime` no evento (âncora atual) | 40 | 58,6 | 77,2 | 91,1 | 35,8 |
| 1º rVFC: `mediaTime` no callback | 40 | 15,9 | 16,8 | 32,8 | 17,0 |
| rVFC estável: `mediaTime` no callback | 4760 | 15,9 | 16,7 | 17,7 | 18,1 |
| `currentTime − mediaTime` no rVFC | 4760 | −23,8 | −12,6 | −7,5 | 21,2 |
| `play` → 1º quadro exibido (ms) | 40 | 65,5 | 81,0 | 96,8 | 36,0 |

**O que os números mostram:**
- **Evento `play`:**
  - O vídeo só aparece de 65 a 97 ms depois do evento.
  - O `currentTime` lido no evento diz 58 a 91 ms à frente do que está na tela.
  - Hoje, essa é a amostra que vira âncora.
- **rVFC:**
  - O `mediaTime` é o do quadro que aparece um quadro depois do `now`: sempre +1 quadro (16,7 ms a 60 Hz), com faixa de 2 ms em regime.
  - O primeiro callback às vezes vem com 2 quadros de folga (3 de 40).
  - É um viés constante, e a calibração da latência o absorve.
- **`currentTime` durante a reprodução:** fica de 7 a 24 ms atrás do `mediaTime`. Por isso o caminho periódico usa o rVFC, e não o `currentTime`.

## 2. Modelo do caminho completo (Rust)
**Teste:** `performance::tests::anchor_error_model` (`#[ignore]`). Roda o `Session::sync` real com entradas simuladas:

```sh
cargo test -p master-of-notes --lib anchor_error_model -- --ignored --nocapture
```

**Componentes do modelo:**

| Componente | Valor no modelo | Fonte |
|---|---|---|
| Evento `play`: erro e início do vídeo | as 40 tentativas medidas acima | medido |
| `mediaTime` do rVFC | +1 quadro; 1º callback com +2 quadros em 3/40 | medido |
| Chegada do IPC JS → Rust | 0,3 + Exp(0,7) ms; 3% de picos de 5–25 ms | ❓ estimado |
| IPC no início "carregado" (1º segundo, React montando a tela) | + 2 + Exp(5) ms; 15% de picos de 10–40 ms | ❓ estimado |
| `captured_samples` | anda um bloco por vez (10 ou 20 ms) | código do audio-engine |
| Deriva entre os relógios do vídeo e do microfone | uniforme em ±50 ppm | ❓ típico de cristal |

**Execuções e medidas:**
- Cada linha resume 200 execuções de 180 s.
- **Viés:** a mediana do erro.
- **p95:** de |erro − viés|, o que a calibração da latência não corrige.
- **Nível:** a faixa p5–p95 da mediana de cada execução. É o que faz a mesma voz variar de uma execução para outra.

### Antes: a primeira amostra vira âncora, nova âncora só acima de 40 ms

| Tela | Bloco | IPC no início | viés (ms) | p95 do erro − viés (ms) | nível entre execuções (ms) |
|---|---|---|---|---|---|
| 60 Hz | 10 ms | leve | +20,5 | 16,1 | 19,4 |
| 60 Hz | 10 ms | carregado | +13,8 | 22,0 | 35,1 |
| 60 Hz | 20 ms | leve | +24,0 | 20,0 | 29,4 |
| 60 Hz | 20 ms | carregado | +17,1 | 19,9 | 34,9 |
| 144 Hz | 10 ms | leve | +11,4 | 9,6 | 13,7 |
| 144 Hz | 10 ms | carregado | +5,0 | 21,2 | 30,6 |
| 144 Hz | 20 ms | leve | +15,7 | 12,9 | 21,1 |
| 144 Hz | 20 ms | carregado | +9,6 | 19,8 | 35,2 |

### Depois: mediana das últimas 8 sincronias periódicas

| Tela | Bloco | IPC no início | viés (ms) | p95 do erro − viés (ms) | nível entre execuções (ms) |
|---|---|---|---|---|---|
| 60 Hz | 10 ms | leve | +20,5 | 4,4 | 4,4 |
| 60 Hz | 10 ms | carregado | +20,4 | 4,5 | 4,3 |
| 60 Hz | 20 ms | leve | +25,2 | 5,0 | 4,4 |
| 60 Hz | 20 ms | carregado | +25,1 | 5,1 | 4,5 |
| 144 Hz | 10 ms | leve | +10,8 | 3,3 | 2,8 |
| 144 Hz | 10 ms | carregado | +10,7 | 4,3 | 2,9 |
| 144 Hz | 20 ms | leve | +15,4 | 4,8 | 1,6 |
| 144 Hz | 20 ms | carregado | +15,3 | 4,8 | 1,5 |

**Meta (p95 ≤ 15 ms) atingida no modelo:** p95 de 3,3–5,1 ms e nível entre execuções de 1,5–4,5 ms.

O viés (+1 quadro + meio bloco) agora é constante por máquina, e a calibração da latência (SPEC-004) o absorve.

## 3. A regra nova (`Session::sync`, `performance.rs`)
- **Amostra do evento (`play`/`seeked`):**
  - ancora na hora, para a tela não ficar sem relógio;
  - é **provisória**: fica fora da janela, e a primeira sincronia periódica a substitui.
- **Sincronias periódicas:**
  - cada uma entra numa janela de `SYNC_WINDOW` = 8 offsets (vídeo − microfone), cerca de 2 s;
  - a âncora segue a **mediana** da janela;
  - **uma nova âncora só quando a mediana se move mais de `REANCHOR_MS` (4 ms)**, para a âncora não tremer a cada amostra.
- **Salto maior que `RESYNC_MS` (40 ms)** (buffering, seek não avisado): limpa a janela e ancora na hora, como antes.
- **Teste de regressão:** `the_anchor_follows_the_median_of_periodic_syncs` (evento provisório, amostra atrasada ignorada, salto acima de 40 ms gera âncora nova). Ele substitui `small_drift_keeps_the_anchor_large_drift_reanchors`, que fixava a regra antiga.
- **IPC, contratos e JS:** nada muda.

`ponytail:` a mediana segue uma deriva de ±50 ppm com cerca de 1 s de atraso, o que dá menos de 0,1 ms. Uma janela maior ou um ajuste de reta só valeriam com relógios bem piores.

## 4. Caminho para baixar o `SYNC_TOLERANCE_MS` (propostas, nada implementado)
1. **Separar as duas constantes:**
   - hoje `RESYNC_MS = SYNC_TOLERANCE_MS = 40`;
   - `RESYNC_MS` detecta salto e deve ficar em 40;
   - `SYNC_TOLERANCE_MS` cobre o erro residual da âncora: com o p95 novo, 15–20 ms cobre o resíduo com folga.
2. **Antes de mudar, medir com voz real:**
   - repetir o `qa_acapella_sync` (T-022-09) com a tolerância em 40, 20 e 15;
   - critério: a mesma voz não volta a variar (hoje 0–1,3 pontos com desvios de até ±40 ms).
   - ❓ O modelo usa estimativas para o IPC; a medida de verdade é no app real (WebView2) com o build `e2etest`.
3. **Mudar a tolerância muda a nota:** `ALGORITHM_VERSION` 7 e goldens novos. Fica fora deste ciclo, que tem a versão 6 fixa.

## 5. Fase 2 opcional (muda o IPC, precisa de OK do coordenador e do Agente 3)
Não implementada. Só vale se a medição no app real mostrar resíduo acima do modelo.
- **Mandar o atraso do quadro:** junto com o `mediaTime`, o `sync.ts` mandaria `expectedDisplayTime − performance.now()`. Assim o Rust tira o +1 quadro amostra por amostra, e o viés deixa de depender da tela.
- **Mandar `sentAt` (`performance.now()`):** permite medir o atraso de cada IPC e filtrar pelo mínimo, em vez da mediana.
- **Marcar as sincronias de evento como "não precisas" no IPC:** hoje o Rust deduz isso pela ordem das chamadas.
- **audio-engine (Agente 2):** interpolar o `captured_samples` pelo tempo desde o último callback. Isso tira o meio bloco do viés.

## 6. Amostras perdidas: o que o app já sabe (T-022-24, nada implementado)
O teste `mic_path_scores_like_the_scorer_in_song_time` (performance.rs) mostrou que a mediana fica atrás quando o contador de amostras anda mais devagar que o vídeo. O atraso é de ~4 sincronias × a deriva por sincronia. Com o viés constante já descontado, como a calibração faria:

| Perda | Pior nota Δ | Cantor 150 ms atrasado (sessão / Scorer direto) |
|---|---|---|
| 0,5% (o teste) | 0,027 | 85,2 / 84,6 |
| 1% | 0,028 | 85,1 / 84,6 |
| 2% | 0,049 | 84,5 / 84,6 |
| 5% | 0,098 | 78,0 / 84,6 |
| 10% | — | a corrida deixa de ser competitiva (`MAX_MISSING_RATIO` = 5%) |

**Duas perdas diferentes, nenhuma corrigida na âncora:**
1. **Anel cheio** (a análise parou por mais de `RING_SECONDS`):
   - o callback conta as amostras em `captured_samples` **e** em `dropped_samples`;
   - por isso a âncora, que usa `captured_samples`, continua certa;
   - o erro fica nos frames: o `sample_index` do analisador só conta o que entrou no anel, e depois de uma perda de k amostras cada frame é mapeado k amostras mais cedo (`ponytail:` no `capture.rs`).
   - Correção possível (audio-engine, Agente 2): o analisador somar ao `sample_index` as perdas já contadas, ou empurrar zeros quando houver espaço de novo.
2. **Perda no driver** (o WASAPI não entrega o pacote):
   - nada conta essa perda: o contador simplesmente fica atrás;
   - o app só vê o efeito no fim: o `missing_ratio` compara as amostras entregues com o tempo de vídeo tocado, uma razão total, sem dizer quando;
   - a âncora "infere" a perda pela deriva dos offsets, que é o atraso medido acima.
   - **O dado para detectar existe e é ignorado:** o cpal 0.15.3 entrega `InputCallbackInfo::timestamp().capture`, o instante QPC da primeira amostra do pacote (do `GetBuffer` do WASAPI); o `capture.rs` o descarta (`_: &cpal::InputCallbackInfo`).
     - Lacuna por pacote: (capture − capture₀) × taxa − amostras contadas.
     - Se passar de meio pacote, somar a lacuna a `captured_samples` e empurrar o mesmo tanto de zeros no anel, para o `sample_index` não desalinhar.
     - Com isso a âncora não precisa inferir deriva. E, como o QPC é o mesmo relógio do `performance.now()` do WebView, isso também elimina a deriva de cristal do dispositivo.
   - O cpal lê a flag `AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY` do WASAPI, mas não a repassa; o timestamp é o único sinal disponível.
   - ❓ Não medido: a precisão do `qpc_position` por driver, e se ele avança de fato numa perda (é o que a documentação do WASAPI descreve).

**Ordem sugerida, se o `MON_ANCHOR_LOG` real mostrar offsets derivando:**
1. Logar a lacuna por pacote (só diagnóstico, junto do `MON_ANCHOR_LOG`) e ver se ela explica a deriva.
2. Se explicar, fazer a correção no `capture.rs` (Agente 2). A âncora em performance.rs não muda.
3. Se não explicar (deriva sem lacuna = relógio do dispositivo), trocar a mediana por uma reta nos offsets da janela.

## 7. Perda em rajada no driver (T-022-24 sobre o T-022-31, corrigido)

**Como foi medido:** o teste de ponta a ponta do T-022-24 (`performance.rs`) passa pelo caminho real de captura, `audio_engine::analyze_packets` (preenchimento de lacunas, anel, análise).
- Os pacotes têm 10 ms e carimbo do relógio de parede.
- O driver perde B pacotes seguidos a cada P.
- Há quatro cantores: afinado, um semitom acima, 25 ms atrasado e 150 ms atrasado.

Cada rodada da `Session` é comparada com dois `Scorer`:
- **direto:** quadros ideais, sem perda, no tempo da música;
- **furado:** os mesmos quadros que chegaram pelo `analyze_packets`, postos no tempo verdadeiro da música.

A diferença para o furado separa o que é erro de posição (âncora) do que é áudio que não chegou.

**Antes da correção** (Δ = session − Scorer, faixa entre os quatro cantores; "pior nota" = maior |Δ| de pontos numa nota contra o furado):

| Rajada | Áudio faltando | Competitiva | Δ direto | Δ furado | Pior nota |
|---|---|---|---|---|---|
| 3 a cada 230 | 1,1% | sim | 0,0 a −0,1 | −0,1 a +0,1 | 0,022 |
| 5 a cada 230 | 2,0% | sim | 0,0 a −0,5 | 0,0 a −0,2 | 0,090 |
| 10 a cada 230 | 4,1% | sim | −0,2 a −2,1 | −0,2 a −1,0 | 0,182 |
| 10 a cada 150 | 6,6% | não (treino) | −0,4 a −2,6 | −0,4 a −1,5 | 0,095 |
| 10 a cada 100 | 9,8% | não (treino) | −0,5 a −2,6 | −0,5 a −1,4 | 0,095 |
| 10 a cada 80 | 12,3% | não (treino) | −0,7 a −3,8 | −0,2 a −2,6 | 0,182 |

- O corte de 5% (`MAX_MISSING_RATIO`) e o cálculo do áudio faltante estão certos. Acima de 5% a rodada vira treino com "O áudio do microfone teve falhas (x% do áudio não chegou). Esta performance conta como treino."
- Para o cantor afinado e no tempo, o furado dá o mesmo placar que o direto: o buraco em si não custa nada. A session, porém, perdia até 0,3 (rajada de 10) e, nos cantores atrasados, até 1,0 a 2,6 a mais. Isso é erro de posição.

**Causa:** a sincronia periódica que cai no meio de uma rajada.
- Até o preenchimento (no 2º pacote depois da perda), o `captured_samples` fica atrás do relógio de parede pelos pacotes perdidos. A sincronia vê um offset maior em até 100 ms.
- Acima de `RESYNC_MS` (40 ms), a regra do §3 zerava a janela e reancorava nesse único offset errado. Os quadros ficavam até 100 ms adiantados até a sincronia seguinte (250 ms depois).
- Com `RESYNC_MS` = 20, uma rajada de 2 a 3 pacotes já bastaria.

**Provas:**
- Preencher já no 1º pacote atrasado (mutação local no `GapClock`) não muda nada: não é o preenchimento.
- Com `RESYNC_MS` = 150 (local), a rodada com rajadas de 10 a cada 230 bate com o furado: Δ de −0,1 a +0,1, pior nota 0,025.

**Correção (`Session::sync`):** uma sincronia fora de `RESYNC_MS` fica de lado (`suspect`) e não entra na mediana.
- Se a seguinte também estiver fora, é um salto de verdade: a janela recomeça nela.
- Se a seguinte concordar com a âncora, a posta de lado é descartada.
- Custo: um salto real (travada do vídeo, degrau de relógio) é seguido uma sincronia depois (+250 ms).
- Limite: uma rajada de mais de 250 ms cobre duas sincronias e ainda reinicia. Isso fica perto de `FILL_MAX_MS` (500 ms), onde já é reinício de dispositivo.
- O `MON_ANCHOR_LOG` mostra cada uma (`anchor: set aside … off_by=…`) e o resumo traz `set_aside=N`.

**Depois da correção**, 10 a cada 230 (4,1%), session / direto / furado:

| Cantor | Session | Direto | Furado |
|---|---|---|---|
| afinado | 100,0 | 100,0 | 100,0 |
| um semitom acima | 50,1 | 50,2 | 50,2 |
| 25 ms atrasado | 99,8 | 100,0 | 99,8 |
| 150 ms atrasado | 83,7 | 84,6 | 83,5 |

**Teste:** `bursts_of_lost_packets_keep_the_anchor`.
- Com 10 a cada 230 (4,3% perdido), a rodada continua competitiva e bate com o furado: total ≤ 1, mesmas notas, pior nota ≤ 0,04.
- Com 10 a cada 150, vira treino com "(6,6% do áudio não chegou)".
- Sem a correção (mutação `if false && …`), falha com "0 c, 0 ms late: a note moved 0.075".

❓ Não medido: com que frequência rajadas de 5 a 10 pacotes acontecem num driver real. A rodada do `MON_ANCHOR_LOG` (`gaps_over_1ms`, `max_gap`, `set_aside`) vai dizer.
