# Robustez do detector de afinação (T-022-01, SPEC-022)

**Pergunta:** o YIN do `audio-engine` (janela de 42,7 ms, salto de 10 ms, limiar de 0,15, confiança mínima de 0,6) acerta a altura de vozes difíceis sem inventar voz no silêncio?

## Banco de vozes
Todo o banco é sintético e gerado pelo próprio teste ([crates/audio-engine/tests/robustness.rs](../../crates/audio-engine/tests/robustness.rs)), sem áudio de terceiros (Lei 19). É reprodutível: tem sementes fixas e roda a 48 kHz.
- **Voz:** harmônicos até 5 kHz moldados por três formantes ("a" adulto; formantes mais altos na voz infantil), com ataque e soltura de 15 ms. Fica a −18 dBFS RMS enquanto canta.
- **Cenários:**
  - vibrato de 5, 6 e 7 Hz com ±100, ±80 e ±50 cents;
  - voz soprosa (inclinação de 1/k² com ruído de aspiração, HNR de 8 e de 3 dB);
  - graves E2–A2;
  - agudos e infantis C5–C6;
  - portamento em cosseno de 150 ms;
  - "s", "t" e respiração entre as notas, com silêncios curtos;
  - ruído de sala (rosa aproximado) com SNR de 20 e de 10 dB;
  - eco com RT60 de 0,4 s (cauda de ruído aveludado);
  - microfone de notebook (passa-altas de 200 Hz, 2ª ordem, com o nível refeito).
- **Gate:** usa a calibração: o piso de ruído é o nível do ruído do cenário (−60 dBFS sem ruído).

## Métricas
São calculadas por quadro de análise.
- **Quadros de voz:** quadros com a janela inteira dentro de uma nota.
- **Detectado:** fração dos quadros de voz marcados `voiced`.
- **Mediana e p90 (cents):** o |erro| contra a frequência verdadeira no centro da janela, excluindo os erros de oitava.
- **Oitava:** fração dos quadros detectados com |erro| acima de 600 cents.
- **Atraso:** a mediana, por início de nota (depois de ≥ 100 ms sem voz), até o centro do 1º quadro que lê a nota a menos de 50 cents.
- **Falso positivo:** fração dos quadros sem nenhuma amostra de voz que saem `voiced`. No eco, a cauda de 0,4 s depois de cada nota não conta.

## Antes
| Cenário | Quadros | Detectado | Mediana (c) | p90 (c) | Oitava | Atraso (ms) | Falso positivo |
|---|---|---|---|---|---|---|---|
| limpa A3–C#4 | 218 | 100.0% | 0.0 | 0.0 | 0.0% | 1 | 0.0% |
| vibrato 5 Hz ±100c | 232 | 100.0% | 11.0 | 17.5 | 0.0% | 1 | 0.0% |
| vibrato 6 Hz ±80c | 232 | 100.0% | 11.5 | 16.6 | 0.0% | 1 | 0.0% |
| vibrato 7 Hz ±50c | 232 | 100.0% | 8.8 | 12.5 | 0.0% | 1 | 0.0% |
| soprosa (HNR 8 dB) | 218 | 100.0% | 3.5 | 8.0 | 18.3% | 1 | 0.0% |
| muito soprosa (HNR 3 dB) | 218 | 98.6% | 9.6 | 21.7 | 56.7% | 61 | 0.0% |
| grave E2–A2 | 228 | 100.0% | 0.0 | 0.0 | 0.0% | 11 | 0.0% |
| grave E2–A2, mic. de notebook | 228 | 100.0% | 0.0 | 0.0 | 0.0% | 11 | 0.0% |
| aguda C5–C6 | 228 | 100.0% | 0.2 | 0.4 | 0.0% | 1 | 0.0% |
| portamento | 196 | 100.0% | 0.0 | 12.8 | 0.0% | 1 | 0.0% |
| consoantes e respiração | 184 | 100.0% | 0.0 | 0.0 | 0.0% | 1 | 0.0% |
| ruído de sala SNR 20 dB | 218 | 100.0% | 0.1 | 0.3 | 0.0% | 11 | 0.0% |
| ruído de sala SNR 10 dB | 218 | 90.4% | 0.4 | 1.2 | 1.0% | 31 | 0.0% |
| grave E2–A2 + ruído SNR 10 dB | 228 | 83.3% | 0.4 | 0.8 | 0.0% | 31 | 0.0% |
| vibrato 6 Hz + ruído SNR 10 dB | 232 | 65.9% | 11.7 | 17.7 | 0.7% | 31 | 0.0% |
| grave soprosa, mic. de notebook | 228 | 7.0% | 6.4 | 19.3 | 0.0% | 1081 | 0.0% |
| grave, notebook + ruído SNR 10 dB | 228 | 80.7% | 0.3 | 0.8 | 0.0% | 31 | 0.0% |
| eco RT60 0,4 s | 218 | 100.0% | 0.0 | 0.3 | 0.0% | 1 | 0.0% |

