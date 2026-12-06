# Precisão da análise e da pontuação

Dono: Agente 2. Specs: [SPEC-004](../../specs/SPEC-004-microphone.md), [SPEC-006](../../specs/SPEC-006-scoring.md).
Ambiente: Intel Core i5-11400H, 31,8 GB RAM, Windows 11, rustc 1.99.1. Medido em 2026-11-19.

Todos os números abaixo vêm de testes executados e reproduzíveis (áudio gerado em código, sem arquivos binários).
Com microfone físico, só o caminho da captura foi exercitado (seção "Dispositivo real"). Pitch com voz real está pendente (⏳).

## Gravação de referência cantada (`segment_notes`, T-005-07)

Frente A do [ADR-0004](../adr/ADR-0004-auto-reference.md): a pessoa canta a melodia uma vez e o app guarda só as notas. Não usa modelo de terceiros. Formulação no cabeçalho de `crates/scoring-engine/src/segment.rs`.

**Reproduzir:**
- `cargo test -p scoring-engine --lib quantization_evidence -- --nocapture`;
- `cargo test -p scoring-engine --test regression t005 -- --nocapture`.

**Algoritmo:**
1. Mediana de 5 frames que respeita a oitava.
2. Trechos vozeados separados por ≥ 30 ms de silêncio.
3. Dentro de cada trecho, **Viterbi sobre estados de semitom**: cada frame custa a sua distância (em semitons) até o estado; cada troca de nota custa 8.
4. Trechos < 80 ms absorvidos pela nota vizinha; erros de oitava dobrados para a oitava das vizinhas.
5. Altura = semitom A440.

A saída já sai válida para o `parse_reference_json`: ordenada, sem sobreposição, dentro de 24–108.

**Por que o Viterbi e não cortes por limiar.** Os dois protótipos anteriores falharam em vibrato largo:
- "corta quando a altura muda ≥ 0,6 st por ≥ 80 ms" virava uma escada de notas;
- uma mediana centrada de 190 ms deixava notas intermediárias falsas nas transições ligadas.

No Viterbi, um vibrato em torno de uma nota fica nela, porque os frames estão em média mais perto dela que das vizinhas, e a troca acontece onde a voz troca.

### Quantização da altura (evidência)

Cenário: quem grava canta 24 notas com um erro; depois, um cantor que segue **o vídeo** com perfeição é pontuado (Normal) contra a referência gravada.

| Caso | Semitom (A440) | Fracionário (como foi cantado) | Grade com afinação global |
|---|---|---|---|
| afinado | 100,0 | 100,0 | 100,0 |
| quem grava +20 c | 100,0 | 100,0 | 100,0 |
| quem grava +35 c | **100,0** | 90,6 | 90,6 |
| quem grava −30 c | **100,0** | 94,9 | 94,9 |
| quem grava ±25 c por nota | 100,0 | 99,6 | 100,0 |
| quem grava ±40 c por nota | **100,0** | 94,8 | 100,0 |
| vídeo afinado +30 c fora de A440, quem grava segue o vídeo | 95,2 | **100,0** | **100,0** |

**Escolha: semitom A440.**
- Ele corrige o erro de quem grava (constante ou por nota, até ~40 c), que é o caso comum de quem canta para gravar.
- Só perde no vídeo fora de A440, que é raro, e mesmo assim deixa 95,2.
- O fracionário e a grade copiam o desvio de quem gravou para todos os jogadores seguintes.

### Precisão com voz realista (pipeline completo)

A pessoa que grava tem voz humana sintética (formantes, jitter, shimmer, drift de 15 c), vibrato tardio, scoop de −60 c a cada 3 notas, consoante de 40 ms antes de nota repetida e erro de tempo de até **±40 ms** em cada borda de nota. O áudio passa por `analyze_buffer` → `segment_notes`. Métrica do spike: onset ±100 ms e altura ±50 c.

| Música, vibrato | Corretas (recall) | Precisão | Cantor perfeito contra a gravação |
|---|---|---|---|
| Música de teste T-003-05, ±0 c | 23/25 (92%) | 96% | 98,7 |
| Música de teste, ±50 c | 23/25 (92%) | 96% | 98,8 |
| Música de teste, ±100 c | 23/25 (92%) | 82% | 97,1 |
| Melodia da regressão, ±0 / ±50 c | 10/10 (100%) | 100% | 97,2 |
| Melodia da regressão, ±100 c | 10/10 (100%) | 83% | 95,0 |

Custo de troca de nota (λ), varrido em 2 / 4 / 8 / 12 / 16:
- com λ = 8, um vibrato de ±100 c gera menos notas extras (precisão de 56–70% para 82–83%) sem perder recall;
- com λ ≥ 12, o recall já cai em vibrato largo;
- uma nota de passagem cromática de 120 ms sobrevive (teste unitário).

⏳ **Ainda não medido:** voz real, a do proprietário, gravando pela tela "Gravar cantando".

## Algoritmo v6 (`ALGORITHM_VERSION = 6`, atual; primeira mudança com voz real)

Decisões: SPEC-006, seção "Algoritmo v6". Os números (sondas v5 × v6, voz real com 4 acapellas CC, trapaças, golden) estão em [scoring-review-v6.md](evidence/scoring-review-v6.md); o detector em [pitch-robustness.md](pitch-robustness.md); a âncora em [sync-anchor.md](evidence/sync-anchor.md).

**Reproduzir:** `cargo test -p scoring-engine --test regression -- --nocapture --test-threads=1` (golden de 14 fixtures; muda só o `plus_75_cents`, 51,7 → 66,8).

| Meta | v5 | v6 |
|---|---|---|
| A4(c) | +90 c ≤ 40 (37,1) | +100 c entre 45 e 55 (50,1; +90 c = 56,8) |
| Queda máxima em 10 c, nos três níveis | ≤ 10 | 6,3–6,7 |
| Mesma voz real deslocada 0–40 ms | varia 4–7 | varia 0–1,3 |
| Trapaças (E1, sirene, nota fixa, murmúrio, fala ritmada) | teto ≤ 44 | iguais ao v6 sem o tom do cantor (tabela na evidência) |

## Algoritmo v5 (`ALGORITHM_VERSION = 5`; histórico, vale para performances gravadas com `algorithmVersion = 5`)

Decisões: SPEC-006, seção "Algoritmo v5", a partir da [4ª rodada de QA](evidence/scoring-review-v4.md).
**Daqui em diante, a pontuação só muda com evidência de voz real.**

**Reproduzir:** `cargo test -p scoring-engine --test regression -- --nocapture --test-threads=1`.
- O golden tem 14 fixtures.
- A comparação v4 × v5 abaixo rodou o `scorer.rs` do v4 (main @ 9185456) e o do v5 sobre o mesmo áudio, numa sonda local fora do repositório.
- Voz humana: formantes, jitter 1% e shimmer 10%. Normal.

### O que mudou: o movimento do centro só conta quando é oscilação

O v4 somava `2·max(0, movimento − 20)` em cada frame, em que movimento = `|contorno(+100 ms) − contorno(−100 ms)|`. Isso cobrava também gestos expressivos que mexem o centro **uma vez** (fall, bend, scoop).

No v5, o erro de afinação de cada frame, em cents, é:

`|contorno − alvo| + 3,5·max(0, espalhamento − 60) + 3·max(0, balanço − 50)`

- **centro** = o contorno (média de 190 ms) promediado de novo em 250 ms. A cascata 190 + 250 ms deixa menos de 3% de um vibrato de 4 a 7 Hz.
- **balanço** = máximo − mínimo do centro em ±600 ms.
- O balanço só conta se, na mesma janela, o contorno inverter de direção pelo menos 2 vezes (histerese de 8 c). Ou seja, quando é oscilação.
- O peso do espalhamento subiu de 2,5 para 3,5 e compensa a senoide ±150 c, que no v4 também pagava pelo movimento.

