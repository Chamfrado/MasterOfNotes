# Offset automático errando segundos: diagnóstico e correção (fluxo "Alinhar automaticamente")

Agente 2 · 2026-12-05 · `song-analysis/src/align.rs` · material CC BY fora do repositório (Lei 19)

## Relato

O proprietário relatou que o offset automático "errou muito" em todas as músicas que testou, inclusive numa do YouTube. Num dos casos, o offset certo era −190 ms e o botão **"Alinhar automaticamente"** propôs +4537 ms.

Esse botão roda `align_offset_ms`: compara as notas da referência, sintetizadas como croma, com a mistura da música, procurando o deslocamento dentro de ±15 s.

## Causa

O áudio que a WebView decodifica é o arquivo da música (`videoSrc(song)`).
- Numa música do YouTube já preparada, esse arquivo é **só o instrumental** (achado A2 do E2E v0.3.0).
- Num karaokê da biblioteca, também não há voz.

Sem a melodia no áudio, sobra só a harmonia para casar com as notas. Quando o acompanhamento se repete (loop, refrão, progressão de acordes), a harmonia casa quase igualmente bem a cada período, e o maior pico cai num deslocamento arbitrário. A confiança acusava isso, ficando abaixo de 0,5. Mesmo assim, a tela colocava a proposta na prévia e oferecia "Aplicar".

Os outros dois fluxos não são a causa:
- **Karaokê + clipe no job (`align_audio_ms`, áudio × áudio):** acertou em ≤ 2 ms em todos os casos medidos abaixo.
- **Música original do YouTube:** as notas vêm da voz do próprio arquivo, então o offset é 0 por construção. O atraso de priming do AAC e a latência do player não foram medidos ❓. Eles podem explicar uma correção de alguns décimos de segundo, como os −190 ms, mas não de segundos.

## Medição

O teste é `diagnose_alignment_on_real_voices` (`align.rs`, `#[ignore]`).

- **Voz:** 4 acapellas CC BY do ccMixter (a1–a4, 173–232 s), decodificadas para f32 mono 44,1 kHz em `C:/tmp`. Não ficam no repositório e não são nomeadas aqui.
- **Referência:** as notas da própria acapella (`song_analysis::transcribe`), deslocadas −1200 / +2500 / −4321 ms.
- **Acompanhamento:** sintético, uma tríade por compasso de 2 s, escolhida pelas classes de altura da melodia. Assim a harmonia se repete onde a melodia se repete.
  - "Em loop" = os 4 primeiros compassos repetidos a música inteira, como em música feita sobre loop.
  - "Voz −12 dB" = a voz 12 dB abaixo do nível do acompanhamento.

Medido antes da correção. Cada linha reúne 4 vozes × 3 deslocamentos (12 casos). "Rival" é o maior pico a mais de 1 s do primeiro.

| Áudio | Erro | Confiança | Rival ÷ 1º pico |
|---|---|---|---|
| Só voz | 7–14 ms | 0,84–0,94 | 0,06–0,16 |
| Voz 0 dB + acompanhamento | 9–12 ms | 0,82–0,94 | 0,06–0,18 |
| Voz −12 dB + acompanhamento | 3–13 ms | 0,78–0,89 | 0,11–0,22 |
| Só acompanhamento (instrumental/karaokê) | 32–66 ms em 11; **16,2 s** em 1 (confiança 0,07) | 0,00–0,53 | 0,47–1,00 |
| **Só acompanhamento em loop** | **1,2–17,6 s** nos 12 | **0,03–0,19** | **0,81–0,97** |

`align_audio_ms`, clipe × karaokê ressintetizado, atrasado +1200 / +4321 ms (4 vozes):

| Caso | Erro | Confiança |
|---|---|---|
| Mesma introdução | ≤ 1 ms | 0,84–0,93 |
| Karaokê com 8 s a mais de introdução | ≤ 2 ms | 0,85–0,95 |
| Em loop | ≤ 2 ms | 0,02–0,88 |

**Leitura:**
- Com melodia audível, mesmo a −12 dB, o alinhamento acerta em ≤ 14 ms com confiança ≥ 0,78.
- Sem melodia, sobre acompanhamento em loop, o erro é de segundos e os picos ficam quase empatados (rival a 81–97% do primeiro). É o padrão do relato.
- A confiança é honesta nesses casos (≤ 0,19). O erro estava em usar a proposta mesmo assim.

## Correção

- **Backend (`align.rs`):** com confiança < 0,5, `align_offset_ms` devolve offset 0, ou seja, manter o atual, junto com a confiança calculada. `align_audio_ms` não muda: no loop ele acerta, e a confiança baixa já é tratada pelo job.
  - Teste rápido na suíte: `karaoke_without_a_melody_keeps_the_current_offset` (acompanhamento em loop sem melodia → offset 0, confiança < 0,5).
- **UI (Agente 3):** com confiança < 0,5, avisar que não foi possível alinhar com segurança porque o áudio não tem a melodia, sem prévia e sem "Aplicar". Esconder o botão nas músicas do YouTube preparadas, cujo arquivo é instrumental e cujas notas já estão alinhadas por construção.

## Limites (❓)

- O acompanhamento é sintético; a voz é real. Instrumentais reais têm bateria e timbres que o croma já descarta (média removida por quadro), mas isso não foi medido com instrumentais CC reais.
- Nas 3 linhas "só acompanhamento" com confiança 0,52–0,53, o erro foi de 33–51 ms e a proposta continua sendo usada.
- Não sabemos ainda a confiança que a tela mostrou ao proprietário no caso +4537. Se foi ≥ 0,5, este diagnóstico não cobre o caso.

## Próximo passo (v0.4.0, voz guia)

Com a voz separada guardada em disco, "Alinhar" pode voltar nas músicas do YouTube, alinhando as notas contra a voz em vez do instrumental. Pela tabela, com voz o erro é ≤ 14 ms.

## Como reproduzir

```sh
# decodifique os áudios CC para f32 LE mono 44,1 kHz numa pasta (fora do repositório)
ALIGN_MATERIAL=C:/tmp/mon-speech/align \
  cargo test --release -p song-analysis --lib diagnose_alignment_on_real_voices -- --ignored --nocapture
```

São cerca de 6 min em release. Depois da correção, as linhas com confiança < 0,5 mostram proposta +0, e a coluna "1º pico" continua mostrando o lag bruto.