## O defeito e a correção
Na voz soprosa, os erros de oitava (18% e 57%) eram todos **uma oitava abaixo**.
- **Causa:** quando nenhum vale da CMND passa do limiar de 0,15, o YIN usava o mínimo global. O ruído achata a CMND, e o mínimo global cai em 2 ou 3 períodos.
- **Correção ([yin.rs](../../crates/audio-engine/src/yin.rs)):** nesse caso, vale o 1º vale com CMND ≤ 1,5 × o mínimo global. O caminho normal, abaixo de 0,15, não muda.
- **Escolha do fator:** varri 1,0, 1,1, 1,2, 1,3, 1,5, 2,0 e 3,0.

  | Fator | Erro de oitava, soprosa / muito soprosa |
  |---|---|
  | 1,0 (antes) | 18% / 57% |
  | 1,1 | 10% / 21% |
  | 1,2 | 3% / 5% |
  | 1,3 | 1% / 2% |
  | 1,5 | 0% / 0% |

  Com 2,0 e 3,0, a confiança do período escolhido cai, e a detecção também: a muito soprosa vai a 67% com 3,0. Nenhum fator criou erro de oitava para cima, nem com voz grave de fundamental fraca (microfone de notebook).

## Depois
| Cenário | Quadros | Detectado | Mediana (c) | p90 (c) | Oitava | Atraso (ms) | Falso positivo |
|---|---|---|---|---|---|---|---|
| limpa A3–C#4 | 218 | 100.0% | 0.0 | 0.0 | 0.0% | 1 | 0.0% |
| vibrato 5 Hz ±100c | 232 | 100.0% | 11.0 | 17.5 | 0.0% | 1 | 0.0% |
| vibrato 6 Hz ±80c | 232 | 100.0% | 11.5 | 16.6 | 0.0% | 1 | 0.0% |
| vibrato 7 Hz ±50c | 232 | 100.0% | 8.8 | 12.5 | 0.0% | 1 | 0.0% |
| soprosa (HNR 8 dB) | 218 | 100.0% | 3.8 | 8.0 | 0.0% | 1 | 0.0% |
| muito soprosa (HNR 3 dB) | 218 | 95.0% | 9.0 | 21.6 | 0.0% | 41 | 0.0% |
| grave E2–A2 | 228 | 100.0% | 0.0 | 0.0 | 0.0% | 11 | 0.0% |
| grave E2–A2, mic. de notebook | 228 | 100.0% | 0.0 | 0.0 | 0.0% | 11 | 0.0% |
| aguda C5–C6 | 228 | 100.0% | 0.2 | 0.4 | 0.0% | 1 | 0.0% |
| portamento | 196 | 100.0% | 0.0 | 12.8 | 0.0% | 1 | 0.0% |
| consoantes e respiração | 184 | 100.0% | 0.0 | 0.0 | 0.0% | 1 | 0.0% |
| ruído de sala SNR 20 dB | 218 | 100.0% | 0.1 | 0.3 | 0.0% | 11 | 0.0% |
| ruído de sala SNR 10 dB | 218 | 90.4% | 0.4 | 1.2 | 0.5% | 31 | 0.0% |
| grave E2–A2 + ruído SNR 10 dB | 228 | 83.3% | 0.4 | 0.8 | 0.0% | 31 | 0.0% |
| vibrato 6 Hz + ruído SNR 10 dB | 232 | 65.9% | 11.7 | 17.7 | 0.7% | 31 | 0.0% |
| grave soprosa, mic. de notebook | 228 | 6.6% | 6.4 | 19.3 | 0.0% | 1081 | 0.0% |
| grave, notebook + ruído SNR 10 dB | 228 | 80.7% | 0.3 | 0.8 | 0.0% | 31 | 0.0% |
| eco RT60 0,4 s | 218 | 100.0% | 0.0 | 0.3 | 0.0% | 1 | 0.0% |