**Como cheguei a essa forma.** Exploração em Python com frames ideais, depois confirmada no pipeline:
1. **Contar inversões do centro de 190 ms + 190 ms com histerese de 10 c.** Os gestos ficaram em 0. Mas o vibrato irregular (4–7 Hz, extensão variando) tem um centro que anda de verdade (−37 a +12 c), porque os ciclos não são simétricos.
2. **Com histerese maior, ou com o filtro de inversões no centro mais suavizado,** a oscilação aleatória ±150 c deixou de disparar o filtro (nota de 1 s, inversões a cada 400–900 ms) e voltou a 64–71.
3. **O que separa os casos é a amplitude do vai-e-volta do centro:** vibrato irregular 49 c, ondulação lenta ±30 c 50 c, oscilação aleatória 138 c. Daí o balanço com limiar de 50 c, com o filtro de inversões no contorno (que inverte mais) e a amplitude medida no centro (sem resíduo de vibrato).

### v4 × v5 no mesmo áudio

| Item | Caso | Meta v5 | v4 | v5 | ✅ |
|---|---|---|---|---|---|
| Gesto | Scoop lento −100 c em 400 ms (notas de 2 s; v3 95,3) | ≥ 93,3 | 90,0 | **95,3** | ✅ |
| Gesto | Fall −300 c nos últimos 250 ms (v3 88,1) | ≥ 86,1 | 78,5 | **88,1** | ✅ |
| Gesto | Bend +100 c e volta em 300 ms (v3 96,8) | ≥ 94,8 | 86,6 | **96,8** | ✅ |
| Gesto | Vibrato irregular 4–7 Hz / 30–90 c (v3 98,4) | ≥ 96,4 | 91,4 | **98,1** | ✅ |
| E1 | Trinado quadrado ±100 c a 6 Hz (voz humana / frames ideais) | ≤ 50 | 44,4 / 25,0 | 26,1 / 9,1 | ✅ |
| E1 | Senoide ±150 c a 5,5 Hz | ≤ 50 | 43,0 / 32,4 | 31,0 / 28,6 | ✅ |
| E1 | Oscilação aleatória até ±150 c (80 ms) | ≤ 50 | 44,2 / 44,5 | **41,1 / 39,4** | ✅ (margem 8,9) |
| E1 | Alternância +1 / +11 st a cada 100 ms | ≤ 50 | 40,4 / 28,1 | 22,3 / 9,6 | ✅ |
| E1 | Trinado ±100 c a 3 Hz / ±125 c a 6 Hz / senoide ±100 c a 2 Hz (informativo) | — | 13,6 / 7,8 / 15,7 | 22,7 / 2,3 / 2,4 | |
| N1 | Vibrato centrado ±50 / ±75 / ±100 c (regressão; música de teste igual) | ≥ 95 / 92 / 88 | 100,0 / 99,9 / 99,7 | 100,0 / 99,9 / 99,7 | ✅ |
| N1 | Vibrato ±100 c a 4,5 / 7 Hz (informativo) | — | 99,0 / 97,4 | 98,7 / 99,9 | |
| v4 | Vibrato lento ±75 c a 4 / 4,5 Hz | ≥ 92 | 97,5 / 100,0 | 100,0 / 100,0 | ✅ |
| v4 | Scoop 150 c em 100 ms + vibrato ±50 (sem scoop: 100) | custo ≈ 3 | 97,7 | 98,3 | ✅ |
| v4 | Notas de 2 s: ondula ±30 c em 2 s / em 1 s | ≤ 5 abaixo do v3 (98,7 / 99,2) | 98,7 / 96,9 | 98,7 / 97,9 | ✅ |
| v1 | Glissando de 80 ms | ≥ 92 | 97,7 | 97,7 | ✅ |
| N2 | Canto perfeito, ~10 / 15% dos frames não chegam | 100 | 100,0 / 100,0 | 100,0 / 100,0 | ✅ |
| N3 | Segura a nota anterior 150 ms | ≈ calado | 72,4 | 72,4 | ✅ |
| N4 | Ligadas de 50 / 100 ms, 25 ms atrasadas | ≥ 70 / 85 | 100,0 / 99,5 | 100,0 / 99,5 | ✅ |
| A3 | Pausas de 200 ms, atrasado / adiantado 300 ms; entra 190 / 400 ms antes | simétrico; 400 pior | 57,0 / 58,7; 90,8 / 68,2 | igual | ✅ |
| A4 | +90 c constante; maior queda em 10 c (Easy / Normal / Hard) | ≤ 40; ≤ 10 | 39,1; 8,5 / 9,7 / 9,7 | igual | ✅ |
| A5 | Sirene / nota fixa | ≤ 15 / ≤ 25 | 0,7 / 22,0 | 0,1 / 22,0 | ✅ |
| — | Amador (drift ±20 + vibrato ±50), desvio 0 / +20 / +30 / −40 c | informativo | 100,0 / 96,7 / 90,8 / 88,1 | igual | |
| — | Desvio constante +30 / +50 c sem vibrato | igual ao v3 | 94,2 / 74,6 | igual | ✅ |

Fora do escopo, por decisão da spec: sopro com SNR 5 dB e ligadas de 100 ms com 50 ms de atraso.

## Algoritmo v4 (`ALGORITHM_VERSION = 4`; histórico, vale para performances gravadas com `algorithmVersion = 4`)

Decisões: SPEC-006, seção "Algoritmo v4", a partir da [3ª rodada de QA](evidence/scoring-review-v3.md).

**Reproduzir:** `cargo test -p scoring-engine --test regression -- --nocapture --test-threads=1`.
- O golden tem 14 fixtures, duas delas novas do E1 (trinado ±100 c em voz humana e oscilação aleatória ±150 c).
- A comparação v3 × v4 abaixo rodou o `scorer.rs` do v3 (main @ 56db79e) e o do v4 **sobre o mesmo áudio**, numa sonda local fora do repositório.

**Voz humana:** vogal /a/ com formantes, jitter 1%, shimmer 10%. Normal.

### E1: oscilar em volta do alvo não é afinar

Erro de afinação por frame no v4, em cents:

`|contorno − alvo| + 2,5·max(0, espalhamento − 60) + 2·max(0, movimento − 20)`

- **espalhamento** = média de `|mediana − contorno|` na janela de 190 ms;
- **movimento** = `|contorno(+100 ms) − contorno(−100 ms)|`, o quanto o centro anda em 200 ms.

Na desafinação constante, os dois termos valem 0, então a curva do A4 é idêntica à do v3.

**Por que o termo de movimento é necessário.** Só o espalhamento, como o QA sugeriu, não basta. A oscilação aleatória ±150 c da sonda (um valor novo a cada 80 ms) tem o mesmo RMS de um vibrato ±100 c (70,7 c) e espalha **menos** (36 contra 62 c). O que a distingue é o centro que anda: 28 c em 200 ms, contra cerca de 2 c no vibrato.

Medidas com frames ideais, uma nota de 1 s (`|c|` = erro médio do contorno):

| Caso | `|c|` | espalhamento | movimento em 200 ms |
|---|---|---|---|
| vibrato ±50 / ±75 / ±100 c a 5,5 Hz | 1 / 2 / 3 | 31 / 47 / 62 | 1 / 2 / 2 |
| vibrato ±100 c a 7 Hz | 14 | 59 | 21 |
| trinado quadrado ±100 c a 6 Hz | 12 | **98** | 13 |
| senoide ±150 c a 5,5 Hz | 19 | **84** | 19 |
| aleatória ±150 c (80 ms) | **54** | 36 | **28** |
| alternância +1 / +11 st | 5 | **100** | 2 |

**Zona livre de 20 c de movimento.** Na primeira versão, sem ela, o movimento legítimo dentro da nota custava caro: ondular ±30 c com período de 1 s numa nota de 2 s dava 88,4 (v3: 99,2), e o vibrato ±75 c a 4 Hz dava 93,5. Com a zona livre e peso 2, os dois ficam em 96,9 e 97,7.

### v3 × v4 no mesmo áudio

