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

O que o v6 deixa de distinguir: quem canta **sempre** até 40 ms atrasado (ou adiantado) é tratado como se a culpa fosse do relógio. Isso é honesto, porque o sistema não consegue separar as duas coisas abaixo de 40 ms, e o ritmo já dava nota cheia até 80 ms por nota.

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

## Não medido ❓

- Voz real, ou seja, a confirmação do J2 e do J3 com gravações autorizadas.
- O desvio residual real de cada execução no app. O E2E da v0.4.0 mediu a faixa (±40 ms), não a distribuição.
- O `running_score` ao vivo comparado com a nota final em execuções reais.