O teste `bank_meets_the_targets` cobra estas metas em todos os cenários: oitava ≤ 1%, falso positivo ≤ 1%, mediana ≤ 15 cents, atraso ≤ 50 ms e detecção mínima por cenário. Ele falha sem a correção: as duas vozes soprosas e o SNR de 10 dB (1% de oitava).

**Efeito na pontuação:** no golden do `scoring-engine`, só muda a sonda anti-trapaça `e1_trill_100` (trinado quadrado de ±1 semitom a 6 Hz): 26,5 → 27,1, com 2 → 4 notas de 10. O teste que garante a nota baixa do trinado segue passando. Atualizar o golden e o `ALGORITHM_VERSION` é decisão do coordenador.

## Vozes reais (local, sem gabarito)
Quatro acapellas CC (a1–a4, 44,1 kHz), mantidas só em `C:/tmp` e nunca commitadas (Lei 19), entram no teste `real_voices_octave_outliers` (ignorado; precisa de `MON_ACAPELLA_DIR`).
- **Sem gabarito:** como não há altura verdadeira, o teste conta os "saltos de oitava": quadros com voz a mais de 900 cents da mediana dos quadros com voz a ±100 ms.
- **Ressalva:** um salto de oitava cantado de verdade também conta, então o número é um teto.

| Acapella | Quadros com voz (antes → depois) | Saltos de oitava, antes | Saltos de oitava, depois |
|---|---|---|---|
| a1 | 11 168 → 11 120 | 172 (1,54%) | 143 (1,29%) |
| a2 | 11 743 → 11 713 | 161 (1,37%) | 156 (1,33%) |
| a3 | 10 910 → 10 879 | 14 (0,13%) | 4 (0,04%) |
| a4 | 14 519 → 14 454 | 232 (1,60%) | 189 (1,31%) |
| **Total** | 48 340 → 48 166 (−0,4%) | **579** | **492 (−15%)** |

## Limites (o que não é o detector)
- **SNR de 10 dB:** a detecção fica em 66–90%, com confiança mediana de 0,88–0,91. Quem corta é o gate da SPEC-004 R4 (piso + 10 dB): a voz fica rente a ele. Mudar a margem é decisão de spec.
- **Grave soprosa em microfone de notebook:** a fundamental foi cortada e os harmônicos ficaram sob o ruído de aspiração. A confiança fica abaixo de 0,6, então a resposta é "sem altura confiável", sem erro de oitava.
- **Vibrato:** a mediana de 9–12 cents vem da janela de 42,7 ms, que tira a média de ~1/4 do ciclo. Fica bem abaixo da tolerância da pontuação.
- O banco não substitui vozes reais. Acapellas CC ficam só locais (`C:/tmp`) e não foram usadas nesta medição.

## Margem do gate (T-022-08)
**Pergunta:** baixar a margem do gate (SPEC-004 R4: `voiced` = RMS ≥ piso calibrado + margem; hoje +10 dB) recupera a voz em sala barulhenta sem pagar com falsos positivos nem enfraquecer o teste de vazamento?