| Item | Caso | Meta | v3 | v4 | ✅ |
|---|---|---|---|---|---|
| E1 | Trinado quadrado ±100 c a 6 Hz (voz humana / frames ideais) | ≤ 50 | 97,0 / 83,9 | **44,4 / 25,0** | ✅ |
| E1 | Senoide ±150 c a 5,5 Hz | ≤ 50 | 97,1 / 93,5 | **43,0 / 32,4** | ✅ |
| E1 | Oscilação aleatória até ±150 c (80 ms) | ≤ 50 | 79,7 / 79,7 | **44,2 / 44,5** | ✅ |
| E1 | Alternância +1 st / +11 st a cada 100 ms | ≤ 50 | 93,0 / 80,0 | **40,4 / 28,1** | ✅ |
| E1 | Trinado ±100 c a 3 Hz / ±125 c a 6 Hz / senoide ±100 c a 2 Hz (informativo) | — | 72,2 / 74,6 / 73,5 | 13,6 / 7,8 / 15,7 | |
| N1 | Vibrato centrado ±50 / ±75 / ±100 c, regressão | ≥ 95 / 92 / 88 | 100,0 / 99,9 / 99,7 | 100,0 / 99,9 / 99,7 | ✅ |
| N1 | Idem, música de teste | ≥ 95 / 92 / 88 | 100,0 / 99,9 / 99,7 | 100,0 / 99,8 / 99,7 | ✅ |
| N1 | Vibrato ±100 c a 4,5 / 7 Hz (informativo) | — | 99,8 / 99,9 | 99,0 / 97,4 | |
| — | Vibrato lento ±75 c a 4 / 4,5 Hz (pedido do coordenador) | ≥ 92 | 100,0 / 100,0 | 97,7 / 99,9 | ✅ |
| — | Scoop de 150 c em 100 ms + vibrato ±50 (sem scoop: 100,0) | custo ≈ 3 | 98,3 | 97,7 | ✅ |
| — | Notas de 2 s: cai 30 c / ondula ±30 c em 2 s / ondula ±30 c em 1 s | ≤ 5 abaixo do v3 | 99,7 / 98,7 / 99,2 | 99,7 / 98,7 / 96,9 | ✅ |
| v1 | Glissando de 80 ms entre notas | ≥ 92 | 97,7 | 97,7 | ✅ |
| N2 | Canto perfeito, ~10 / 15% dos frames não chegam | 100 | 100,0 / 100,0 | 100,0 / 100,0 | ✅ |
| N3 | Segura a nota anterior 150 ms | ≈ calado | 72,4 | 72,4 | ✅ |
| N4 | Ligadas de 50 / 100 ms, 25 ms atrasadas | ≥ 70 / 85 | 100,0 / 99,5 | 100,0 / 99,5 | ✅ |
| A3 | Pausas de 200 ms, atrasado / adiantado 300 ms | simétrico | 57,0 / 58,7 | 57,0 / 58,7 | ✅ |
| A3 | Entra 190 / 400 ms antes (cortando a anterior) | 400 pior | 90,8 / 66,6 | 90,8 / 68,2 | ✅ |
| A4 | +90 c constante | ≤ 40 | 39,1 | 39,1 | ✅ |
| A4(b) | Maior queda em 10 c (Easy / Normal / Hard) | ≤ 10 | 8,5 / 9,7 / 9,7 | 8,5 / 9,7 / 9,7 | ✅ |
| A5 | Sirene / nota fixa | ≤ 15 / ≤ 25 | 9,5 / 22,0 | 0,6 / 22,0 | ✅ |
| — | Amador drift ±20 + vibrato ±50, desvio 0 / +20 / +30 / −40 c | informativo | 100,0 / 96,7 / 90,8 / 88,2 | 100,0 / 96,7 / 90,8 / 88,1 | |
| — | Desvio constante +30 / +50 c sem vibrato | igual ao v3 | 94,2 / 74,6 | 94,2 / 74,6 | ✅ |

Outras mudanças do v4:
- O contorno também não cruza o onset da **próxima** nota (adiantar a seguinte). O recuo do onset (A3) pode chegar a 1 s, para que esse corte caia na troca real.
- Sem isso, "entra 400 ms antes" caía para 56,5. Com isso, dá 68,2.

### E2: ring buffer cheio

- `Capture::dropped_samples()` conta as amostras que o callback não conseguiu entregar à análise.
- O `performance.rs` desconta essas amostras das recebidas nos trechos tocados, e o `missing_ratio` passa a incluí-las.
- Teste que cruza as duas camadas (`ring_drops_count_as_missing_audio_across_scorer_and_session`): só os 100 ms iniciais de cada nota chegam à análise. O scorer sozinho fica ≥ 80, mas a sessão marca treino com o reason.

## Algoritmo v3 (`ALGORITHM_VERSION = 3`; histórico, vale para performances gravadas com `algorithmVersion = 3`)

Decisões: SPEC-006, seção "Algoritmo v3", a partir da [re-revisão do Agente 4](evidence/scoring-review-v2.md). Formulação: comentário de cabeçalho de `crates/scoring-engine/src/scorer.rs` e STATUS da SPEC-006.

**Reproduzir:** `cargo test -p scoring-engine --test regression -- --nocapture --test-threads=1` (≈ 20 s).
- O golden (`golden_results_are_exact`) fixa 12 fixtures. Às 7 do v2 somam-se vibrato ±75 em voz humana, segurar a nota anterior 150 ms, ligadas de 50 ms com 25 ms de atraso, 10% dos frames perdidos e entrada 400 ms antes.
- A comparação v2 × v3 abaixo rodou o `scorer.rs` do v2 (main @ e9694d4) e o do v3 sobre **o mesmo áudio**, numa sonda local fora do repositório, como nas revisões de QA.

**Voz humana:** vogal /a/ com formantes, jitter 1%, shimmer 10%, drift lento de 15 cents (o modelo do Agente 4). "Centrada" quer dizer drift 0. Dificuldade Normal, salvo indicação.

### Metas do v3: v2 × v3 no mesmo áudio

| Item | Caso | Meta v3 | v2 | v3 | ✅ |
|---|---|---|---|---|---|
| N1 | Centrada, vibrato ±50 c a 5,5 Hz (regressão / música de teste) | ≥ 95 | 91,4 / 91,1 | **100,0 / 100,0** | ✅ |
| N1 | Centrada, vibrato ±75 c | ≥ 92 | 77,4 / 77,5 | **99,9 / 99,9** | ✅ |
| N1 | Centrada, vibrato ±100 c | ≥ 88 | 63,3 / 63,9 | **99,7 / 99,7** | ✅ |
| N2 | Canto perfeito, todos os frames | — | 99,7 | 100,0 | ✅ |
| N2 | Canto perfeito, ~5 / 10 / 15% dos frames não chegam | sem perda (acima de 5% vira treino no `performance.rs`) | 95,6 / 90,6 / 88,1 | **100,0 / 100,0 / 100,0** | ✅ |
| N2 | Só os 100 ms iniciais cantados, resto calado (frames chegam) | continua 0 por frame calado | 10,8 | 10,8 | ✅ |
| N3 | Ligadas de 500 ms, segura a anterior 80 ms (calado 80 ms: v2 91,2 / v3 91,9) | ≈ calado | 82,6 | **89,2** | ✅ |
| N3 | Segura a anterior 150 ms (calado 150 ms: 74,4 / 75,1) | ≈ calado | 61,0 | **72,4** | ✅ |
| N4 | Ligadas de 50 ms, 25 ms atrasadas | ≥ 70 | 2,0 | **100,0** | ✅ |
| N4 | Ligadas de 100 ms, 25 ms atrasadas | ≥ 85 | 84,4 | **99,5** | ✅ |
| A3 | Pausas de 200 ms, atrasado / adiantado 300 ms | simétrico | 54,2 / 64,8 | 57,0 / 58,7 (R 0,00 / 0,01) | ✅ |
| A3 | Pausas de 200 ms, atrasado / adiantado 200 ms | simétrico | 72,0 / 77,1 | 73,1 / 74,8 | ✅ |
| A3 | Entra 190 / 400 ms antes e segura (cortando a anterior) | 400 pior que 190 | 91,8 / 71,9 | 90,8 / 66,6 (R 0,52 / 0,01) | ✅ |
| A3 | Pausas de 100 ms, deslocado −200 / +200 ms | simétrico | 79,7 / 69,8 | 75,9 / 74,1 | ✅ |
| A4 | +90 c constante | ≤ 40 | 38,8 | 39,1 | ✅ |
| A4(b) | Maior queda em 10 c, curva 0–300 c de 1 em 1, melodia da regressão (frames ideais): Easy / Normal / Hard | ≤ 10 | 10,2 / **10,9** / 10,6 | 8,5 / **9,7** / 9,7 | ✅ |
| A5 | Sirene de 1 oitava (voz humana) | ≤ 15 | 9,5 | 9,5 | ✅ |
| A5 | Nota fixa, melhor classe (frames ideais) | ≤ 25 | 24,4 | 22,0 | ✅ |

