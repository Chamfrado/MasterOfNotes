# Referência automática e alinhamento: medições (SPEC-012, T-012-01/02)

Autor: Agente 2 · 2026-11-20 · crate `crates/song-analysis`.
Legenda (Lei 17): ✅ medido nesta máquina · ❓ estimado ou não verificado · ⏳ pendente.
Máquina: i5-11400H (6 núcleos / 12 threads), 32 GB, Windows 11.

O material de teste é sintético e de autoria própria (Lei 19). É o mesmo do spike ([auto-reference-spike.md](../research/auto-reference-spike.md)), com 4 min e 378 notas:
- **pop com voz-guia:** voz de formantes a 0 dB do acompanhamento;
- **pop com melodia instrumental:** lead a −3 dB;
- **pop karaokê:** só o acompanhamento.

O modelo e a DLL ficaram só no scratchpad do Agente 2 e foram apagados ao final. Nada disso entra no repositório.

## Resumo R7

| Meta (SPEC-012 R7) | Resultado | |
|---|---|---|
| 4 min em ≤ 3 min de relógio | **~145–150 s** com a CPU livre; 160–231 s com builds de outros agentes rodando ao mesmo tempo (veja a tabela) | ✅ sem concorrência; ❓ com a máquina ocupada |
| Pico de memória ≤ 1,5 GB | **1313 MiB** em 4 min e 1435 MiB em 10 min, depois da T-012-07; antes, 1352 e 1535 MiB | ✅ |
| ≥ 95% de notas corretas em voz sintética sobre acompanhamento | **precisão 98,3%** (292 de 297 geradas); recall 77,2%; cantor perfeito contra a referência gerada: **98,2** | ✅ |

## Runtime ONNX (decisão aprovada pelo coordenador)

Medido com o MDX-Net Voc_FT, um trecho do modelo (4 × 3072 × 256, 5,75 s de áudio); 4 min são 42 trechos ✅.

| Opção | s/trecho | 4 min | Pico | Instalador (xz) | Por que não / por que sim |
|---|---|---|---|---|---|
| `tract` 0.23 (Rust puro), 12 threads | 4,5–6,1 | ~220 s | 586 MB | +~5 MB | passa da meta de 3 min |
| `ort` estático (binário da pyke) | 3,5 | ~150 s | 2,5 GB | +~5 MB | o build baixa um `.lib` de 360 MB; o `.exe` passa a importar DirectML, D3D12 e MSVCP140 na partida do app inteiro |
| **`ort` load-dynamic + `onnxruntime.dll` oficial 1.31.1, sem arena/mem-pattern** | 3,6 | ~150 s | 1,23 GB | +4,5 MB (DLL de 17,3 MB) | **escolhido**: a DLL só carrega ao gerar |

As saídas das três opções batem entre si (mesma soma de controle do tensor de saída). Sem o arena de memória, o `ort` cai de 2,5 GB para 1,2 GB de pico, na mesma velocidade.

DLL: NuGet `Microsoft.ML.OnnxRuntime` 1.31.1, `runtimes/win-x64/native/onnxruntime.dll`, 17.253.728 bytes, SHA-256 `cb2fa518b18356617f6f9f460c012501da2819ec7e5c1d80bd8f5de20492db0c`, MIT.

O crate procura a DLL em `ORT_DYLIB_PATH` e, se não achar, em `<pasta do exe>/onnxruntime.dll`. O caminho é sempre absoluto, para nunca pegar a cópia antiga que o Windows guarda no System32. Sem a DLL, `Separator::load` devolve `AnalysisError::Runtime` (teste `missing_runtime_is_a_runtime_error`). Na tela aparece o texto do app, "Falta um componente do app para separar a voz. Reinstale o Master Of Notes."; o detalhe vai só para o log (T-022-14).

## Separação (`Separator::vocals`)

Pré e pós-processamento iguais aos do spike (UVR MDX):
- STFT com n_fft 7680, hop 1024, janela de Hann periódica, centrada, com padding por reflexão;
- trechos de 255 hops, com sobreposição de n_fft/2 de cada lado, descartada;
- compensação de 1,021.

A entrada mono é usada nos dois canais, e a saída é a média dos dois canais.

| Teste (CI, sem modelo) | O que garante | |
|---|---|---|
| `stft_then_istft_returns_the_chunk_below_the_cut_off` | STFT → iSTFT devolve o trecho mantido (erro < 1e-3), abaixo do corte de 17,6 kHz do modelo | ✅ |
| `chunks_tile_the_song_without_gaps` | os trechos cobrem a música sem buraco nem sobra | ✅ |
| `unknown_model_is_refused` | modelo fora da lista não carrega | ✅ |
| `separator_and_errors_can_move_to_a_job_thread` | `Separator` e `AnalysisError` são `Send` | ✅ |

