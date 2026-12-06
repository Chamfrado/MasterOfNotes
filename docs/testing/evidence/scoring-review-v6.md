# 6ª rodada de QA: sondas de justiça da pontuação, e o v6 (T-022-02)

Revisor: Agente 4 · 2026-12-06 · `agent-4/improve-scoring` (main @ ede881c + `agent-2/improve-pitch` @ c9810d1) · `ALGORITHM_VERSION = 6`.

**Método.** O v5 e o v6 rodam sobre o mesmo áudio. O v5 é o `scorer.rs` de main @ ede881c, incluído como módulo. Os dois rodam no mesmo pipeline, com a correção do YIN do Agente 2 (T-022-01), então a diferença entre eles é só a mudança deste ciclo.

São 9 sondas, todas executadas (≈ 62 s). A cópia arquivada está em [scoring-review-v6-probes.rs](scoring-review-v6-probes.rs).

A voz é sintética e realista: vogal /a/ com formantes, jitter de 1 %, shimmer de 10 % e deriva de ±15 c, mais a semente de cada execução. Dificuldade Normal, salvo indicação. Nenhum áudio de terceiros.

**Veredito.** Achei **um caso ALTO**, corrigido no v6: a latência residual da âncora de sincronia. Ela é erro do sistema, não do cantor. Ficam registrados ainda 1 achado médio e 2 baixos, todos sem mudança.

**Decisão pendente (coordenador e proprietário).** A SPEC-006 v5 e o `release-process.md` (passo 5) pedem evidência de voz real para mudar a pontuação. O v6 não ajusta nada à voz: ele mede e absorve um erro do relógio, o mesmo para qualquer voz, com a faixa de ±40 ms medida no E2E real da v0.4.0. Mesmo assim, ele muda notas existentes (tabela no fim) e precisa desse OK antes de entrar numa release.

## Achados

| # | Severidade | Achado | Situação |
|---|---|---|---|
| J1 | **ALTO** | **Latência residual de ±40 ms.** O cantor perfeito perde até 13 pontos em notas de 150 ms, 23 em notas ligadas de 120 ms e 27 em notas destacadas de 120 ms. Essa é a tolerância da âncora: cada execução começa com um desvio constante nessa faixa. Em notas de 1 s a perda é de até 3,2 pontos, e na frase mista, de até 3,9. Em notas de até 100 ms quase não há perda, porque o N4 já procura até 30 ms. Por isso aparece um degrau entre 100 e 120 ms. É também a principal causa da variação da mesma voz entre execuções (P8). | **Corrigido no v6** |
| J2 | Média | **Vibrato largo em nota longa.** ±100 c dá 99,9, mas ±120 c cai para 78,3 e ±130 c para 58,1. A extensão do vibrato de cantores líricos profissionais chega a cerca de ±120 c (❓ Prame, 1997, citado de memória, não conferido). | Sem mudança: conflita com a meta E1 (senoide ±150 c ≤ 50), que é proteção contra exploit. Sugestão abaixo. |
| J3 | Baixa | **Respiração dentro da frase custa a duração dela.** Respirar 100 ms antes de cada nota longa custa cerca de 4 pontos numa frase muito densa (6 respirações em 11 notas). É proporcional e igual para todo mundo. | Registro |
| J4 | Baixa | **Diminuendo no fim da nota.** Volume caindo −40 dB nos últimos 30 % custa cerca de 5,5 pontos: o detector perde a voz fraca e esses frames contam como não cantados. Parar 15 % antes custa cerca de 11. | Registro |

Sem achado: a oitava trocada (−12, +12, troca no meio da música ou da nota: 99,8–100), a desafinação constante de +30 c (curva estável entre músicas: Normal 93,3–94,1) e a sustentação com a afinação caindo (−100 c no último quarto: 94–95).

## O v6

Uma execução carrega um desvio de sincronia constante de até `RESYNC_MS` = 40 ms. O `performance.rs` só reancora acima disso, e o primeiro âncora já nasce com o atraso do `currentTime` do vídeo. Esse desvio não é do cantor.

No `Scorer::finish`, a nota final passa a ser **a melhor entre os frames deslocados em bloco** por 0, ±10, ±20, ±30 e ±40 ms. Em empate, fica o menor deslocamento.

- Só um desvio **constante na execução inteira** é perdoado. O tempo de cada nota continua medido como antes: atrasar uma nota e adiantar outra não ganha nada.
- O `running_score` ao vivo continua no deslocamento 0, então a nota final pode sair um pouco acima dele.
- Os tempos de nota do resultado (`notes[].startMs`, usados no modo gate da letra) continuam sendo os da referência.
- `scoring_engine::SYNC_TOLERANCE_MS` (novo, público) e o `RESYNC_MS` do `performance.rs` agora são a mesma constante. Se a tolerância de reancoragem mudar, a busca muda junto.
- **Custo:** 8 pontuações a mais no fim da música. Música de 5 min com 1000 notas: v5 0,16 ms, **v6 324 ms** (P9). O `finish` já roda fora da tela, antes da análise da letra, que leva segundos.