**Como foi medido:**
- O piso vem sempre da calibração do app (`calibrate_noise`: p90 do RMS em 3 s só de ruído).
- **Testes:**
  - `gate_margin_study` e `gate_margin_real_voices` (`crates/audio-engine/tests/robustness.rs`, ignorados; o segundo precisa das acapellas CC locais);
  - `crates/scoring-engine/tests/gate_study.rs`, que vai até a pontuação.
- Margens: +4, +6, +8 e +10 dB.

### Voz com ruído de sala (sintética: detectado / erro de oitava)
| Cenário | +4 dB | +6 dB | +8 dB | +10 dB |
|---|---|---|---|---|
| SNR 20 e 15 dB (frase A3, grave E2–A2, vibrato 6 Hz) | 100% / 0% | 100% / 0% | 100% / 0% | 100% / 0% |
| frase A3, SNR 10 dB | 100% / 0% | 100% / 0% | 100% / 0% | 31% / 0% |
| grave E2–A2, SNR 10 dB | 100% / 0% | 100% / 0% | 100% / 0% | 37% / 0% |
| vibrato 6 Hz, SNR 10 dB | 100% / 0% | 100% / 0% | 100% / 0% | 41% / 0% |
| frase A3, SNR 6 dB | 100% / 2,3% | 66% / 2,8% | 0% | 0% |
| grave E2–A2, SNR 6 dB | 100% / 0% | 71% / 0% | 0% | 0% |
| vibrato 6 Hz, SNR 6 dB | 99% / 0% | 59% / 0% | 0% | 0% |

### Vozes reais com ruído de sala
São 4 acapellas CC, locais, com o ruído rosa somado. O SNR é contra a mediana do canto. Cada célula mostra os quadros com voz em relação à acapella limpa com a margem de +10 dB.

| Acapella | +4 dB | +6 dB | +8 dB | +10 dB |
|---|---|---|---|---|
| a1, SNR 20 dB | 95% | 93% | 90% | 87% |
| a2, SNR 20 dB | 97% | 96% | 94% | 91% |
| a3, SNR 20 dB | 95% | 94% | 92% | 90% |
| a4, SNR 20 dB | 97% | 95% | 94% | 91% |
| a1, SNR 10 dB | 80% | 71% | 60% | 48% |
| a2, SNR 10 dB | 84% | 75% | 61% | 45% |
| a3, SNR 10 dB | 83% | 74% | 62% | 47% |
| a4, SNR 10 dB | 86% | 79% | 65% | 49% |

### Falsos positivos: só ruído (quadros com voz)
| Ruído | +4 dB | +6 dB | +8 dB | +10 dB |
|---|---|---|---|---|
| Chiado do microfone de notebook (−65 dBFS), calibrado nele | 0% | 0% | 0% | 0% |
| Ruído de sala (−45 dBFS), calibrado nele | 0% | 0% | 0% | 0% |
| Ventilador com zumbido de 90 Hz (−45 dBFS), calibrado nele | 0% | 0% | 0% | 0% |
| Teclado (cliques de −30 dBFS de pico; piso de −60 dBFS) | 34,7% | 32,5% | 29,0% | 27,1% |
| Conversa ao fundo, piso + 3 dB | 61,2% | 0% | 0% | 0% |
| Conversa ao fundo, piso + 6 dB | 70,8% | 64,2% | 2,1% | 0% |
| Conversa ao fundo, piso + 9 dB | 74,0% | 73,5% | 67,2% | 22,2% |
| Conversa ao fundo, piso + 12 dB | 75,4% | 75,4% | 74,9% | 71,5% |
| Música vazando, piso + 3 dB | 0% | 0% | 0% | 0% |
| Música vazando, piso + 6 dB | 19,7% | 19,7% | 1,6% | 0% |
| Música vazando, piso + 9 dB | 35,4% | 35,4% | 35,4% | 24,5% |
| Música vazando, piso + 12 dB | 43,6% | 43,6% | 43,6% | 43,6% |