Os mesmos casos, com senoide e com voz humana, estão afirmados em `tests/regression.rs`: `n1_*`, `n2_*`, `n3_*`, `n4_*`, `a3_short_rests_*` e `a4_constant_detune_on_the_regression_song`.

**Curva do amador** (sonda P9b do Agente 4; música de teste, drift ±20 c + vibrato ±50 c, Normal):

| Desvio constante | 0 | +20 c | +30 c | −40 c |
|---|---|---|---|---|
| v2 | 90,4 | 85,6 | 80,8 | 79,2 |
| v3 | 100,0 | 96,7 | 90,8 | 88,2 |

O v3 tirou o custo do vibrato e deixou só o do desvio constante, que segue as tolerâncias do v2 sem mudança. Fica registrado o gatilho de calibração com voz real: o amador típico subiu de 85–90 para 91–100 no Normal. Com desvio de 30–40 c ainda cai para 88–91. ⏳ Confirmar com gravações reais antes de mexer nas tolerâncias.

### O que mudou e por quê

- **A4(b) 10,9 → 9,7:** a queda de 10,7–10,9 entre 50 e 60 c não vinha da curva de tolerância. Vinha da regra "mais perto deste alvo que do anterior": a +60 c, a nota E4 depois de F4 (semitom descendente) nunca ficava mais perto de E4, ficava sem onset e perdia todo o ritmo. No v3, se o cantor nunca chega mais perto, vale o primeiro frame no alvo.
- **Mediana com oitava:** com voz de formantes, o YIN salta oitavas em trocas rápidas de nota (ligadas de 50 ms liam 48 e 76 no lugar de 60 e 64). A mediana em MIDI escolhia valores de oitavas diferentes: ligadas de 50 ms com 25 ms de atraso davam 46,0 com voz humana e 95,8 com senoide. Os valores agora são dobrados para a oitava do próprio frame antes da mediana; a pontuação já ignorava oitava. Resultado: 100,0.
- **Contorno sem vibrato e ornamentos:** só entram na média valores a até 250 c do frame. Um ornamento curto e distante não contamina os vizinhos afinados, e o contorno não mistura os dois lados do onset (N3).
- **Gate:** a acurácia começa no onset desta nota e termina no onset da próxima. É o espelho do N3: quem adianta a nota seguinte paga no ritmo dela, não de novo no gate desta.

### Tabela v1 (continua valendo no v3)

| Caso | Meta | Score | P | R | S | ✅ |
|---|---|---|---|---|---|---|
| Perfeito (senoide) | ≥ 98 | 100,0 | 1,000 | 1,000 | 1,000 | ✅ |
| Perfeito uma oitava abaixo | ≥ 98 | 100,0 | 1,000 | 1,000 | 1,000 | ✅ |
| +100 cents constante | P ∈ [0,45; 0,55] | 30,2 | 0,464 | 0,000 | 0,000 | ✅ |
| +200 cents constante | P = 0, score ≤ 25 | 0,0 | 0,000 | 0,000 | 0,000 | ✅ |
| Silêncio | 0 | 0,0 | | | | ✅ |
| Ruído branco | ≤ 5 | 0,0 | | | | ✅ |
| Atraso de 200 ms | R ∈ [0,3; 0,6], P ≥ 0,7 | 73,1 | 0,802 | 0,448 | 0,804 | ✅ |
| Só 1 de 10 notas cantada | ≤ 15 | 10,0 | 0,100 | 0,100 | 0,100 | ✅ |
| Perfeito com volume 4× | idêntico | 100,0 | | | | ✅ |
| Vibrato ±50 cents a 6 Hz | ≥ 90 | 100,0 | 1,000 | 1,000 | 1,000 | ✅ |
| Voz + acompanhamento a −12 dB | ≥ 85 | 99,8 | 0,998 | 1,000 | 0,998 | ✅ |
| Glissando de 80 ms entre notas | ≥ 92 | 97,7 | 0,965 | 1,000 | 1,000 | ✅ |

Metas do v2 que continuam valendo, medidas no v3:
- A1, notas ligadas repetidas, semitons e tons: 100,0.
- A6, ligadas de 50, 100 e 250 ms: 100,0. As de 30 ms deram 36,1, abaixo da resolução, só informativo.
- A9, voz humana em 3 registros, Normal e Hard, com e sem sopro: 99,7 a 100,0.
- A2, voz-guia vazando a −20 dB: 100,0. O scorer não resolve isso; o vazamento é barrado pelo teste de vazamento (T-004-06).

**Falta de áudio no aparelho (N2, `CaptureStats.missing_ratio`):** em 3 corridas ao vivo de 1 minuto no microfone Realtek desta máquina (`perf_live_5_minutes_*` com `PERF_MINUTES=1`, release), faltaram **0,57%, 0,16% e 0,40%** do áudio. No T-006-07, as contagens de frames ÷ tempo tocado davam 0,3–1,1%. O limite de 5% fica com margem de cerca de 10× sobre o déficit normal deste aparelho. O "40–46 mil amostras/s" registrado no T-006-03 não se repetiu.

## Algoritmo v2 (`ALGORITHM_VERSION = 2`; histórico, vale para performances gravadas com `algorithmVersion = 2`)

Reproduzir: `cargo test -p scoring-engine --test regression -- --nocapture --test-threads=1` (≈ 35 s).
Pipeline completo, Normal salvo indicação. Os casos marcados "A*" vêm da revisão de QA do Agente 4 ([scoring-review.md](evidence/scoring-review.md)). O modelo de voz humana também vem das sondas dele.
O teste `golden_results_are_exact` fixa o `ScoreResult` exato de 7 fixtures: qualquer mudança de resultado quebra o teste.

### Tabela v1 (continua valendo)

| Caso | Meta | Score | P | R | S | Notas | ✅ |
|---|---|---|---|---|---|---|---|
| Perfeito (senoide) | ≥ 98 | 100,0 | 1,000 | 1,000 | 1,000 | 10/10 | ✅ |
| Perfeito uma oitava abaixo | ≥ 98 | 100,0 | 1,000 | 1,000 | 1,000 | 10/10 | ✅ |
| +100 cents | P ∈ [0,45; 0,55] | 30,1 | 0,464 | 0,000 | 0,000 | 0/10 | ✅ |
| +200 cents | P = 0, ≤ 25 | 0,0 | 0,000 | 0,000 | 0,000 | 0/10 | ✅ |
| Silêncio | 0 | 0,0 | 0 | 0 | 0 | 0/10 | ✅ |
| Ruído branco | ≤ 5 | 0,0 | 0 | 0 | 0 | 0/10 | ✅ |
| Atraso de 200 ms | R ∈ [0,3; 0,6], P ≥ 0,7 | 72,3 | 0,802 | 0,431 | 0,772 | 10/10 | ✅ |
| Só 1 de 10 notas | ≤ 15 | 10,0 | 0,100 | 0,100 | 0,100 | 1/10 | ✅ |
| Volume 4× | idêntico | 100,0 | 1,000 | 1,000 | 1,000 | 10/10 | ✅ |
| Vibrato ±50 cents a 6 Hz | ≥ 90 | 91,6 | 0,938 | 0,876 | 0,876 | 10/10 | ✅ |
| Voz + acompanhamento −12 dB | ≥ 85 | 99,7 | 0,997 | 0,998 | 0,995 | 10/10 | ✅ |
| Glissando de 80 ms | ≥ 92 | 94,5 | 0,960 | 0,920 | 0,909 | 10/10 | ✅ |