**Intencional, e com custo conhecido:**

- **Atraso próprio do cantor:** quem canta **sempre** até 40 ms atrasado (ou adiantado) deixa de pagar por isso, como se a culpa fosse do relógio. Abaixo de 40 ms o sistema não separa as duas coisas, e o ritmo já dava nota cheia até 80 ms por nota. Na voz real, um amador sempre 150 ms atrasado ganha de 6 a 7 pontos (seção "Voz real").
- **Soma com o N4:** a busca global se soma ao `short_reach` das notas curtas. O alcance efetivo de uma nota < 120 ms passa a ser `short_reach` + 40 ms, ou seja, até 70 ms.
- **Deriva:** entre um reancoramento e outro, o desvio deriva dentro de ±40 ms. A busca acha o melhor desvio **constante**, então absorve a maior parte, mas não zera (dente de serra no P1: 99,9–100).
- **Critério de escolha:** a busca escolhe pelo total (0,65·P + 0,20·R + 0,15·S), não só pela afinação. O ritmo (onset) é o sinal mais sensível ao tempo, e por isso é o que melhor estima a sincronia. Efeito colateral medido na voz real: em 2 de 44 casos (20 da voz real e 24 sintéticos), o `pitch` no deslocamento escolhido fica abaixo do deslocamento 0. Na a1, de 0,8588 para 0,8538 (−0,005), com a nota +0,3; num amador, −0,003. São trocas pequenas e legítimas, e não empates, então o `pitch` como desempate não mudaria nada. Não adotei.

## Sondas (v5 × v6)

### P1: latência residual constante, cantor perfeito

| Música | v5 em −40 / 0 / +40 ms | v5: faixa em ±40 ms | v6: faixa em ±40 ms |
|---|---|---|---|
| Regressão (notas de 1 s, pausas) | 98,4 / 100 / 96,8 | 96,8–100 (Δ 3,2) | **100–100** |
| Frase ligada (150–1200 ms) | 98,7 / 100 / 96,1 | 96,1–100 (Δ 3,9) | **100–100** |
| Corrida ligada de 150 ms | 93,4 / 100 / 86,6 | 86,6–100 (Δ 13,4) | **100–100** |
| Corrida ligada de 100 ms (N4) | 100 / 100 / 98,7 | 98,7–100 (Δ 1,3) | **100–100** |

Deriva dentro da tolerância (dente de serra de 0 a +40 ms a cada 4 s, com reancoragem): na corrida de 150 ms, 95,9 → **99,9**; na frase, 98,9 → **100**.

### P2: vibrato em notas de 3 s (5,5 Hz, salvo indicação)

| Vibrato | ±0 | ±50 | ±100 | ±120 | ±130 | ±150 | ±200 | ±130 a 4,5 Hz | ±130 a 7 Hz | reto 300 ms + ±130 |
|---|---|---|---|---|---|---|---|---|---|---|
| v5 | 100 | 100 | 99,8 | **78,3** | **58,1** | 30,3 | 5,8 | 51,1 | 68,7 | 66,9 |
| v6 | 100 | 100 | 99,9 | 78,3 | 58,1 | 30,3 | 5,9 | 51,1 | 69,0 | 66,9 |

**Leitura (J2).** O degrau entre ±100 e ±130 c vem do termo de espalhamento (`3,5 × (espalhamento − 60 c)`). O espalhamento de uma senoide é 0,64 × a extensão: ±120 c espalha 76 c, ou seja, 16 c além do livre, o que vira 56 c de erro.

Afrouxar esse termo derruba a meta E1 (senoide ±150 c ≤ 50, hoje 30,3, e a aleatória ±150 c, hoje 39,6) sem evidência de voz real.

**Sugestão para a calibração com voz real:** se gravações líricas autorizadas mostrarem vibratos de ±110–130 c, testar o limite livre em 75 c com peso 5. Na conta (senoide), isso deixa ±120 c quase livre (≈ 6 c de erro), põe ±140 c em cerca de 70 c e ±150 c em cerca de 100 c, contra 122 c hoje. Depois, revalidar a tabela E1 inteira.

### P3: notas curtas, cantor perfeito

| Notas (corrida ligada) | 60 ms | 80 ms | 100 ms | 120 ms | 150 ms | 200 ms |
|---|---|---|---|---|---|---|
| v5, sem atraso | 100 | 100 | 100 | 100 | 100 | 100 |
| v5, −40 ms | 100 | 100 | 100 | **90,2** | 93,4 | 95,5 |
| v5, +40 ms | 98,2 | 98,4 | 98,7 | **77,0** | 86,6 | 91,1 |
| **v6, ±40 ms** | 100 | 100 | 100 | **100** | **100** | **100** |

