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