Com o modelo real (`#[ignore]`, `tests/real_model.rs`):

Duas rodadas. Nas duas havia compilações de outros agentes na mesma máquina; na 2ª, elas apareceram em 61% das amostras. O tempo depende da carga: o mesmo trabalho levou de 144 a 231 s.

| Material (240 s) | Separação, 1ª rodada | Separação, 2ª rodada | Transcrição | Voz ÷ mistura | Notas | Corretas / recall | Precisão | Cantor perfeito | |
|---|---|---|---|---|---|---|---|---|---|
| pop com voz-guia | 168 s | 193 s | 3,2–3,3 s | −3,1 dB | 297 | 292 / 77,2% | **98,3%** | **98,2** | ✅ |
| pop com melodia instrumental | 231 s | 160 s | 2,9–3,2 s | −55,8 dB | 0 | — | — | — | ✅ |
| pop karaokê | 144 s | 145 s | 2,7–3,0 s | −54,7 dB | 0 | — | — | — | ✅ |

- Com a CPU livre, o benchmark isolado dá 3,6 s por trecho × 42 trechos ≈ 150 s, o que bate com o karaokê (144–145 s).
- Os resultados de qualidade são idênticos nas duas rodadas (determinísticos).
- Pico de memória do processo: 1353 MiB ✅.

- **Cancelamento:** `cancel` é verificado entre trechos. No teste, o retorno veio 3 ms após o pedido feito entre dois trechos ✅. No pior caso, a espera é de um trecho inteiro, ~3,6 s nesta máquina ❓ (dedução).
- **Progresso:** um passo por trecho, de 0 a 1 (42 passos em 4 min).
- **Memória (T-012-07, QA M4):** o padding da música inteira virou um buffer de trecho reutilizável. Ficam duas cópias completas do áudio: a mistura do chamador e a voz devolvida. Teste `m4_peak_memory_one_song` (`SA_MINUTES`), pico do processo medido por fora ✅:

| Música | Antes | Depois | Saída (energia dos vocais) |
|---|---|---|---|
| 4 min | 1352 MiB | **1313 MiB** | idêntica (0,560207) |
| 10 min | 1535 MiB | **1435 MiB** | idêntica (1,416248) |

Crescimento: ~30 → ~20 MiB por minuto de música.

## Nível de voz (`voice_level_db`, `NO_VOICE_DB = −20 dB`)

| Material | Voz ÷ mistura | |
|---|---|---|
| pop com voz-guia | −3,1 dB | ✅ |
| pop com melodia instrumental | −55,8 dB | ✅ |
| pop karaokê | −54,7 dB | ✅ |
| Vídeo A do spike (voz real; HTDemucs e MDX) | −5,8 dB | ✅ (spike) |

- O limiar de −20 dB fica no meio do vão entre "com voz" (−3 a −6 dB) e "sem voz" (−37 a −56 dB), com folga de ~15 dB de cada lado.
- Uma voz que aparece em só 20% da música, a −5 dB nesse trecho, dá cerca de −12 dB no total e continua detectada ❓ (cálculo, não medido).
- No vídeo só instrumental, a transcrição também sai com 0 notas.

## Transcrição (`transcribe`)

`analyze_buffer` (o nosso YIN) + `segment_notes` (T-005-07), com um piso adaptado ao stem:
- a separação deixa um resíduo fraco onde ninguém canta;
- por isso, frames mais de 30 dB abaixo do p90 dos blocos de 10 ms do stem não contam como voz. É o piso do spike, e o padrão de −50 dBFS continua valendo.

Teste no CI: `transcribe_ignores_separation_residue_and_finds_the_notes` ✅.

Na voz-guia de 4 min, a transcrição leva ~3 s ✅.

O recall de 77% vem quase todo de notas repetidas na mesma altura que viram uma só, como no spike. Isso não afeta a pontuação: notas perdidas saem da conta, enquanto notas espúrias custariam caro.

## Alinhamento (`align_offset_ms`)

O croma ideal das notas (uma classe de altura por frame) é comparado com o croma da mistura:
- a mistura passa por uma STFT de 186 ms com hop de 10 ms, dobrada em 12 classes de 80 Hz a 5 kHz, sem a média e normalizada por frame, de modo que bateria e silêncio pesam 0;
- todos os deslocamentos de ±15 s são testados;
- antes de procurar o pico, a curva tem descontada a média móvel de ±500 ms, porque os acordes longos puxavam o pico;
- o pico é refinado por parábola.

