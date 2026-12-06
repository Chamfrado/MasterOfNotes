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