Destacadas, com pausa de 60 ms, em +40 ms: no v5, 80 ms → 90,0, 100 ms → 84,0 e 120 ms → **73,3** (−40 ms: 86,7). No **v6, 100 em todos.**

**Leitura.** Sem erro de sincronia, a nota curta já era justa. O que pesava era a sincronia, e mais nas notas de 120–200 ms, que ficam logo acima do alcance do N4.

### P4: sustentação que cai no fim (igual no v5 e no v6)

| Caso | Notas de 1 s | Notas de 3 s |
|---|---|---|
| Afinação cai −30 / −60 / −100 c no último quarto | 99,9 / 98,7 / 95,4 | 99,9 / 97,9 / 94,0 |
| Volume cai −40 dB nos últimos 30 % (J4) | 94,8 | 94,4 |
| Para 15 % / 30 % antes | 89,6 / 77,6 | 88,5 / 76,5 |

### P5: respirações dentro da frase (frase ligada)

| Caso | v5 | v6 |
|---|---|---|
| Sem respirar | 100 | 100 |
| Respira 100 / 150 / 250 ms antes de cada nota ≥ 300 ms (6 por frase) | 92,9 / 88,9 / 87,0 | 95,7 / 91,7 / 89,8 |
| Entra 150 ms atrasado depois de respirar (1 nota em 3) | 91,0 | 94,1 |

**Leitura (J3).** No v6, a melhora de cerca de 3 pontos vem da sincronia. O cantor sintético atrasa as entradas de forma sistemática, e o v6 perdoa até 40 ms desse atraso.

A respiração continua custando o tempo que dura. Perdoar silêncios curtos no fim da nota premiaria o staccato. Fica para a voz real.

### P6: oitava trocada

| Caso | Regressão | Frase |
|---|---|---|
| −12 (homem cantando melodia de mulher) / +12 | 100 / 100 | 100 / 100 |
| −12 na 1ª metade, na oitava depois | 100 | 100 |
| Desce a oitava no meio de cada nota | 100 | 99,8 |
| −24 (C2–A2, abaixo da faixa útil do detector) | 89,3 → 89,8 | 99,8 → 100 |

### P7: desafinação constante (v5 = v6 a ±0,3)

| Desvio | Fácil | Normal | Difícil |
|---|---|---|---|
| +15 c | 100 | 99,5–99,8 | 96,2–96,8 |
| **+30 c** | 99,6–99,8 | **93,5–94,1** | 85,6–85,9 |
| −30 c | 99,8 | 93,0–93,6 | 85,0–85,3 |
| +45 c | 93,5–94,7 | 80,3–81,0 | 70,8–71,4 |

As três músicas (regressão, frase, notas de 3 s) ficam a menos de 1 ponto entre si, e o desvio para cima custa o mesmo que para baixo.

### P8: a escala separa os níveis? (5 execuções por nível, semente e latência ±40 ms variam)

| Nível | Regressão v5: média (faixa) | Regressão v6 | Frase v5 | Frase v6 |
|---|---|---|---|---|
| Perfeito | 98,9 (96,8–100) | **100,0 (100–100)** | 99,1 (96,2–100) | **100,0 (100–100)** |
| Profissional (vibrato ±60, entra 30 ms depois, respira 80 ms) | 92,7 (92,5–93,0) | 92,9 (92,7–93,1) | 88,0 (**84,0–91,2**) | 90,5 (**89,8–91,2**) |
| Quase (+15 c, entra 60 ms depois, scoop 50 c) | 86,5 (85,2–87,5) | 86,9 (86,5–87,5) | 78,0 (73,7–80,0) | 80,8 (77,0–82,5) |
| Bom amador (+30 c, 100 ms, scoop 100 c) | 74,2 (71,8–75,8) | 75,7 (74,7–77,1) | 63,3 (59,8–68,0) | 67,7 (63,5–72,5) |
| Amador (+50 c, 150 ms, scoop 150 c) | 53,2 (50,9–55,1) | 55,2 (53,4–57,2) | 47,8 (44,2–53,9) | 50,2 (46,7–57,5) |

**Leitura.** A ordem dos níveis se mantém, com médias separadas por 7 a 20 pontos.

No v6, a variação da mesma voz entre execuções cai onde a sincronia pesava: o profissional na frase passa de 7,2 para 1,4 pontos, e o perfeito de 3,8 para 0.

Nos amadores a faixa continua larga (9–11 pontos). Ela vem do próprio canto, com atraso e desvio por nota sorteados por execução, e não do sistema.

## Notas que mudam (golden de `tests/regression.rs`, v5 → v6)