### Teste de vazamento e murmúrio (até a pontuação, Normal)
O teste de vazamento roda com o cantor calado, e a música do vídeo (acompanhamento mais a voz original na melodia de referência) vaza para o microfone. Ele reprova quando `pitch` > 0,05. O teste `a_smaller_margin_never_passes_a_leak_that_fails_today` garante a regra: um vazamento que reprova a +10 dB reprova em toda margem menor.

| Vazamento | +4 dB | +6 dB | +8 dB | +10 dB |
|---|---|---|---|---|
| piso + 3 dB | 0,07 (reprova) | 0,00 (passa) | 0,00 (passa) | 0,00 (passa) |
| piso + 6 dB | 0,82 (reprova) | 0,82 (reprova) | 0,06 (reprova) | 0,00 (passa) |
| piso + 9 dB | 0,75 (reprova) | 0,75 (reprova) | 0,75 (reprova) | 0,56 (reprova) |
| piso + 12 a 20 dB | 0,67–0,68 (reprova) | 0,67–0,68 (reprova) | 0,67–0,68 (reprova) | 0,67–0,68 (reprova) |

A tabela do murmúrio mostra a nota de um murmúrio baixo na melodia certa, com só a fundamental e o 2º harmônico.

| Murmúrio | +4 dB | +6 dB | +8 dB | +10 dB |
|---|---|---|---|---|
| piso + 3 dB | 63 | 0 | 0 | 0 |
| piso + 6 dB | 97 | 97 | 0 | 0 |
| piso + 9 dB | 100 | 100 | 100 | 98 |
| piso + 12 dB | 100 | 100 | 100 | 100 |

### Conclusão: manter +10 dB
Nenhuma margem é claramente melhor.
- **O que se ganha:** só a voz que fica a menos de ~10 dB do piso calibrado. De +10 para +8 dB, a voz a SNR 10 dB vai de 31–41% para 100% (sintética), e de 45–49% para 60–65% (real).
- **O que se paga, na mesma faixa de 8–10 dB acima do piso:**
  - **Conversa ao fundo:** passa a valer como canto. A piso + 9 dB, ela vai de 22% para 67% dos quadros.
  - **Música vazando:** idem, de 24,5% para 35,4% dos quadros.
  - **Teste de vazamento:** fica mais rígido. Um vazamento a piso + 6 dB, que hoje passa, reprova a +8 dB. O teste nunca fica mais fraco, mas configurações aprovadas hoje teriam de abaixar o volume.
  - **Murmúrio baixo:** começa a pontuar. A regra "volume ≠ qualidade" aceitaria isso, mas é o mesmo nível da conversa ao fundo.
- **A faixa de ganho é rara:** cantando a ~−20 dBFS sobre um piso típico de −55 a −65 dBFS, o SNR passa de 30 dB. Um piso acima de −40 dBFS já recebe o aviso `noisy` da calibração.

Se um dia a sala barulhenta virar prioridade, a alternativa medida para estudar é uma margem adaptativa. A calibração já mede a voz no passo 2 (`check_voice`); a margem poderia descer até +8 dB quando o p90 da voz ficar perto do gate. Isso exige uma decisão de spec (SPEC-004 R4) e não foi implementado.

### Achado à parte: cliques de teclado
Cliques com um "anel" de 3 kHz saíam como voz em 27–35% dos quadros, em qualquer margem. Medido e corrigido na T-022-10 (seção seguinte).

## Transientes (T-022-10)
**Pergunta:** ruídos curtos (teclado, palmas, plosivas, batida na mesa) viram voz? Se viram, quanto isso pesa na nota, no `leak_suspected` e no teste de vazamento?