**Por que não DTW.** O spike usou DTW para alinhar duas *gravações* cujo andamento podia diferir. Aqui a correção é um único offset constante. A busca exaustiva é o ótimo exato do mesmo casamento de croma sob essa restrição, e o formato do pico dá a confiança.

**Andamento diferente (T-012-07, QA M1):** se a referência está um pouco mais rápida ou mais lenta que o vídeo, não existe um offset único, e a busca escolhe um meio-termo. Por isso cada metade das notas é buscada de novo, a ±3 s do lag global. Se as metades divergem mais de 100 ms, a confiança fica em no máximo 0,3. A checagem só vale quando cada metade tem ≥ 3 s de notas, para não penalizar referências curtas.

Teste sintético de 120 s, MIDI deslocado −1,2 s:

| Andamento da referência | Proposta | Erro nas pontas | Confiança | |
|---|---|---|---|---|
| igual | +1196 ms | 4 ms | 0,93 | ✅ |
| +0,25% | +1057 ms | até 154 ms | **0,30** | ✅ |
| +0,5% | +915 ms | até 309 ms | **0,30** | ✅ |
| +1% | +230 ms | até 955 ms | **0,25** | ✅ |

**Confiança:** (pico − melhor rival a mais de 1 s) ÷ pico, com o limite acima quando as metades divergem. Abaixo de 0,5 (limiar de exibição da UI, definido no contracts.md §2.5), a proposta não é confiável.

| Áudio (4 min) | MIDI deslocado | Proposta | Erro | Confiança | Tempo (release) | |
|---|---|---|---|---|---|---|
| pop com voz-guia | −1200 ms | +1217 ms | 17 ms | 0,94 | 2,5 s | ✅ |
| pop com voz-guia | +1200 ms | −1183 ms | 17 ms | 0,94 | 2,6 s | ✅ |
| pop com voz-guia | −4321 ms | +4337 ms | 16 ms | 0,95 | 2,5 s | ✅ |
| pop com melodia instrumental | ±1200 / −4321 ms | | 5–6 ms | 0,95 | 2,7–3,0 s | ✅ |
| pop karaokê (sem melodia) | ±1200 / −4321 ms | errada (−7,7 a −13,2 s) | — | **0,00–0,02** | 2,4–2,9 s | ✅ |

Testes no CI, com uma música sintética de 40 s a 22,05 kHz:

| Caso | Erro | Confiança | |
|---|---|---|---|
| MIDI deslocado −1200 / +1200 / −1234 ms, com voz | ≤ 3 ms | 0,90 | ✅ (critério da SPEC: ±30 ms) |
| Só a voz | 3 ms | 0,90 | ✅ |
| Só acompanhamento | — | 0,07–0,35 | ✅ (abaixo de 0,5) |
| Ruído | — | 0,03 | ✅ |
| Áudio silencioso, sem notas | 0 | 0,00 | ✅ |

**Limite:**
- O alinhamento precisa da melodia audível na mistura, seja voz-guia ou instrumento.
- Num karaokê só com acompanhamento, a progressão de acordes se repete, então vários offsets servem. A resposta honesta é confiança ~0, e a UI deve dizer que não foi possível alinhar com segurança. Desde 2026-12-05, com confiança < 0,5 o `align_offset_ms` devolve offset 0 (manter o atual), porque o caso real do proprietário errou segundos: ver [evidence/offset-alignment.md](evidence/offset-alignment.md).
- Deslocamentos acima de ±15 s não são procurados.

## Voz real com acompanhamento (T-022-20)
**Pergunta:**
- (a) Quanto do acompanhamento a separação deixa passar e vira nota falsa no "Gerar automaticamente"?
- (b) A voz separada, e a voz guia gravada a partir dela, ficam no tempo do vídeo?

**Material** (Lei 19):
- **Vozes:** as quatro a cappellas CC reais (a1–a4), só locais e nunca no repositório.
- **Faixa:** tocadas em sequência, com 2 s de silêncio entre elas, dão 13,9 min, e cada voz foi nivelada a −20 dBFS.
- **Acompanhamento**, gerado no próprio teste (`crates/song-analysis/tests/real_voice.rs`): pad, baixo, bateria (bumbo, caixa, chimbal), um arpejo de piano em colcheias na região da voz (C4–C5) e uma melodia instrumental (synth com vibrato) em todo descanso da voz com mais de 1,5 s.