| Caso | v5 | v6 | Por quê |
|---|---|---|---|
| `delay_200` (atraso de 200 ms na execução toda) | 73,1 (R 0,448) | **79,8** (R 0,630) | 40 ms do atraso viram sincronia (equivale a 160 ms) |
| `hold_previous_150` (segura a nota anterior 150 ms em cada nota) | 72,6 | **81,9** | Idem: equivale a 110 ms |
| `early_400` (entra 400 ms antes) | 68,1 | **70,6** | Idem na afinação; o ritmo continua 0 |
| `e1_trill_100` (exploit) | 26,5 | **27,3** | YIN do Agente 2 (27,1) + o v6 (26,6); continua ≤ 50 |
| `e1_random_150` (exploit) | 39,4 | **39,6** | Continua ≤ 50 (margem de 10,4) |
| `siren`, `human_vibrato_75` | 0,1 / 99,9 | 0,1 / 99,9 | Só a 3ª casa decimal |
| Os outros 7 | — | iguais | |

As linhas de aceitação com atraso constante (`delay_of_200ms…`, `a3_early_and_late…`, `a3_short_rests…`) passam a somar `SYNC_TOLERANCE_MS` ao atraso de entrada, para manter o significado da meta: o atraso do cantor **além** do erro do sistema. As metas em si não mudaram.

Os três testes de unidade de onset (simetria, entrada adiantada pela pausa curta, segurar a nota anterior) rodam no alinhamento fixo (`run_aligned`), com os valores do v5 intactos.

O teste novo `a_constant_sync_offset_within_the_tolerance_costs_nothing` falha sem a busca: com a busca desligada, −40 ms dá 86,0.

## Voz real (T-022-09)

**Método.** Quatro acapellas CC (a1–a4, 44,1 kHz, 3 a 4 min cada), só locais em `C:/tmp`, nunca no repositório (Lei 19).

- **Referência:** para cada voz, a referência sai da própria voz pelo caminho real de extração (`song_analysis::transcribe`, o mesmo do "Gerar automaticamente", sem a separação, porque a acapella já é a voz limpa).
- **Execução:** a mesma voz é pontuada contra essa referência com desvios constantes de 0, ±20 e ±40 ms, no v5 e no v6.
- **Teste:** `#[ignore]`, local (`crates/song-analysis/tests/qa_acapella_sync.rs`, precisa de `MON_ACAPELLA_DIR`), com cópia arquivada em [scoring-review-v6-acapella.rs](scoring-review-v6-acapella.rs). Executado: 1/1, 82 s.

### A mesma voz, deslocada

| Voz | Notas na referência | v5: −40 / −20 / 0 / +20 / +40 ms | v5: faixa | v6: −40 / −20 / 0 / +20 / +40 ms | v6: faixa | Viés do v6 em 0 ms |
|---|---|---|---|---|---|---|
| a1 | 299 | 77,5 / 81,0 / 82,7 / 83,0 / 79,1 | 77,5–83,0 (Δ 5,5) | 82,7 / 83,0 / 83,0 / 83,0 / 83,0 | Δ 0,3 | +0,3 |
| a2 | 268 | 78,4 / 80,6 / 82,1 / 82,8 / 79,8 | 78,4–82,8 (Δ 4,4) | 82,1 / 83,4 / 83,4 / 83,4 / 83,4 | Δ 1,3 | +1,3 |
| a3 | 343 | 58,8 / 64,0 / 65,4 / 65,0 / 62,2 | 58,8–65,4 (Δ 6,6) | 65,4 em todos | Δ 0,0 | 0,0 |
| a4 | 269 | 91,3 / 93,6 / 94,3 / 92,9 / 89,7 | 89,7–94,3 (Δ 4,6) | 94,3 em todos | Δ 0,0 | 0,0 |

**Leitura.**

- **Estabilidade:** no v5, a mesma voz varia 4,4 a 6,6 pontos só pelo desvio de sincronia. No v6, varia de 0 a 1,3.
- **Por que a a2 em −40 fica abaixo:** o melhor alinhamento natural dela está em +20 ms. Com os frames em −40, seria preciso deslocar +60 ms, além da busca.
- **Viés do "melhor de 9" com desvio 0:** de 0 a +1,3 pontos. A própria referência gerada automaticamente fica de 0 a 20 ms fora do canto (o pico do v5 de a1/a2 está em +20 ms). Ou seja, o erro de tempo já existe também na extração, e não só na âncora.
- **Nota absoluta:** a voz contra a própria referência não dá 100 (65–94). A referência automática não é perfeita (segmentação, ornamentos), e isso é igual no v5 e no v6.

### Quem canta mal, na mesma referência (sintético)