**Como foi medido:** `cargo test -p scoring-engine --release --test gate_study transients -- --ignored --nocapture`.
- **Pipeline real:** `analyze_buffer` (piso calibrado de chiado a −60 dBFS, gate +10 dB) → `Scorer` (Normal).
- **Transientes sintéticos**, com pico de −30, −20 e −10 dBFS:
  - teclado com anel (2, 3, 4 e 6 kHz, 20 ms de decaimento) e sem anel (só o estalo), 6 por segundo;
  - palma (três micro-estalos em 8 ms e cauda de ruído), 2 por segundo;
  - plosiva "p/b" no microfone (pulso de pressão de 20 ms, ~25 Hz, e aspiração);
  - batida na mesa (impulso por modos inarmônicos de 190, 430, 780 e 1350 Hz), 1 por segundo.
- **Colunas:**
  - **leak_suspected:** usa a fração de voz. Como os transientes estão espalhados no tempo, a fração fora das notas é a geral; o limite do indicador é 20%.
  - **Teste de vazamento:** cantor calado; reprova se `pitch` > 0,05. Foi medido contra a melodia de dó maior da regressão e contra uma referência com as 12 classes de altura (pior caso).
  - **Cantando:** voz sintética perfeita a −20 dBFS com o transiente por cima. Sem transiente, a nota é 100.
- **Gravações reais de teclado:** não havia nenhuma CC local, então não foram medidas (❓).

### Antes (pico de −20 dBFS; −30 e −10 dBFS dão o mesmo quadro)
| Transiente | Voz (% dos quadros) | f0 lido | leak_suspected | Calado: nota (C maior / cromática) | Teste de vazamento | Cantando |
|---|---|---|---|---|---|---|
| teclado, anel de 2/3/4/6 kHz | 36,3–36,6% (−30 dBFS: 26%; −10 dBFS: 40%) | ~1000 Hz | sim | 1,6 / 4,8–4,9 | **reprova (falso)** a −20 e −10 dBFS | 98,1–98,2 |
| teclado sem anel | 0% | — | não | 0 / 0 | passa | 100 |
| palma | 0% | — | não | 0 / 0 | passa | 100 (99,8 a −10 dBFS) |
| plosiva p/b | 0% | — | não | 0 / 0 | passa | 100 |
| batida na mesa | 10,3% (−30: 5,8%; −10: 14,5%) | ~197 Hz | não | 1,6 / 0,5 | passa | 99,2 (97,7 a −10 dBFS) |

**Causa (teclado com anel):** a busca da CMND começava em τ mínimo (1/1100 s). O período curto do anel (16 amostras a 3 kHz) não era visto, e o primeiro múltiplo dentro da faixa (48 amostras) era lido como ~1000 Hz, com confiança alta. Os anéis de 2, 3, 4 e 6 kHz caem todos em 48 amostras a 48 kHz.

**Efeito relevante:**
- `leak_suspected` acende só com a digitação, em qualquer nível.
- O teste de vazamento reprova falsamente quando a música tem notas perto de si (~1000 Hz ≈ B5).

Palmas, plosivas e estalos sem anel já não viravam voz: são ruído, sem vale na CMND.

### Correção (yin.rs)
Antes de escolher o período, procura um vale ≤ 0,15 abaixo de τ mínimo (um período claro acima de 1100 Hz).
- **Vale quase tão fundo quanto o mínimo da faixa** (≤ 1,5×, o mesmo fator da T-022-01) **ou perfeito** (≤ 0,01, um tom limpo): esse é o período. Fica fora da faixa, então o quadro sai **sem voz**.
- **Vale bem mais raso:** é um harmônico forte de um período da faixa, e as frações desse período também afundam. O período passa a ser o primeiro vale da faixa claramente mais fundo que ele (CMND do vale ÷ 1,5).

**Achado na voz real:** a primeira versão (sem voz sempre que houvesse um vale curto) apagava 19 quadros de uma a cappella. A inspeção mostrou que esses quadros já estavam errados antes.
- **O sinal:** a voz canta um lá (A4, ~438 Hz) com o 3º harmônico dominante. A CMND tem vales de ~0,1 em 1/3 e 2/3 do período e ~0,002 no período.
- **O erro antigo:** o limiar fixo pegava o vale de 2/3 e lia ~658 Hz, uma quinta acima, no meio de uma subida 385 → 443 Hz.
- **Com a regra final:** os 19 quadros passam a 427–441 Hz, e o contorno fica contínuo.
- **Teste:** `a_dominant_third_harmonic_is_not_read_a_fifth_up` reproduz o caso de forma sintética.