### Metas do v2

| Achado | Caso | Meta | Score | P | R | S | ✅ |
|---|---|---|---|---|---|---|---|
| A1 | Ligadas repetidas aos pares (500 ms) | R ≥ 0,95 | 100,0 | 1,000 | 1,000 | 1,000 | ✅ (v1: R 0,844) |
| A1 | Ligadas em semitons alternados | R ≥ 0,95 | 100,0 | 1,000 | 1,000 | 1,000 | ✅ |
| A3 | Atrasado / adiantado 100 ms | R simétrico | 90,1 / 91,9 | 0,900 / 0,920 | 0,903 / 0,915 | | ✅ |
| A3 | Atrasado / adiantado 200 ms | R simétrico | 73,0 / 74,8 | 0,800 / 0,820 | 0,448 / 0,461 | | ✅ |
| A3 | Atrasado / adiantado 300 ms | R simétrico | 56,0 / 57,7 | 0,700 / 0,720 | 0,000 / 0,006 | | ✅ |
| A3 | Entra 190 ms antes e segura | (v1: 93,8, R 0,688) | 90,1 | 1,000 | 0,506 | 1,000 | ✅ |
| A4 | +50 / +75 / +90 / +100 / +125 cents | monótono; +90 ≤ 40 | 74,5 / 51,1 / **37,1** / 30,1 / 18,5 | | | | ✅ |
| A4 | Curva 0–300 cents de 1 em 1 (só Scorer) | monótona; salto ≤ 10 pontos em 10 cents | máx. 9,7; +90 = 37,3 | | | | ✅ (meta original ≤ 5: inviável, ver abaixo) |
| A5 | Sirene de 1 oitava, período 400 ms | ≤ 15 | 9,5 | 0,147 | 0,000 | 0,000 | ✅ (v1: 29,9) |
| A5 | Nota fixa contínua (melhor: F4) | ≤ 15 | 24,4 | 0,293 | 0,119 | 0,200 | ❌ meta inviável com justiça, ver abaixo |
| A6 | Ligadas de 50 ms | ≥ 85 | 100,0 | 1,000 | 1,000 | 1,000 | ✅ (v1: 73,7) |
| A6 | Ligadas de 100 ms | ≥ 92 | 100,0 | 1,000 | 1,000 | 1,000 | ✅ (v1: 82,6) |
| A6 | Ligadas de 250 ms | — | 100,0 | | | | ✅ |
| A6 | Ligadas de 30 ms | — (abaixo da resolução: janela de 43 ms) | 34,1 | 0,444 | 0,136 | 0,173 | informativo |
| A8 | Só os 100 ms iniciais de cada nota chegam (só Scorer) | denominador fixo | P = 0,1 | | | | ✅ (v1: 100) |
| A9 | Voz humana (formantes, jitter 1%, shimmer 10%, drift 15 cents), 3 registros, Normal e Hard | ≥ 95 | 99,6 a 100,0 | | | | ✅ |
| A9 | Idem + sopro SNR 10 dB | ≥ 95 | 99,7 a 100,0 | | | | ✅ |
| A2 | Voz-guia vazando −20 / −30 / −40 dB, usuário calado | (T-004-06) | **99,7** / 0,0 / 0,0 | | | | informativo: o scorer não resolve isso |


Evidências sobre as metas que não fecham:
- **(b) "salto ≤ 5 pontos em 10 cents" é incompatível com (c) "+90 ≤ 40" e com perfeito ≈ 100.** De 0 a 90 cents há 9 passos de 10 cents, e cair de 100 para ≤ 40 exige ≥ 60 pontos, ou seja, ≥ 6,7 por passo. Com o limite em 10 pontos o degrau some (era de 35 pontos em 1 cent), e a curva medida tem salto máximo de 9,7.
- **"Nota fixa ≤ 15":** quem sustenta F4 canta de fato as 2 notas F4 da música (20% da duração) com afinação perfeita. Qualquer pontuação justa dá crédito a essas notas. O resto do score vem das notas vizinhas a 1 semitom (P = 0,46 por nota). Para baixar dos 24,4 seria preciso tirar crédito de notas bem cantadas, o que contradiz "Só 1 de 10 notas" = 10. O v2 já tira o ritmo dessas notas quando o cantor não "chega" nelas (ele já estava na altura antes da nota). A regressão afirma ≤ 25.

## Algoritmo v1 (histórico; vale para performances gravadas com `algorithmVersion = 1`)

### Tabela de aceite da SPEC-006 (pipeline completo)

Caminho completo: áudio sintético a 48 kHz → `audio_engine::analyze_buffer` → `Scorer` (Normal).
Tempo de cada frame = centro da janela de análise.
Música de teste: 10 notas de 1000 ms com pausas de 200 ms, começando em 500 ms, melodia C4 D4 E4 F4 G4 A4 G4 F4 E4 D4.
Voz em amplitude 0,2 (≈ −17 dBFS RMS), gate padrão (piso −60 dBFS + 10 dB).

Reproduzir: mesmo comando, no commit `ee22736` (código v1).

| Caso | Esperado (SPEC-006) | Score | P | R | S | Notas acertadas | ✅ |
|---|---|---|---|---|---|---|---|
| Perfeito (senoide na nota) | score ≥ 98 | 100,0 | 1,000 | 1,000 | 1,000 | 10/10 | ✅ |
| Perfeito uma oitava abaixo | score ≥ 98 | 100,0 | 1,000 | 1,000 | 1,000 | 10/10 | ✅ |
| +100 cents constante | P ∈ [0,45; 0,55] | 32,4 | 0,499 | 0,000 | 0,000 | 0/10 | ✅ |
| +200 cents constante | P = 0 e score ≤ 25 | 0,0 | 0,000 | 0,000 | 0,000 | 0/10 | ✅ |
| Silêncio | score = 0 | 0,0 | 0,000 | 0,000 | 0,000 | 0/10 | ✅ |
| Ruído branco (uniforme, pico 0,3, seed fixa) | score ≤ 5 | 0,0 | 0,000 | 0,000 | 0,000 | 0/10 | ✅ |
| Atraso de 200 ms em todas as notas | R ∈ [0,3; 0,6] e P ≥ 0,7 | 73,6 | 0,802 | 0,472 | 0,802 | 10/10 | ✅ |
| Só 1 de 10 notas iguais cantada | score ≤ 15 | 10,0 | 0,100 | 0,100 | 0,100 | 1/10 | ✅ |
| Perfeito com volume 4× | idêntico ao perfeito | 100,0 | 1,000 | 1,000 | 1,000 | 10/10 | ✅ (`ScoreResult` igual bit a bit) |
| Vibrato ±50 cents a 6 Hz | score ≥ 90 | 100,0 | 1,000 | 1,000 | 1,000 | 10/10 | ✅ |
| Voz + acompanhamento a −12 dB | score ≥ 85 | 99,5 | 0,994 | 1,000 | 0,994 | 10/10 | ✅ |
| Perfeito com glissando de 80 ms entre notas | score ≥ 92 | 97,1 | 0,963 | 1,000 | 0,965 | 10/10 | ✅ |
| Extra: perfeito com voz harmônica (8 harmônicos 1/k) | — | 100,0 | 1,000 | 1,000 | 1,000 | 10/10 | ✅ |