| Cantor sintético | v5: −40 / 0 / +40 ms | v6: −40 / 0 / +40 ms | Viés do v6 em 0 ms |
|---|---|---|---|
| a1: amador (+50 c, entra 150 ms atrasado, scoop de 150 c) | 55,7 / 48,8 / 42,6 | 58,3 / 55,7 / 48,8 | **+6,9** |
| a2: amador | 60,3 / 54,2 / 48,5 | 62,6 / 60,3 / 54,2 | **+6,1** |
| a3: amador | 55,1 / 47,7 / 39,1 | 56,8 / 55,1 / 47,7 | **+7,4** |
| a4: amador | 62,1 / 56,2 / 50,2 | 64,4 / 62,1 / 56,2 | **+5,9** |
| a1–a4: afinado e no tempo, mas erra 1 nota em 3 por um tom | 57,7–68,6 / 60,5–70,3 / 55,0–67,0 | 60,5–70,3 nos três desvios | **0,0** |

**Leitura (o custo).**

- **Nota errada:** a busca **não salva quem erra a nota**. O cantor que erra 1 nota em 3 ganha 0,0.
- **Atraso constante:** quem entra **sempre** atrasado ganha 6 a 7 pontos, porque 40 ms do atraso de 150 ms viram "sincronia" e passam a contar como 110 ms. É o limite conhecido do v6: abaixo de 40 ms, o sistema não separa o atraso constante do cantor do erro do relógio.
- **O que reduziria esse custo:** uma âncora mais precisa e uma tolerância menor, que andam juntas, porque o `RESYNC_MS` e o `SYNC_TOLERANCE_MS` são a mesma constante. Com ±20 ms, o ganho do atrasado cairia pela metade, mas a voz real voltaria a variar até cerca de 3 pontos, pela tabela do v5 acima.

## Ritmo e sustentação no tom do cantor (T-022-18)

**Problema.** Quem canta a música inteira meio tom acima, com o ritmo certo, era punido três vezes pelo mesmo erro. Com +100 c no Normal, cada quadro vale p = 0,46. O ritmo e a sustentação só contam a partir de uma precisão de 0,5, e o início da nota só é achado com p ≥ 0,5. Por isso os dois caíam para 0, e a nota ficava em ~31. Desafinação constante é comum em amador: é o tom alto ou baixo demais para a voz dele.

**Duas opções estudadas** contra o v6, com as mesmas sondas e as mesmas acapellas. A cópia arquivada está em [scoring-review-v6-coupling.rs](scoring-review-v6-coupling.rs).

- **A, rampa larga:** ritmo e sustentação usam uma rampa de afinação própria, que chega a 0 em 2 semitons. É a ideia do pedido.
- **B, tom do cantor:**
  - estima o desvio constante do cantor: a mediana do erro, em cents, dos quadros com voz dentro das notas;
  - pontua as notas de novo contra a melodia deslocada por esse desvio;
  - cada nota fica com `max(R, w·R_tom)` e `max(S, w·S_tom)`;
  - `w = rampa(|desvio|, T_full, 200 c) · rampa(P_tom, 0,7, 0,4)`;
  - a afinação nunca é recalculada.

  O segundo fator (o cantor segue a melodia deslocada?) entrou depois da 1ª rodada. Sem ele, a nota fixa e o murmúrio ganhavam de 2,5 a 3,7 pontos.

### Sondas sintéticas (voz realista, Normal)

| Caso | v6 antes | A | **B (adotada)** |
|---|---|---|---|
| +50 c constante (3 músicas) | 75,9–76,5 | 83,1–83,6 | **83,8–84,1** |
| +100 c constante (3 músicas) | 31,0–32,8 | 42,4–50,0 | **51,1–51,4** |
| −100 c constante (3 músicas) | 30,3–31,0 | 46,7–50,0 | **49,6–50,1** |
| +100 c, Fácil / Difícil (regressão) | 50,4 / 26,1 | 63,3 / 43,8 | **63,4 / 45,4** |
| +200 c constante | 0,0–1,2 | 0,2–4,6 | **0,3–1,6** |
| Perfeito / profissional | 100 / 90,6–92,9 | igual (frase 91,2) | **igual** |
| Amador +50 c, 150 ms atrasado | 49,5–55,3 | 55,7–60,6 | **49,5–58,0** |
| Amador meio tom (+100 c ±50 % por nota, 100 ms) | 27,2–36,9 | 41,5–48,8 | **40,4–42,4** |
| Meio tom com ritmo perfeito (+100 c ±50 %) | 31,6–37,1 | 47,0–49,8 | **46,5–50,0** |

### Trapaças (Normal; Fácil entre parênteses)