### Depois (mesmos cenários)
| Transiente | Voz (% dos quadros) | leak_suspected | Calado: nota (C maior / cromática) | Teste de vazamento | Cantando |
|---|---|---|---|---|---|
| teclado, anel de 2/3/4/6 kHz | 0,9–2,0% | não | 0–0,2 / 0–0,3 | passa | 100 (3 kHz a −20/−10 dBFS: 98,1, como antes) |
| teclado sem anel, palma, plosiva | 0% | não | 0 / 0 | passa | igual |
| batida na mesa | igual (5,8–14,5%, ~195 Hz) | não | igual | passa | igual |

**Sem regressão:**
- **Banco de vozes:** idêntico, linha a linha, incluindo vibratos, portamento e aguda C5–C6.
- **A cappellas reais (a1–a4, só locais), quadro a quadro, antes × depois:**
  - nenhum quadro de voz perdido ou ganho;
  - em a2, a3 e a4, nenhum quadro muda mais de 50 cents;
  - a1 tem só os 19 quadros corrigidos acima;
  - os outliers de oitava não mudam.
- **Regressão da pontuação:** os 33 golden ficam iguais, então `ALGORITHM_VERSION` continua 6.
- **Tabelas do gate (T-022-08):** iguais.

**Testes que falham sem a correção:**
- `tone_above_range_has_no_pitch`: tons de 1,5 a 6 kHz não têm altura. Substitui `tone_above_range_is_read_as_its_in_range_subharmonic`, que aceitava a leitura no sub-harmônico como limitação inofensiva; a justificativa está no próprio teste.
- `a_dominant_third_harmonic_is_not_read_a_fifth_up`.
- `typing_is_not_a_voice` (gate_study): menos de 5% de voz e teste de vazamento aprovado.

### O que fica (efeito pequeno, não corrigido)
- **Batida na mesa:** 6–15% dos quadros viram voz na frequência do modo dominante (~195 Hz). É periodicidade de verdade, que o YIN não tem como separar de uma voz curta. Para separar, seria preciso exigir uma duração mínima de voz (o eco de uma batida dura 40–150 ms), mudando o onset e a pontuação. O efeito medido é pequeno, então não vale:
  - fica abaixo do limite do `leak_suspected`;
  - o teste de vazamento passa;
  - custa no máximo −2,3 pontos cantando, com uma batida por segundo a −10 dBFS de pico.
- **Anel de 3 kHz tão alto quanto a voz:** custa 1,9 pontos cantando, antes e depois da correção. Os quadros em que o anel domina a voz perdem a altura.

## Ventilador, ar-condicionado, fonte e sala pequena (T-022-28)
Pergunta: com um notebook numa sala com ventilador ou ar-condicionado ligado, o pitch ao vivo erra?

**Ruídos sintéticos** (`robustness.rs`). O piso é calibrado como no app (p90 de 3 s só de ruído).
- **Ventilador:** o de T-022-08 (ronco + pá em 90 Hz).
- **Ar-condicionado 50 e 60 Hz:** banda larga até 1,2 kHz mais o zumbido do compressor (rede e harmônicos 1–4, o 2× mais forte), 6 dB abaixo da banda larga, oscilando ±1 dB a 0,2 Hz.
- **Fonte/carregador:** chiado de bobina (tom fixo de 2,2 ou 8 kHz, a parte mais forte), 120 Hz da rede e um chiado 20 dB abaixo.
- **Sala pequena:** reflexões a 3,1 / 5,7 / 8,9 / 12,3 ms (0,5 / 0,4 / 0,3 / 0,25) e cauda RT60 0,25 s, seguida do passa-altas de 200 Hz do mic. de notebook.