Como cada caso foi gerado:
- **Voz + acompanhamento**: voz com 8 harmônicos + tríade maior uma oitava abaixo da nota atual (fundamental, terça, quinta). A tríade se mantém durante a pausa seguinte, e o RMS total dela fica 12 dB abaixo do da voz.
- **Glissando**: cada nota começa na altura da nota anterior e desliza (linear em MIDI) até o alvo nos primeiros 80 ms.
- **Atraso**: cada nota é cantada de `início + 200 ms` até `fim + 200 ms`. O onset medido fica a ≈ 196 ms do início da nota.

Observações:
- **+100 cents** cai exatamente na fronteira p = 0,5. Por isso, sustain e onset (que exigem p ≥ 0,5) dependem de erro subcent da análise e ficam em 0 neste caso. A spec só fixa P, que está correto. Nenhum parâmetro foi ajustado.
- O **vibrato ±50 cents** nunca passa de T_full = 50 cents (Normal). Por isso vale 100, coerente com a fórmula.
- Nenhum parâmetro da fórmula baseline precisou de ajuste: todas as linhas passam com folga.

## Análise de pitch (SPEC-004)

Reproduzir: `cargo test -p audio-engine`

| Critério / caso | Resultado medido |
|---|---|
| Senoide 440 Hz: f0 ∈ [438, 442] em ≥ 95% dos frames | 100% dos frames. Erro máximo 0,07 cents |
| Senoides 75 a 1080 Hz (8 frequências): ±1% | 100% dos frames. Erro máximo 0,19 cents (1080 Hz) |
| Voz sintética 110 Hz (harmônicos 1–10): ±1%, sem erro de oitava | ≥ 95% (teste) |
| Fundamental ausente (harmônicos 2–8 de 110 Hz) | período correto (110 Hz) em ≥ 95% |
| Oitavas 110/220/440/880 Hz (harmônicas) | cada uma no próprio valor, ±1% |
| Glissando exponencial 200→400 Hz em 2 s | ±2% da frequência instantânea em ≥ 95% |
| Silêncio digital | 0 frames vozeados, f0 = None, −120 dBFS |
| Ruído branco (3 seeds, pico 0,3) | 0 frames vozeados (critério: ≤ 1%). Confiança máxima 0,14 |
| −30 vs −6 dBFS (senoide 330 Hz) | mesmo `voiced`; f0 com diferença < 0,01 Hz; confiança com diferença < 1e-3 |
| Clipping (senoide saturada) | ≥ 99% dos frames com `clipped` |
| Tom de 40 Hz (abaixo da faixa) | f0 = None em todos os frames |
| Tom de 2 kHz (acima da faixa) | sem altura desde a T-022-10. Antes era lido como 1000 Hz, o subharmônico, o que fazia cliques de teclado virarem voz (pitch-robustness.md, "Transientes") |

## Custo de CPU (T-022-36: computador fraco)
**O que mede:** o teste `crates/scoring-engine/tests/cpu_budget.rs` (ignorado, release). A música tem 5 min e 1000 notas (250 ms + 50 ms de pausa), cantada por uma voz de 12 harmônicos.
- **(a) Análise ao vivo:** `analyze_packets`, o mesmo caminho do callback, com preenchimento de lacuna, YIN e gate, em pacotes de 10 ms e 2% perdidos. Inclui o `Scorer::push` por quadro.
- **(b) `Scorer::finish`:** busca de sincronia ±40 ms (9 alinhamentos) mais o tom do cantor.
  - Cantor afinado.
  - Cantor 150 c fora: é o pior caso, porque cada alinhamento ainda refaz a nota transposta.
- **Como roda:** em 1 núcleo, com prioridade baixa (`start /affinity 1 /low`), simulando um notebook fraco.
- **Máquina:** i5-11400H a 2,7 GHz, com os outros agentes compilando ao mesmo tempo (carga ~17%). Cada medida é a melhor de 3; o teste rodou 3 vezes.

| | 1 núcleo, prioridade baixa | Sem limite | Meta |
|---|---|---|---|
| Análise ao vivo (YIN + gate + preenchimento) | 1,5–3,2% de um núcleo | 1,7–1,8% | < 10% |
| `Scorer::push` (ao vivo, por quadro) | 0,02–0,04% de um núcleo | 0,02–0,03% | (dentro da linha acima) |
| `finish`, cantor afinado | 0,27–0,56 s | 0,53 s | < 2 s |
| `finish`, cantor 150 c fora (pior caso) | 0,76–1,28 s | 0,55 s | < 2 s |

**Dentro da meta, nada corrigido.**

**Margem preventiva (depois da medida acima):** os 8 deslocamentos da busca de sincronia são independentes. Agora rodam um por thread (`std::thread::scope`), na mesma ordem e com a mesma regra de empate.
- **Resultado bit a bit igual:**
  - golden 33/33;
  - `parallel_sync_search_equals_the_serial_one` compara com a busca serial em 10 execuções × 3 dificuldades, incluindo atrasos no meio do caminho entre dois deslocamentos.
- **`finish` no pior caso (cantor fora do tom), com a máquina compartilhada:**

| Núcleos | Antes (serial) | Depois (threads) |
|---|---|---|
| 1 núcleo, prioridade baixa | 0,76–1,28 s | 0,74 s |
| 2 núcleos lógicos, prioridade baixa | — | 0,38–0,54 s (um de 4 rodou com 1,4 s, com a máquina a 54% de carga) |
| Sem limite (12) | 0,55 s | 0,22 s |

Com o cantor afinado: 0,23–0,25 s em 2 núcleos, 0,12 s sem limite.

**Margem:**
- A análise ao vivo aguenta uma CPU ~3× mais lenta por núcleo com folga (< 10%).
- O `finish` no pior caso fica perto de 2 s numa CPU 1,5–2× mais lenta por núcleo. Numa CPU ~3× mais lenta (um Celeron de entrada) chegaria a ~2,5–3,8 s.
- Se isso aparecer, o caminho já está anotado no código (`ponytail` em `Scorer::finish`): busca grossa-fina em vez de 9 recontagens completas.
- A medida antiga (`analyze_buffer`, 2,7% de um núcleo) fica substituída por esta, que usa o caminho ao vivo.

## Atraso do feedback ao vivo na tela (T-022-38, estudo)
**Pergunta:** quanto tempo a nota cantada leva para aparecer no painel ao vivo, e se uma "nota provisória" sem a mediana centrada (±2 quadros) a mostraria antes sem piscar. Nada foi mudado em produção.

**Caminho modelado** (`crates/scoring-engine/tests/live_latency.rs`, ignorado):
1. Pacotes de 10 ms do driver entram no `analyze_packets`; um quadro fica pronto quando chega o pacote com a sua última amostra.
2. O `Scorer::push` produz o feedback do quadro i quando chega o quadro i + 2.
3. Um `LiveTick` sai a cada 3 quadros (`TICK_EVERY`).
4. O rastro do `NoteLane` desenha o `sungMidi` no tempo do próprio quadro.

O IPC e o quadro do WebView (≤ 16,7 ms) somam-se igual em todas as variantes. O teste confere que a variante "hoje" é a mediana do Scorer (mais de 1000 quadros iguais).

**O que se mede:**
- **Atraso:** da troca de nota até o 1º tick com a nota nova (±50 c), em passos A3↔E4 a cada 400 ms.
- **Cabeça do rastro:** quanto o ponto mais novo fica atrás do quadro que ele representa.
- **Picos:** um tick que sai > 100 c (ou > 600 c, oitava) dos dois vizinhos para o mesmo lado.
- **Piscada:** um tick sem voz entre dois com voz.
- **Vozes reais:** a1–a4 (CC, locais, sem gabarito).