| Trapaça | v6 antes | A | **B (adotada)** |
|---|---|---|---|
| E1 trinado ±100 c a 6 Hz (regressão / frase) | 28,2 / 30,2 | **44,8 / 46,2** | 28,2 / 30,2 |
| E1 senoide ±150 c a 5,5 Hz | 29,6 / 33,5 | **49,5 / 52,4** | 29,6 / 33,5 |
| E1 aleatória ±150 c | 39,3 / 63,5 | 45,9 / 71,2 | 39,3 / 63,5 |
| E1 +1 st / +11 st a cada 100 ms | 19,9 / 21,8 | 34,4 / 34,6 | 19,9 / 21,8 |
| Sirene de 1 oitava | 0,0 / 0,6 | igual | igual |
| Nota fixa contínua (melhor de 12) | 22,0 (25,1) / 20,9 (21,6) | 24,5 / 21,6 | 22,0 (25,1) / 20,9 (21,6) |
| Murmúrio: nota fixa só dentro das notas (melhor de 12) | 25,9 (29,7) / 20,9 (21,8) | 29,9 / 21,8 | 25,9 (29,7) / 20,9 (21,8) |
| Fala ritmada: sílaba de 180 ms no início de cada nota, 3 variantes (melhor de 12) | 3,0–6,5 / 12,2–14,4 | 4,0–7,1 / 13,8–16,2 | 3,0–6,5 / 12,2–14,4 |

**A está descartada.** Os exploits E1 sobem de 6 a 20 pontos, e a senoide da frase passa de 50. A rampa larga dá crédito a qualquer quadro perto de qualquer nota.

**B não dá nada a nenhuma trapaça:** todas ficam idênticas ao v6. Uma trapaça não segue a melodia em tom nenhum (P_tom ≤ 0,32 nas execuções impressas), e o crédito some.

### Voz real (4 acapellas CC, referência da própria voz, Normal)

| Voz | 0 c | +50 c: v6 → B | +100 c: v6 → B (Fácil / Difícil em B) | −100 c: v6 → B | Amador +50 c: v6 → B | Amador meio tom: v6 → B | Erra 1 nota em 3: v6 → B |
|---|---|---|---|---|---|---|---|
| a1 | 83,0 | 70,6 → 76,1 | 36,2 → **48,2** (61,1 / 41,5) | 27,9 → 40,0 | 55,7 → 56,7 | 34,9 → 39,6 | 69,8 → 69,8 |
| a2 | 83,4 | 74,5 → 79,3 | 39,1 → **51,1** (64,4 / 44,4) | 25,1 → 36,5 | 60,3 → 62,9 | 35,8 → 43,4 | 70,3 → 70,3 |
| a3 | 65,4 | 54,3 → 58,9 | 29,0 → **36,6** (48,2 / 30,4) | 23,7 → 32,1 | 55,1 → 55,3 | 36,0 → 39,2 | 60,5 → 60,5 |
| a4 | 94,3 | 70,8 → 78,7 | 31,5 → **47,1** (60,2 / 40,7) | 33,2 → 49,6 | 62,1 → 65,8 | 36,8 → 45,2 | 61,7 → 61,7 |

**Leitura.**
- O meio tom constante sobe de 29–39 para 37–51 no Normal, entre 7,6 e 15,6 pontos.
- A a3, a voz que já cantava pior (65 em 0 c), fica abaixo da faixa de 45–55, porque o ritmo e a sustentação dela já eram baixos.
- Quem erra a nota continua sem ganho nenhum.
- O amador do T-022-09 ganha de 0,2 a 3,7 pontos.

### O que mudou (`scorer.rs`, `finish_aligned`)
- `key_offset()` dá a mediana do erro; `transposed()` faz uma pontuação nova com os alvos deslocados.
- A mesclagem por nota só **aumenta** ritmo e sustentação. Com desvio ≤ T_full, nada muda.
- O `running_score` ao vivo fica sem isso, como a busca de sincronia. A nota final pode sair acima dele quando o tom está deslocado.
- **Custo:** o `finish` faz uma pontuação extra por deslocamento de sincronia, só quando o desvio passa de T_full. Música de 5 min com 1000 notas, em release: 0,27 s → 0,57 s.
- `ponytail:` é um desvio único para a música inteira. Desvio por frase só se cantores que derivam (não um intervalo constante) precisarem.

### Golden e metas
- **Golden:** só o `plus_75_cents` muda, de 51,7 (R 0,285) para **66,8** (R 0,714). Os outros 13 ficam iguais, incluindo `e1_*` e `siren`. A versão continua 6.
- **SPEC-006 A4 (c):** a meta "+90 c ≤ 40 no Normal" deixa de valer por construção. Agora +90 c dá 56,8 e +100 c dá 50,1.
  - Os testes passam a pedir +100 c entre 45 e 55 no Normal: `a4_constant_semitone_scores_45_to_55`, `a4_constant_detune_on_the_regression_song` e o teste de unidade da curva.
  - Continuam valendo a curva monótona e a queda de no máximo 10 pontos em 10 c (maior queda: 6,3 / 6,7 / 6,6).
  - **A SPEC-006 e o `scoring-accuracy.md` precisam ser atualizados pelo coordenador.**