**Referência:** como a voz real não tem notas anotadas, ela é a transcrição da própria voz limpa (1178 notas).
- **Notas falsas:** notas da voz separada em que a voz limpa soa em menos de 20% da duração da nota.
- **"Cantor perfeito":** a própria voz limpa, pelo caminho do microfone, pontuada contra cada referência. Contra a transcrição dela mesma, faz 82,0, que é o teto deste material: ornamentos e notas de passagem que a transcrição segmenta de outro jeito.

### (a) Notas falsas
| Acompanhamento (13,9 min) | Voz ÷ mistura | Notas | Achadas / recall | Precisão | Notas falsas | Cantor perfeito |
|---|---|---|---|---|---|---|
| voz 3 dB acima | −1,6 dB | 1568 | 1127 / 95,7% | 71,9% | 382 (174 s) | 60,0 (limpa: 82,0) |
| voz 3 dB abaixo | −4,0 dB | 1576 | 1118 / 94,9% | 70,9% | 385 (177 s) | 59,8 |

Quase todas as notas falsas são as notas de 400 ms da melodia instrumental, na escala dela, nos descansos da voz. Para isolar a causa, rodei os primeiros 60 s de a1 com descansos de 0 a 1,5 s e de 42 a 46 s (teste `which_lead_the_separation_keeps`):

| Melodia instrumental nos descansos | Notas | Notas falsas | Resíduo nos descansos | Cantor perfeito |
|---|---|---|---|---|
| nenhuma | 111 | 0 | 40 dB abaixo da voz | 88,6 (limpa: 88,9) |
| sem vibrato | 111 | 0 | 40 dB abaixo | 88,7 |
| vibrato ±1% (±17 c, 5,5 Hz) | 113 | 1 (0,3 s) | 31 dB abaixo | 88,4 |
| vibrato ±2% (±34 c, 5,5 Hz) | 156 | 44 (18 s) | 8 dB abaixo | **55,6** |

**Conclusão (a):**
- **Acordes, baixo, bateria e piano:** a separação os tira por completo, e nenhuma nota falsa nasce deles.
- **O que passa:** um **instrumento solo com vibrato de voz** (±2%, como sax, violino ou synth lead). O modelo (UVR-MDX-NET Voc_FT, pesos de terceiros) o trata como voz.
- **Efeito:** num intro ou solo, as notas do instrumento entram na referência como se alguém cantasse, e quem canta perde essas notas.

**A causa está no modelo e não tem correção pelo app sem regressão:**
- **Filtro por altura ou vibrato no `transcribe`:** descartaria também a voz real, que tem o mesmo vibrato.
- **Outro modelo:** é decisão de produto (tamanho, licença, tempo).

O que existe hoje: a referência gerada nasce **experimental** e o guia manda revisá-la sobre o vídeo.

**Proposta 1, medida: descartar as notas longe da letra sincronizada.** Teste `speech/tests/lyric_lines_filter.rs`, na mesma mistura (voz 3 dB acima).
- **Linhas da letra:** são os segmentos que o reconhecedor (Whisper base) ouve na voz limpa, ou seja, só onde há palavras, como numa letra real (90 linhas).
- **Dois formatos aceitos pelo `lyrics.rs`:**
  - **legenda:** cada linha com o próprio fim;
  - **LRC:** a linha vai até a próxima, no máximo 10 s.
- **Regra:** manter a nota cujo meio esteja a até 0, 1 ou 2 s de alguma linha.

| Linhas | Margem | Tempo coberto | Falsas removidas | Reais removidas | Cantor perfeito (sem filtro: 60,0; teto: 82,0) |
|---|---|---|---|---|---|
| legenda | 0 s | 91% | 163 de 382 (43%) | 0 | 67,7 |
| legenda | 1 s | 91% | 135 (35%) | 0 | 66,2 |
| legenda | 2 s | 91% | 104 (27%) | 0 | 64,6 |
| LRC | 0 s | 78% | 196 (51%) | 131 (11%) | 66,5 |
| LRC | 1 s | 78% | 162 (42%) | 103 (8,7%) | 65,1 |
| LRC | 2 s | 78% | 122 (32%) | 81 (6,9%) | 63,6 |