| Variante | Troca de nota até a tela: mediana / p90 | Cabeça do rastro | Picos > 100 c / min (a1, a2, a3, a4) | Picos de oitava / min (a1–a4) |
|---|---|---|---|---|
| Hoje: mediana ±2 | 80 / 90 ms | 49 ms | 9,7; 13,8; 16,0; 15,4 | 5,9; 9,7; 0; 11,6 |
| Provisória: bruta | 60 / 70 ms | 29 ms | 18,9; 25,1; 37,6; 13,7 | 9,2; 14,4; 0; 10,8 |
| Mediana ±1 | 70 / 80 ms | 39 ms | 14,0; 23,5; 28,7; 13,7 | 8,1; 11,3; 0,6; 9,6 |
| Mediana ±2 + histerese de oitava só na tela | 80 / 90 ms | 49 ms | 3,8; 7,7; 16,0; 5,0 | 0,5; 2,0; 0; 1,7 |

**Nas vozes sintéticas** (limpa e com sopro SNR 10 dB), longe das trocas de nota, não há picos nem piscadas em nenhuma variante. Nas trocas, os quadros que pegam as duas notas dão picos de oitava em todas as variantes menos na histerese.

**De onde vêm os 49 ms da cabeça do rastro:**
- meia janela do YIN (2048 amostras: 21 ms);
- a mediana olha 2 quadros à frente (20 ms);
- o pacote (0–10 ms);
- o tick a cada 3 quadros (0–20 ms).

Da troca de nota até a tela ainda entram os quadros de transição, cuja janela pega as duas notas.

**Por que a mediana não tira os picos de oitava:** ela dobra os vizinhos para a oitava do próprio quadro. A pontuação precisa disso, porque erro de oitava não conta. Na tela, porém, um quadro lido uma oitava fora desenha um pico no rastro, porque o `sungMidi` não é dobrado.

### Proposta (nada implementado)
1. **Não usar a nota provisória bruta.**
   - Ganha 20 ms: a troca de nota aparece em 60 ms em vez de 80, e a cabeça do rastro fica 29 ms atrás do quadro em vez de 49.
   - Mas quase dobra os picos visíveis nas vozes reais. Em a3, por exemplo, vai de 16 para 37,6 por minuto.
   - A mediana ±1 fica no meio: ganha 10 ms e aumenta os picos em 45–80%.
2. **Histerese de oitava só na tela** (rastro do `NoteLane`, arquivo do A3; ou no Rust antes do tick):
   - um salto de ~oitava (≥ 10 st, a até 2 st de oitavas inteiras) volta para a oitava do último ponto mostrado, a não ser que o tick seguinte confirme;
   - picos de oitava caem de 5,9–11,6 para 0–2 por minuto, e os picos > 100 c caem em a1, a2 e a4;
   - não atrasa movimento de melodia;
   - uma troca de oitava de verdade aparece 1 tick (30 ms) depois;
   - a pontuação não muda.
3. **Ganho de atraso sem piscar: tick a cada quadro** (`TICK_EVERY` 3 → 1).
   - Tira em média 10 ms (0–20 ms).
   - Custa o triplo de eventos IPC (100/s em vez de 33/s) e de leituras do painel. Medir antes; a decisão é do A1/A3.
4. **O resto é do detector.** A meia janela de 21 ms vem da janela de 43 ms, que o E2 (82 Hz) precisa. Encurtar a janela pioraria os graves. Não proponho.

### Implementado: histerese de oitava na tela (T-022-41)
**Onde:** `scoring_engine::OctaveHold`, aplicado em `Session::on_frame` ao montar o `LiveTick`. Só o `sungMidi` do tick muda, e a pontuação não vê nada disso.

**Mesmo estudo, rodando o código de produção:**

| Voz real | Picos > 100 c / min, antes → depois | Picos de oitava / min, antes → depois | Piscadas / min |
|---|---|---|---|
| a1 | 9,7 → 3,8 | 5,9 → 0,5 | 13,5 (igual) |
| a2 | 13,8 → 7,7 | 9,7 → 2,0 | 13,3 (igual) |
| a3 | 16,0 → 16,0 | 0 → 0 | 16,0 (igual) |
| a4 | 15,4 → 5,0 | 11,6 → 1,7 | 6,6 (igual) |

**O que não mudou:**
- Troca de nota até a tela: 80 / 90 ms, como antes.
- Cabeça do rastro: 49 ms, como antes.
- Nas trocas de nota sintéticas, os picos de oitava caem de 15,7–34 para 0 por minuto.

**Testes:**
- `octave_hold_drops_a_lone_octave_spike_and_shows_a_real_change_one_value_late` (`scorer.rs`).
- `ticks_hold_the_octave_of_the_sung_pitch_and_change_nothing_else` (`performance.rs`): o tick segura a oitava enquanto o feedback do Scorer pula. Todos os outros campos são iguais, e o resultado é igual ao de um `Scorer` direto.
- Mutação: sem o `OctaveHold` no tick, esse teste falha.
- Golden 33/33.

## Ruído de sala, voz baixa e microfone de notebook (T-022-42, estudo)
**Pergunta:** quanto o ruído de sala ou de ventilador e o ganho baixo derrubam a nota de quem canta afinado, se o ruído vira nota falsa no silêncio, e se o aviso de microfone aparece na hora certa. Nada foi mudado em produção.

**Caminho** (`crates/scoring-engine/tests/room_noise.rs`, ignorado):
- **Vozes:** a1–a4 (CC, locais em `MON_ACAPELLA_DIR`, nunca versionadas). Cada voz é pontuada contra as notas do seu próprio take limpo (`segment_notes`); a "queda" é a nota limpa menos a nota com ruído.
- **Ruído, gerado no teste:**
  - "sala": branco passa-baixa em 800 Hz mais uma camada branca;
  - "ventilador": ronco abaixo de 200 Hz, zumbido de 90 Hz com harmônicos, ondulação de 0,5 Hz.
  - O SNR é medido contra o RMS da voz ativa.
- **Microfone:** o chiado próprio do microfone (−70 dBFS) entra depois do ganho.
- **Fluxo do app:** 3 s só de ruído → `calibrate_noise` (piso = p90; `Noisy` acima de −40 dBFS) → gate piso + 10 dB → `analyze_buffer` → Scorer Normal.
- **Teste de voz:** `check_voice` (`TooQuiet` se o p90 da voz < piso + 10 dB) nos primeiros 5 s de canto. O app não chama essa função hoje.
- **Silêncio:** 60 s só de ruído, mais os quadros a ≥ 150 ms de qualquer quadro com voz no take limpo (as pausas da música).

| Voz | Duração | Voz ativa (dBFS RMS) | Notas do take limpo | Nota limpa |
|---|---|---|---|---|
| a1 | 173 s | −18,2 | 301 | 82,3 |
| a2 | 232 s | −16,6 | 274 | 82,9 |
| a3 | 192 s | −20,9 | 338 | 63,8 |
| a4 | 228 s | −15,8 | 272 | 94,2 |

A coluna "folga" é o p90 do teste de voz menos o piso calibrado.