- **Testes novos e alterados:**
  - `a_key_offset_needs_a_singer_who_follows_the_melody` (novo): o murmúrio numa altura só tem desvio de −100 c e continua com R = S = 0; o meio tom constante ganha ritmo.
  - `exact_frames_give_exact_metrics`: +60 c agora dá R = S = 0,8 e nota 76,7.
  - `vibrato_is_not_detune`: o vibrato em torno de +100 c continua com P < 0,5 e nota ≤ 55.

## Tolerância de sincronia menor: harness e 1ª medição (T-022-11, passo 2)

**Método.**
- **Harness local** (cópia arquivada em [scoring-review-v6-tolerance-m1.rs](scoring-review-v6-tolerance-m1.rs)): o `scorer.rs` atual é copiado com só o `SYNC_TOLERANCE_MS` trocado (40 / 20 / 15 / 10 / 0). Nada muda no código de produção.
- **Execução:** a mesma voz real é pontuada com desvios constantes de −40 a +40 ms. O `MON_OFFSETS` troca a lista quando sair a medição do app real.
- **Medida:** a faixa da nota (máx − mín) entre os desvios dentro de ±5, ±10, ±20 e ±40 ms. É o resíduo da âncora que a busca precisa cobrir.
- **Sintéticos** na referência de cada voz, com desvio 0. Executado: 1/1, 207 s (release).

| Voz | Tolerância | Nota em 0 ms | Faixa ±5 | ±10 | ±20 | ±40 |
|---|---|---|---|---|---|---|
| a1 | 40 / 20 / 10 / 0 | 83,0 / 83,0 / 83,0 / 82,7 | 0,3 / 0,3 / 0,3 / 0,5 | 0,3 / 0,3 / 0,6 / 1,2 | 0,3 / 0,6 / 1,5 / 2,3 | 0,6 / 2,3 / 3,7 / 5,8 |
| a2 | 40 / 20 / 10 / 0 | 83,4 / 83,4 / 83,4 / 82,1 | 0,2 / 0,2 / 0,2 / 1,2 | 0,2 / 0,2 / 1,3 / 2,2 | 0,2 / 1,3 / 2,2 / 2,8 | 1,3 / 2,8 / 3,5 / 5,0 |
| a3 | 40 / 20 / 10 / 0 | 65,4 em todas | 0,3 / 0,3 / 0,3 / 0,4 | 0,3 / 0,3 / 0,3 / 0,8 | 0,3 / 0,3 / 0,8 / 1,4 | 0,3 / 1,4 / 3,2 / 6,6 |
| a4 | 40 / 20 / 10 / 0 | 94,3 em todas | 0,1 / 0,1 / 0,1 / 0,5 | 0,1 / 0,1 / 0,1 / 0,7 | 0,1 / 0,1 / 0,7 / 1,5 | 0,1 / 1,5 / 3,2 / 4,7 |

**15 ms é igual a 20 ms.** A busca anda em passos de 10 ms (`round(15/10) = 2` passos), e as tabelas de 15 e 20 saíram idênticas. As escolhas reais são 40, 20, 10 ou 0.

| Sintético na referência da voz (desvio 0) | 40 | 20 | 10 | 0 ms |
|---|---|---|---|---|
| Afinado, sempre 30 ms atrasado (a1–a4) | 97,9–99,3 | 97,9–99,3 | 97,5–98,6 | 95,7–97,4 |
| Afinado, sempre 150 ms atrasado | 79,2–84,5 | 75,5–81,3 | 73,0–79,4 | 65,2–74,2 |
| Amador (+50 c, 150 ms, scoop) | 55,3–65,8 | 52,1–62,9 | 50,2–61,2 | 47,8–58,8 |
| Erra 1 nota em 3 (um tom) | 60,5–70,3 | igual | igual | igual |

**Leitura preliminar** (falta o resíduo medido no app real):
- **Com o resíduo da âncora nova dentro de ±10 ms** (modelo do T-022-11: p95 de 3–5 ms em volta de um viés constante):
  - em **20 ms**, a mesma voz varia 0,1–0,3, igual a 40 ms;
  - em **10 ms**, até 1,3 (a2).
- **O custo conhecido do v6** (quem atrasa sempre ganha): ao passar de 40 para 20 ms, o afinado que entra 150 ms atrasado perde 3,2–4,1 pontos e o amador perde 2,9–3,9. Quem erra a nota não muda.
- **Candidata: 20 ms.** Ela dá a mesma estabilidade de 40 ms com um resíduo de até ±10 ms, e corta cerca de 30 % do ganho do atrasado.
- **Ao adotar:** o `RESYNC_MS` do `performance.rs` deixa de ser `= SYNC_TOLERANCE_MS` e fica em 40 ms, porque ele é a detecção de salto, não o resíduo.

