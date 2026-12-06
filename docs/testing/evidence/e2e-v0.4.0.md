# E2E real — voz guia e tela da TV (v0.4.0)

- **Data:** 2026-12-05 · **Executado por:** coordenador (Agente 0).
- **Código:** `main` @ dfe4d0b (voz guia e TV). A medição de release foi refeita em 4d23728, com a faixa das notas na largura toda (af8fb0e).
- **Builds:** `tauri build --debug --no-bundle` e `tauri build --no-bundle` (release), os dois com o identificador isolado `com.masterofnotes.e2etest` (overlay de configuração), mais o ONNX Runtime 1.31.1 com o SHA fixado (`cb2fa518…`).
- **Telas:**
  - notebook 1920×1080, principal;
  - segunda tela real **DISPLAY5**, 1920×1080 em x = −1920, não principal;
  - as duas a 144 Hz (rAF de 6,9 ms).
- **Como foi conduzido:**
  - o app real, via CDP (porta 9333), com `connectOverCDP` do Playwright nas duas WebViews (`main` e `tv`);
  - IPC por `window.__TAURI_INTERNALS__.invoke`, eventos por `plugin:event|listen`;
  - o `<audio>` da voz guia (destacado, `new Audio()`) foi localizado pelo gancho em `HTMLMediaElement.prototype.play`.
- **Conteúdo:** uma acapella CC de 60 s, em `.mp4` na pasta da biblioteca de teste. Não foi commitada (Lei 19).
- **Cuidados:**
  - os processos foram encerrados só pelo PID próprio;
  - o servidor da rede local não foi ligado (sem prompt do Firewall), e não houve UAC;
  - o modelo de separação foi **copiado** dos dados do proprietário, só leitura;
  - os dados `com.masterofnotes.e2etest` foram apagados no fim.

## Resultados

### Voz guia (SPEC-020)

| # | Cenário | Resultado | Evidência |
|---|---|---|---|
| G1 | Gerada junto com a referência ("Gerar automaticamente", biblioteca) | ✅ | A referência levou 67 s (build debug). `guides/<id>.m4a`: 731.764 bytes, decodifica em 60 s, `guide_offset_ms = 0`. |
| G2 | Apagar | ✅ | `delete_guide_vocal` → arquivo apagado e coluna NULL; `get_guide_vocal` → `not_found`. |
| G3 | "Preparar voz guia" + cancelar | ✅ | `cancel_generate_reference` no meio → `cancelled`, sem arquivo nem coluna. |
| G4 | "Preparar voz guia" completo | ✅ | Etapas `separate` → `encode`, 75 s (debug). `get_guide_vocal_usage` → `count 1`. |
| G5 | Sincronia no Player | ✅ | A voz guia a 0,5 pausa e continua com o vídeo. Depois de uma busca para 20 s, reposiciona, e a deriva final fica em 9 ms. As leituras de −35 a −71 ms durante a reprodução vêm da resolução do `currentTime`, não de deriva (o reposicionamento só age acima de 50 ms). |
| G6 | Treino pelo motivo da voz guia | ⏳ | No app real, a execução já saiu treino pelo motivo do teste de vazamento (não feito), então o motivo da voz guia não apareceu. Cobertura: o teste `guide_vocal_makes_training_after_the_seek_reason_and_skips_lyrics` (Rust) e o `guide-vocal.e2e` (fake). |

### Tela da TV (SPEC-021)

| # | Cenário | Resultado | Evidência |
|---|---|---|---|
| T1 | Abrir na segunda tela | ✅ | A janela `tv` ficou em (−1920, 3), 1920×1080, `data-tv=on`. `document.hasFocus()` continuou `true` no `main`. O teste real do Agente 1 (SPEC-021 STATUS, 14/14) cobre a posição, a tela cheia, reabrir sem duplicar, fechar junto e o teclado longe da TV. |
| T2 | Entre músicas | ✅ | "Adicione músicas pelo notebook ou pelo celular.", sem QR (servidor desligado). |
| T3 | "Cantar" na Biblioteca com a TV aberta | ✅ | O vídeo toca na TV, e o notebook continua na Biblioteca, com a barra remota. A faixa das notas é desenhada, e o `tv://status` chega a cada ~250 ms. |
| T4 | Barra remota | ✅ | Pausar e Continuar se refletem na TV. A voz guia (0,5) pausa junto com o vídeo. |
| T5 | Encerrar | ✅ | O resultado aparece na TV, com `performanceId 1`, e sai treino (o motivo do teste de vazamento, que não foi feito). |
| T6 | TV fechada no meio | ✅ | O notebook mostra "A tela da TV foi fechada; a música foi interrompida.". `tv://closed` chega uma vez, e as execuções gravadas continuam em 1 (nada gravado). |
| T7 | Privacidade | ✅ | Nos dados do app de teste, o único arquivo de áudio é `guides/<id>.m4a`. Não há nada com o som do microfone. |
| T8 | Dados do proprietário | ✅ | `com.masterofnotes.app` e `.karaoke` (Roaming + Local) têm o mesmo conjunto de 732 arquivos antes e depois. |