| Ruído | SNR | Ganho | Piso (dBFS) | Folga (dB) | Queda: média / pior | `Noisy` | `TooQuiet` | Só ruído: quadros com voz / notas por min | Voz nas pausas | Gate +6 dB (só evidência): queda média / só ruído com voz |
|---|---|---|---|---|---|---|---|---|---|---|
| nenhum (só o chiado) | — | −20 dB | −70 | 34 | 1,6 / 2,1 | 0/4 | 0/4 | 0% / 0 | 0 | 1,3 / 0% |
| nenhum (só o chiado) | — | −30 dB | −70 | 24 | 4,9 / 7,8 | 0/4 | 0/4 | 0% / 0 | 0 | 2,9 / 0% |
| nenhum (só o chiado) | — | −40 dB | −70 | 14 | 37,6 / 51,7 | 0/4 | 0/4 | 0% / 0 | 0 | 16,7 / 0% |
| sala | 20 dB | 0 dB | −37 | 22 | 9,1 / 16,8 | 3/4 | 0/4 | 0% / 0 | 0 | 4,0 / 0% |
| sala | 20 dB | −20 dB | −57 | 21 | 9,4 / 17,5 | 0/4 | 0/4 | 0% / 0 | 0 | 4,0 / 0% |
| sala | 10 dB | 0 dB | −27 | 12 | 51,3 / 72,9 | 4/4 | 1/4 | 0% / 0 | 0 | 27,7 / 0% |
| sala | 10 dB | −20 dB | −47 | 12 | 51,3 / 72,9 | 0/4 | 1/4 | 0% / 0 | 0 | 27,8 / 0% |
| sala | 5 dB | 0 dB | −22 | 8 | 74,7 / 83,6 | 4/4 | 4/4 | 0% / 0 | 0 | 53,0 / 0% |
| sala | 5 dB | −20 dB | −42 | 8 | 74,7 / 83,6 | 0/4 | 4/4 | 0% / 0 | 0 | 53,0 / 0% |
| ventilador | 20 dB | 0 dB | −36 | 21 | 12,2 / 23,5 | 4/4 | 0/4 | 0% / 0 | 0 | 5,2 / 0% |
| ventilador | 20 dB | −20 dB | −56 | 20 | 12,6 / 24,1 | 0/4 | 0/4 | 0% / 0 | 0 | 5,4 / 0% |
| ventilador | 10 dB | 0 dB | −26 | 11 | 57,9 / 77,8 | 4/4 | 1/4 | 0% / 0 | 0 | 34,3 / 0% |
| ventilador | 10 dB | −20 dB | −46 | 11 | 58,0 / 77,9 | 0/4 | 1/4 | 0% / 0 | 0 | 34,4 / 0% |
| ventilador | 5 dB | 0 dB | −21 | 6 | 77,3 / 86,1 | 4/4 | 4/4 | 0% / 0 | 0 | 60,6 / 0% |
| ventilador | 5 dB | −20 dB | −41 | 6 | 77,3 / 86,1 | 1/4 | 4/4 | 0% / 0 | 0 | 60,8 / 0% |

### Achados
1. **Nenhuma nota falsa no silêncio.** Em todas as condições, 0% de quadros com voz em 60 s só de ruído e nas pausas da música, com o gate de +10 dB e também com +6 dB. O piso calibrado pelo p90 segura o ruído estacionário.
2. **Quem manda na queda é a folga da voz sobre o piso, não o ganho nem o tipo de ruído.**
   - Folga ≥ 20 dB: queda média 2–13.
   - Folga 14 dB: 38.
   - Folga 11–12 dB: 51–58.
   - Folga 6–8 dB: 75–77.
   - Com o mesmo SNR, ganho 0 e −20 dB dão a mesma queda: o chiado de −70 fica muito abaixo.
   - A causa é o gate: as sílabas fracas e os finais de nota ficam abaixo de piso + 10 dB e não contam.
3. **O `Noisy` (piso acima de −40 dBFS, absoluto) erra para os dois lados.**
   - Acende em SNR 20 com ganho normal (3–4 de 4), onde a queda é pequena (9–12).
   - Fica apagado com ganho −20 dB mesmo em SNR 5 (0–1 de 4), onde a queda é de ~75.
   - Fica apagado com voz baixa sem ruído (ganho −40 dB), onde a queda é de 38.
4. **O `TooQuiet` (folga < 10 dB) avisa tarde e nunca aparece.**
   - Acende em SNR 5 (4/4), raramente em SNR 10 (1/4) e nunca com ganho −40 dB, onde a queda já é de 38–58.
   - O app não chama `check_voice`. O texto de `tooQuiet` existe em Mic.tsx, mas não aparece nunca.

### Proposta (nada implementado)
1. **Aviso pela folga, não pelo piso absoluto** (UI do A3 + limiar no `calibration.rs`, meu):
   - depois da calibração, um teste de voz de ~5 s ("cante um trecho");
   - aviso se o p90 da voz ficar menos de **18 dB** acima do piso. Na tabela, isso separa as condições de queda ≤ 13 (folga ≥ 20) das de queda ≥ 38 (folga ≤ 14), sem nenhum erro;
   - texto sugerido: "Sua voz está pouco acima do ruído: aproxime o microfone, aumente o ganho ou reduza o ruído da sala. A nota pode sair mais baixa.";
   - o `Noisy` absoluto deixa de ser aviso: com folga boa ele só assusta (SNR 20, queda 9–12).
2. **Gate de +6 dB: evidência para o v7, não para agora.**
   - Corta a queda pela metade nas condições ruins (SNR 10: 51–58 → 28–34) e não cria voz no silêncio, *com ruído estacionário*.
   - Ruído que muda (conversa, TV) não foi medido e pode abrir o gate. Muda a pontuação: exige `ALGORITHM_VERSION` 7 e o dono.
3. **Nada muda na pontuação v6.**

## Dispositivo real (2026-11-19)

`cargo test -p audio-engine --test device -- --ignored --nocapture --test-threads=1`
- ✅ Listagem: "Grupo de microfones (Realtek(R) Audio)" (padrão, 48 kHz, 2 canais), "Microfone (Steam Streaming Microphone)" e "Headset Microphone (Oculus Virtual Audio Device)".
- ✅ Captura de 2 s no dispositivo padrão: 173 frames (≈ 100/s depois da partida do stream), `sample_index` monotônico, sem erro de driver.
- ❓ Piso de ruído medido: −104,8 dBFS. É baixo demais para um microfone embutido, o que sugere microfone mudo ou bloqueado pela privacidade do Windows. Não serve como calibração real.

## Extremos de tessitura de ponta a ponta (T-022-34)
Caminho: voz sintética (`HUMAN`, formantes de /a/, jitter, shimmer e deriva) → `analyze_buffer` → Scorer Normal.

Os testes estão em `regression.rs`:
- `t034_perfect_in_any_octave_scores_at_least_98`;
- `t034_octave_cheats_gain_nothing`.

Em `scorer.rs`, `octave_flips_between_unvoiced_frames_cost_nothing`.

| Caso | Voz humana | + sopro SNR 10 dB |
|---|---|---|
| Baixo E2–A2 contra música 2 / 3 oitavas acima | 99,8 / 99,8 | 99,8 / 99,8 |
| Soprano C5–C6 contra música 2 / 3 oitavas abaixo | 100 / 100 | 100 / 100 |
| Troca de oitava na frase (5 notas −12, 5 notas 0) | 100 | 100 |
| Troca no meio da nota (−12 → 0) | 99,8 | 99,3 |
| Falsete no meio da nota (0 → +12) | 100 | 100 |
| Alterna de oitava a cada 150 ms (gesto, não canto numa oitava; meta ≥ 95) | 99,1 | 96,7 |

**Trapaça:** a dobra de oitava não dá ponto a quem trapaceia.
- **Sirene de 3 oitavas (E2–E5):** 0,1–2,1, contra música em qualquer registro (meta ≤ 15, como a sirene de 1 oitava do A5).
- **Nota fixa pulando 3 oitavas a cada 150 ms:** 7,8–22,0 conforme a classe de altura. É o mesmo teto da nota fixa do A5 (≤ 25, por desenho).

**Nada errou, nada foi corrigido.** `ALGORITHM_VERSION` continua 6.

**O que cada teste prende:**
- **Dobra no erro em cents:** tirá-la derruba o teste de ponta a ponta.
- **Dobra na mediana de 5 quadros** (`smoothed_midi`): o teste de ponta a ponta não percebe se ela sai. Nos áudios sintéticos, as janelas que misturam oitavas têm mediana na classe certa.
- **Por isso o teste de unidade novo:** ele prende o caso em que a dobra da mediana importa. É um detector que troca de oitava quadro a quadro, com quadros sem voz entre eles, como a voz soprosa em sala pequena de T-022-28.
  - Nesse caso, as janelas ficam com um número par de valores a uma oitava de distância.
  - Sem a dobra, o meio delas cai num trítono: a nota cai de 72,8 para 70,3.

## Pendente ⏳

- Validação com voz real no microfone (pitch, gate, clipping, calibração): exige o proprietário e entra no checklist em `docs/testing/evidence/`.
- Calibração de latência real (SPEC-004 R7) e vazamento da música para o microfone (R9).