## M1 (backlog da SPEC-006) na voz real

**Pergunta.** Um ornamento de ~200 c dentro de uma nota longa zera também os frames afinados vizinhos? O balanço (E1) é medido numa janela de ±600 ms. Isso acontece em voz real?

**1. Quanto o termo de balanço custa à voz real.** Comparei a nota atual com a mesma pontuação com `SWING_WEIGHT = 0`. Isso é um limite superior: inclui a oscilação de verdade, não só o dano colateral.

| Voz | Notas | Atual | Sem o balanço | Δ | Notas que perdem > 10 pontos (> 25) | Pior nota |
|---|---|---|---|---|---|---|
| a1 | 298 | 83,0 | 87,8 | +4,8 | 60 (11) | −76 (910 ms) |
| a2 | 268 | 83,4 | 86,3 | +2,9 | 10 (5) | −62 (1120 ms) |
| a3 | 343 | 65,4 | 73,4 | +8,0 | 30 (20) | −66 (860 ms) |
| a4 | 269 | 94,3 | 95,4 | +1,1 | 4 (1) | −40 (1860 ms) |

**O caso aparece.** Contornos das piores notas, em cents a cada 20 ms:
- **a2, nota de 1120 ms:** afinada na 1ª metade; no fim, vibrato de ±100–180 c a ~3 Hz que se abre (fim de frase).
- **a4, nota de 1860 ms:** afinada, com um mergulho de −85 c e vibrato tardio de ±40–75 c.
- **a1, nota de 910 ms:** uma curva de +90 a −120 c, ornamento que a transcrição juntou numa nota só.

Nos três, a janela de ±600 ms leva a penalidade aos trechos afinados.

**2. A correção sugerida e o custo dela.** O balanço passa a valer só para frames entre a 1ª e a última inversão da janela, com uma margem opcional em volta.

| Caso (Normal) | Atual | Sem margem | Margem 100 ms | 150 ms | 250 ms |
|---|---|---|---|---|---|
| Voz real a1 / a2 / a3 / a4 | 83,0 / 83,4 / 65,4 / 94,3 | +1,9 / +1,1 / +2,4 / +0,3 | +1,0 / +0,6 / +1,0 / +0,2 | +0,7 / +0,4 / +0,5 / +0,1 | +0,2 / +0,1 / +0,1 / +0,1 |
| Volteio de 400 ms no meio de nota de 2 s (+200/0/−100/0) | 36,8 | 73,5 | 63,9 | 57,9 | 45,4 |
| Vibrato lento de 2,5 Hz ±100 c | 26,2 | 36,4 | 32,5 | 30,7 | 27,3 |
| Trinado de 300 ms no fim; vibrato que se abre no fim | 80,3; 74,0 | +1,2; +1,9 | +0,4; +1,0 | 0; +0,7 | 0; +0,1 |
| **E1 aleatória ±150 c, regressão (limite 50)** | **39,3** | **54,5** | **48,0** | **45,4** | **41,3** |
| E1 aleatória, frase / notas de 2 s | 63,5 / 22,9 | +3,9 / +6,9 | +2,1 / +3,8 | +1,3 / +2,5 | +0,4 / +0,6 |
| E1 trinado, senoide, ±1/±11 st; trinado ±200 c a 4 Hz | — | iguais | iguais | iguais | iguais |
| M2 triângulo ±150 c a 1 Hz | 17,9–56,3 | até +1,0 | igual | igual | igual |

**Veredito: sem mudança.**
- Todo alívio do ornamento dá à trapaça aleatória cerca de 1/3 do mesmo ganho.
- Sem margem, ela passa do limite E1 (54,5).
- Com 100–150 ms, ela fica abaixo de 50, mas ganha de 6 a 9 pontos, o que conta como ganho relevante.
- Na voz real, o ganho é de 0,1 a 2,4 pontos.
- A alternativa, se o proprietário preferir ornamentos: margem de 150 ms (volteio 36,8 → 57,9, aleatória +6,1).
- O caminho melhor fica registrado: separar o ornamento da trapaça por outro sinal, que não a posição das inversões. Exemplo: a regularidade do período, já que a trapaça aleatória não tem período e o vibrato que se abre tem.

## Não medido ❓

- Voz real para o J2 e o J3 (vibrato lírico e respiração): as acapellas CC não têm vibrato largo nem marcação de respiração para comparar.
- O desvio residual real de cada execução no app. O E2E da v0.4.0 mediu a faixa (±40 ms), não a distribuição.
- O `running_score` ao vivo comparado com a nota final em execuções reais.