- **Ganho parcial:** remove no máximo metade das notas falsas. As linhas cobrem boa parte dos descansos, porque um solo curto entre duas linhas fica dentro da linha anterior.
- **Custo real no formato LRC:** linhas longas cortadas em 10 s deixam voz de fora (14% da voz fica fora das linhas), e 7–11% das notas reais somem. Isso inclui vocalizes sem palavra.
- **Ressalva:** os segmentos do Whisper são mais grossos que uma LRC feita à mão. Com linhas por frase, o ganho e o custo mudariam, e não há letra cronometrada à mão para medir (❓).
- **Recomendação:** não implementar como está. Ganha pouco e pode apagar notas reais, que é pior que uma nota sobrando (a referência é revisada antes de valer).

**Proposta 2, para o A3 via coordenador: apagar as notas de um trecho na revisão.** Comportamento esperado:
- **Selecionar o trecho:** na tela de revisão da referência gerada (notas sobre o vídeo), a pessoa marca um trecho com início e fim, pelo tempo do vídeo ou arrastando sobre a faixa das notas.
- **"Apagar notas deste trecho":** remove as notas cujo meio cai no trecho. Antes de confirmar, mostra quantas notas serão apagadas.
- **Desfazer:** disponível até salvar.
- **Não mexe:** nas notas fora do trecho, no atraso das notas, na letra nem na voz guia.
- **Depois de salvar:** a referência continua `extracted` e experimental até ser validada, como hoje.
- **Sem notas:** se o trecho apagar todas, vale a mesma regra do mínimo de notas da geração (3).

**Proposta 3, aviso no guia:** texto enviado ao A5.

### (b) Sincronia
- **Voz separada × voz limpa:** atraso de **+0,00 ms em todas as janelas de 10 s**, nos dois níveis: 72 e 70 janelas válidas, correlação ≥ 0,5. A separação não desloca nem deriva.
- **Voz guia** (voz separada → `guide::encode`, AAC 96 kbps → decodificação do ffmpeg, que respeita a lista de edição como o WebView; seção (g) de performance.md):
  - **Teste:** `guide::tests::real_separated_voice_stays_in_sync`.
  - **Medido nos 13,9 min inteiros**, com janelas de 5 s a cada 30 s e correlação normalizada (±50 ms; grossa em médias de 10 amostras, exata a ±4 ms do pico grosso):
    - guia × voz limpa: **0,00 ms nas 22 janelas válidas**;
    - guia × voz separada antes do AAC: **0,00 ms nas 27 janelas**;
    - duração: +0,0 ms;
    - nos primeiros 4 min: idem.
  - **Ressalva da medição:** a primeira versão só refinava ±10 amostras em torno do pico grosso e deu ±3,5 ms, porque o pico decimado caía um período de altura ao lado. Com a busca exata alargada, tudo dá 0,00 ms.
  - **Meta da SPEC-020:** |erro| ≤ 30 ms e deriva ≤ 50 ms em 5 min. O teste faz essa conferência.

**Conclusão (b):** a voz separada e a voz guia gravada a partir dela ficam exatamente no tempo da voz do vídeo, sem deriva em 13,9 min. O único erro de sincronia continua sendo o início de um `<audio>` parado (~9 ms, seção (g) de performance.md).

**Reproduzir:** o módulo `real_voice.rs` traz os comandos.
- Para (a): `SA_MODEL`, `ORT_DYLIB_PATH` e `MON_ACAPELLA_DIR`.
- Para (b): com `SA_OUT`, o teste grava a voz limpa e a separada, que o teste do `guide.rs` lê, mais `MON_TOOLS_DIR` com o ffmpeg fixado.

## Como reproduzir

```sh
# CI (sem modelo nem DLL)
cargo test -p song-analysis

# Com o modelo real: baixe UVR-MDX-NET-Voc_FT.onnx da URL de known_models() (confira o SHA-256)
# e a onnxruntime.dll (script de src-tauri); gere o material com o gerador do spike
# (numpy; saída em f32 LE mono 44,1 kHz + pop_truth.json).
SA_MODEL=.../UVR-MDX-NET-Voc_FT.onnx SA_MATERIAL=.../material ORT_DYLIB_PATH=.../onnxruntime.dll \
  cargo test -p song-analysis --release --test real_model -- --ignored --nocapture --test-threads 1
```

- O teste de alinhamento (`r5_alignment_on_the_four_minute_song`) precisa só de `SA_MATERIAL`.
- Para o pico de memória, acompanhe `PeakWorkingSet64` do processo de teste.

## Não medido ⏳❓

- Voz real com verdade anotada: a mesma lacuna do spike, que precisa de anotação humana.
- Máquinas mais fracas que a de referência.
- O pior caso do cancelamento no meio de um trecho.
- Alinhamento em vídeo real.