### Desempenho (R11, Lei 08)

`tick → UI` = `video.currentTime·1000 − feedback.tMs` em cada tick com `feedback`, com `latencyOffsetMs = 0`. É o mesmo método de [performance-desktop.md](../performance-desktop.md).

| Build | Janela | n (com feedback) | p50 | p95 | máx | Intervalo entre ticks p50 / p95 |
|---|---|---|---|---|---|---|
| debug | TV | — | 91,1 | 102,8 | 248,6 | 29,2 / 40,2 |
| debug | notebook | — | 83 | 105 | — | — |
| release (faixa estreita) | TV | 341 | 60,6 | 73,0 | 79,2 | 28,9 / 38,2 |
| release (faixa estreita) | notebook | 318 | 24,4 | 28,7 | 32,1 | 28,4 / 37,4 |
| release (faixa larga) | TV, rodada 1 | 341 | 40,3 | 44,8 | 45,9 | 28,7 / 37,7 |
| release (faixa larga) | TV, rodada 2 | 328 | 27,8 | 32,4 | 34,0 | 28,7 / 37,8 |
| release (faixa larga) | notebook | 318 | 26,7 | 30,7 | 31,8 | 28,6 / 37,5 |

- **R11 atendida:** p95 ≤ 80 ms na janela da TV em todas as rodadas de release (a pior foi 73,0).
- **Variação entre rodadas:** dentro de uma rodada, p95 − p50 fica em 4–12 ms. Entre rodadas, o nível muda até ~33 ms, na TV e no notebook. Isso bate com a âncora da sincronização, que só ressincroniza acima de 40 ms de erro: cada execução começa com um desvio constante dentro dessa faixa. Não é efeito da janela da TV.
- **Causas descartadas na 1ª rodada** (TV 36 ms acima do notebook):
  - taxa de quadros: as duas telas a 144 Hz;
  - apresentação do vídeo: `currentTime − mediaTime` no rVFC difere 6 ms;
  - carga da thread principal: lag do event loop p95 ≈ 1 ms nas duas, sem long tasks.
- **Memória** (release, cantando): veja [performance-desktop.md](../performance-desktop.md#v040-duas-janelas).

## Achados

| ID | Severidade | Achado | Estado |
|---|---|---|---|
| E1 | MÉDIO | **A faixa das notas ficava estreita** (292×238 na TV de 1920×1080): o `<canvas>` com só `left/right` não estica. Achado pelo Agente 5 nas capturas e confirmado aqui. | ✅ Corrigido em af8fb0e (largura explícita), com teste no `tv.e2e` (largura > 80% da tela). |
| E2 | BAIXO | Na captura `tv-cantando`, um "Sol4" grande aparece por cima da faixa das notas. O QA mostrou que ele vem do vídeo sintético de teste, visto através do fundo translúcido da faixa, e não do `PitchIndicator`. Há um risco menor e real: a faixa em `top-[22%]` pode encostar na faixa de cima em telas largas ou com Texto grande. | ⏳ QA v0.4.0 Q8. |
| E3 | INFO | A latência absoluta do build debug (p95 ~103 ms) passa da meta, mas o release fica bem abaixo. A meta vale para o release, como na medição da v0.1. | — |

## Não exercitado
- O job do YouTube gravando a voz guia (os três caminhos do `jobs.rs`): o gancho não tem teste automático, porque o `guide::save` exige o `AppHandle` real (SPEC-020 STATUS, Agente 1). Fica para o uso real ou para o QA.
- A fila com início automático na TV real, e o QR com o servidor ligado (ligar o servidor dispara o prompt do Firewall). Os dois estão cobertos pelo `tv.e2e` no fake.
- O "main com foco continua com foco" depois de um clique humano (SPEC-021 STATUS, Agente 1).