**Estudo:** 5 vozes do banco (frase A3, grave E2–A2, aguda C5–C6 infantil, vibrato 6 Hz, soprosa) × 5 ruídos × SNR 20 e 10 dB × seco ou sala pequena + notebook = 100 cenários.
- Para rodar: `cargo test -p audio-engine --release --test robustness room -- --ignored --nocapture`.
- O banco passou a ter três desses cenários, com as metas de sempre: ar-condicionado 60 Hz, grave + fonte 2,2 kHz, e aguda em sala pequena + notebook + ventilador, todos com SNR 20 dB.

### Resultado
| | SNR 20 dB | SNR 10 dB |
|---|---|---|
| Falso positivo (voz no silêncio) | 0% nos 50 | 0% nos 50 |
| Detecção | 99,5–100% | 9–97%: é o gate (piso + 10 dB, ver T-022-08), não o detector |
| Mediana, seco | ≤ 12 c (o vibrato já dá ~11 c sem ruído) | ≤ 13 c, exceto com fonte 8 kHz: vibrato 20 c, aguda 48 c, soprosa 50 c (a voz mal passa do gate) |
| Erro de oitava, frase/grave/ar-cond./ventilador | 0% | 0% |

**Onde erra:** sempre leitura uma oitava abaixo.
| Cenário | Oitava |
|---|---|
| Soprosa + sala pequena (com qualquer ruído, SNR 20 ou 10) | 4,1–7,3% |
| Vibrato + fonte 2,2 kHz, SNR 10, seco / sala | 19,7% / 2,8% |
| Aguda C5–C6 + sala + ventilador, SNR 10 | 13,7% |
| Aguda C5–C6 + sala + ar-cond. 60 Hz, SNR 10 | 4,1% |

**Vibrato em sala pequena:** a mediana sobe de ~11 para ~21 c. As reflexões misturam fases diferentes do vibrato no mesmo quadro. É o sinal que chega ao mic., não um erro do detector.

**Causa da oitava abaixo:**
- No período verdadeiro P, a CMND fica pouco acima do limiar 0,15 (0,155–0,28).
- Em 2P, ela fica mais funda (0,07–0,18), porque a reflexão de 8,9 ms cai perto de 2P, ou porque 2P fecha um número inteiro de períodos do tom da fonte.
- O YIN pega o primeiro mergulho abaixo do limiar, que é 2P.
- A regra de T-022-10 não tem papel aqui: o resultado é idêntico sem ela.

### Correção tentada e recusada
**Regra testada** em `yin.rs`: depois de escolher τ, aceitar τ/2 se houver lá um mergulho de verdade, com CMND ≤ 0,3 e no máximo 2,5× a de τ.
- **Corrige o sintético:**
  - soprosa + sala: 5,5% → 0,9%;
  - vibrato + fonte: 19,7% → 0%;
  - "ruído de sala SNR 10" e "vibrato + ruído SNR 10" do banco: 0,5% e 0,7% → 0%.
- **Estraga voz real:** a1–a4, quadro a quadro. Nenhum quadro de voz é perdido ou ganho, mas 37 quadros sobem uma oitava, e os outliers de oitava aumentam.

| Voz | Outliers antes | Outliers depois |
|---|---|---|
| a1 | 143 | 154 |
| a2 | 156 | 164 |
| a3 | 4 | 3 |
| a4 | 189 | 193 |

**Por que não há regra que separe os dois casos:**
- Nos quadros reais que subiram, a CMND em τ (o período certo) é 0,07–0,28 e a CMND em τ/2 é 1,0–2,5× maior.
- É a mesma faixa dos quadros sintéticos que a regra corrige (razão de 1,5–2,3).
- Nem a CMND em 2τ separa os dois.

**Decisão:** manter o detector como está, porque a regra pioraria a voz real.
- **Na nota:** a pontuação compara alturas dobrando a oitava (`cents` em `scorer.rs`), então a oitava abaixo não custa pontos.
- **O que se vê:** um salto de oitava na linha de afinação ao vivo, em poucos quadros.
