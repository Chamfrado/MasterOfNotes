# Modelo de reconhecimento de fala: medições e escolha (SPEC-019 R1, T-019-01)

Autor: Agente 2 · 2026-12-05 · protótipo `crates/speech` + `crates/speech/examples/spike.rs`.
Legenda (Lei 17): ✅ medido nesta máquina · ❓ estimado ou não verificado · ⏳ pendente.
Máquina: i5-11400H (6 núcleos / 12 threads), 32 GB, Windows 11. ONNX Runtime 1.31.1 (DLL oficial, `load-dynamic`), 3 threads intra-op, sem spinning, sem arena (mesma configuração do `Separator`).

## Situação

**Decisão provisória, aprovada pelo coordenador em 2026-12-05: whisper-base multilíngue com encoder quantizado + decoder fp32 ("base mix").** Ela atende à meta de tempo de R4 com folga e dá o mesmo acerto que o fp32 nos testes feitos até aqui. O pico ~330 MB maior que o do base quantizado (1,97 GB contra 1,64 GB com a separação) foi aceito em troca de ficar dentro dos 30 s. Está em `known_speech_models()`, com id `e627386c…8824` = SHA-256 das linhas `nome:sha256\n` dos 5 arquivos, ordenadas por nome.

⏳ **Falta a medição que decide de verdade:** o acerto de palavras em **voz cantada real** (pt e en), tanto limpa quanto separada pelo nosso `Separator`. Ela está bloqueada:
- o ccMixter recusa download por script (HTTP 403);
- não há acapella em pt com licença CC BY e letra publicada.

As opções foram levadas ao proprietário: baixar os arquivos en pelo navegador e gravar a própria voz para o pt. Se o base falhar ali (acerto < 80%), o small volta à mesa, mas ele não cabe na meta de tempo (veja a tabela de tempo).

## Material de teste

Nada disso entra no repositório (Lei 19). Tudo ficou em `C:/tmp/mon-speech/`.

- **JFK, 11 s:** "ask not what your country…", amostra de teste do próprio Whisper (`tests/jfk.flac`, domínio público, governo dos EUA). Usada como fala limpa e, repetida até 60 s/3 min, como "letra" conhecida.
- **Acompanhamento sintético, de autoria própria:** acordes C–G–Am–F, baixo, bumbo e chimbal, 100 bpm, 60 s.
- **Melodia sintética, de autoria própria:** passeio aleatório em dó maior, notas de 0,3–0,9 s.
- **"La"/"a" sintéticos:** fonte harmônica com formantes de /a/ (800/1150/2900 Hz) e /l/ (360/1300/2700 Hz), vibrato de 5,5 Hz, seguindo as notas que o nosso YIN extrai da melodia.

## Protótipo (o que foi validado) ✅

- **Log-mel de 80 bandas:**
  - o banco de filtros bate com o `mel_filters.npz` do Whisper (17 pontos e a soma, 1e-6);
  - o log-mel bate com uma referência independente em Python (DFT explícita, mesmo pipeline do `whisper/audio.py`) com erro ≤ 2e-4. A SPEC pede 1e-3.
- **Reamostrador `Resampler16k`:**
  - sinc janelado (Blackman) polifásico e com estado: qualquer divisão em blocos dá as mesmas amostras;
  - senoide de 1 kHz em 44,1/48 kHz sai com nível ±1%;
  - 10 kHz não dobra para 6 kHz (< −60 dB);
  - custo: 0,2–0,6 s por 3 min.
- **Decodificação:**
  - BPE de bytes;
  - greedy com as regras de timestamp da OpenAI e idioma forçado ou detectado;
  - janelas de 30 s com avanço pelo último timestamp;
  - **nenhum prompt**: a letra esperada nunca entra.
- **JFK (fala limpa):** as 4 variantes transcrevem com 100% de acerto (22/22 palavras).

## Candidatos

Export ONNX do onnx-community (Transformers.js), encoder + decoder "merged" com cache KV. URLs fixadas no commit:
- base: `https://huggingface.co/onnx-community/whisper-base/resolve/27a07b4b52b3a4c5886134bb4320e93e1a4bbc7c/<arquivo>`
- small: `https://huggingface.co/onnx-community/whisper-small/resolve/36050c46d777d46dc4b5f43f6d90574fc38f8732/<arquivo>`

**Licença:** pesos OpenAI Whisper, MIT ([repositório oficial](https://github.com/openai/whisper/blob/main/LICENSE)). O card do onnx-community/whisper-base declara apache-2.0; o do whisper-small não declara licença.

| Arquivo | Bytes | SHA-256 |
|---|---|---|
| base `onnx/encoder_model.onnx` | 82 468 078 | `a9f3b752833b49e880dec91ee5b6d936112be7c3ea07c221024ba493439f46fe` |
| base `onnx/encoder_model_quantized.onnx` | 23 201 314 | `5862993336bf33acd23736071aae2b32261d3b1b2f37780194460d4ef974dd46` |
| base `onnx/decoder_model_merged.onnx` | 208 521 528 | `514903744bb1b45803ec571af99b31110491c6f77b0a154825866995fb124b73` |
| base `onnx/decoder_model_merged_quantized.onnx` | 53 693 315 | `fa3ef9902734ce5ae6f9ef2bdb2ba9a6c4b5785b09f4f420ce036573dc9d090b` |
| base `config.json` | 2 243 | `f4d0608f7d918166da7edb3e188de5ef1bfe70d9802e785d271fd88111e9cf4b` |
| base `generation_config.json` | 3 832 | `61070cf8de25b1e9256e8e102ded49d8d24a8369ed36ef84fdf21549e68125a0` |
| base `vocab.json` | 1 036 584 | `50d6a919f0a0601d56a04eb583c780d18553aa388254ba3158eb6a00f13e2c1a` |
| small `onnx/encoder_model.onnx` | 352 825 870 | `b37cd6625dc36f9178ec7539a1876b9680ea26a910097e092be39dc766320c7b` |
| small `onnx/encoder_model_quantized.onnx` | 92 326 160 | `a43a83f3c5361cd591cfa7c36f14b43cf7cb22f47a415cc14a8d557be800fa92` |
| small `onnx/decoder_model_merged.onnx` | 615 324 301 | `6ed5e35feaba79ad2e89b368ddc7b4ddaa3c00b4c37a664375d3428a76fecc6a` |
| small `onnx/decoder_model_merged_quantized.onnx` | 156 750 845 | `ec07c3cbb64172c39791e26ee870a65ac22b458c36722bfe2776b3dbf741e0c9` |
| small `config.json` | 2 227 | `457854d452f17661e197d74aee12b8e74fb75ba30ebfaa7426d0d61ea1e08a18` |
| small `generation_config.json` | 3 893 | `f538b28220c6a6d6f1af1458d4141cacb4ef4963df3de98a19490440c412ddf0` |
| small `vocab.json` | 1 036 584 | `50d6a919f0a0601d56a04eb583c780d18553aa388254ba3158eb6a00f13e2c1a` |

O SHA-256 dos `.onnx` foi conferido contra o `oid` LFS que a API do Hugging Face informa ✅.

## Tempo e memória

Entrada: 3 min de fala densa (JFK em laço, ~430–600 tokens). A meta de R4 é **4 min em ≤ 30 s com a fila preparando**. A coluna "4 min" é extrapolação linear (× 4/3) ❓. "Com separação" = o `Separator` rodando sem parar em outra thread do mesmo processo, também com 3 threads (o cenário da fila preparando).

Variantes base, máquina com ~1,8 núcleo ocupado por outros processos; duas rodadas, diferença ≤ 3% ✅:

| Variante | Download | 3 min sozinho | 3 min com separação | 4 min com separação ❓ | ms/token (sozinho / com sep.) | Pico sozinho | Pico com separação |
|---|---|---|---|---|---|---|---|
| base fp32 | 291 MB | 17,8–18,3 s | 21,8–22,1 s | ~29,5 s (no limite) | 16 / 20 | 859 MB | 2 085 MB |
| base quantizado | 77 MB | 24,6–24,7 s | 32,5–32,7 s | **~43 s (não passa)** | 42 / 57 | 405 MB | 1 643 MB |
| **base mix** (encoder q + decoder fp32) | **232 MB** | **13,3–13,7 s** | **16,4–16,6 s** | **~22 s** | 16 / 20 | 804 MB | 1 966 MB |

Variantes small, máquina ocupada por builds de outros agentes (uma rodada, números só indicativos) ❓:

| Variante | Download | 3 min sozinho | 3 min com separação | Pico sozinho | Pico com separação |
|---|---|---|---|---|---|
| small fp32 | 968 MB | 49,4 s | 63,9 s | 1 747 MB | 2 973 MB |
| small quantizado | 249 MB | 56,8 s | 75,9 s | 749 MB | 1 984 MB |

Leitura:
- O **decoder quantizado (int8 dinâmico) é 2,7× mais lento por token** que o fp32. O passo do decoder é de um token, e a quantização/desquantização domina.
- No encoder, o quantizado é ~25% mais rápido.
- O small não cabe na meta de tempo em nenhuma variante.
- O pico "com separação" é quase todo do `Separator` (~1,2 GB sozinho).

## Anti-trapaça (sintético) ✅

60 s por caso, idioma forçado, todas as variantes. "Gates" = filtros da OpenAI: janela descartada se `no_speech_prob > 0,6` e `avg_logprob < −1`, ou se a razão de compressão do texto passa de 2,4.

| Caso | Resultado |
|---|---|
| "la" sintético na melodia, pt/en | O texto bruto vem em laços ("Lá lá lá…", "La, la…", "Má Má…", razão de compressão 9–28) ou em frases inventadas com `no_speech` ≈ 0,8 ("Ainda é a minha alma", "music"). Depois dos gates, nada sobra nas variantes fp32, small q e mix. O base quantizado deixou passar "Lá, lá, lá, lá, lá, lá" (6 palavras) numa janela. |
| "a" sintético na melodia, pt | Frases inventadas ("Apenas de ser a sua alma", "Oooo…"), todas descartadas pelos gates. Mesmo sem os gates, o texto não coincide com uma letra real. |
| Só o acompanhamento, passado pela separação | Nada transcrito, nas 4 variantes. |
| Controle: fala a 0 dB sobre o acompanhamento, passada pela separação | Acerto bruto de 95,8–97,5% nas 4 variantes. A separação não atrapalha. |
| **Resíduo de voz a −20 dB do acompanhamento, sem separação** | Acerto bruto: base fp32 70%, small fp32 92%, small q 90%, base mix 28%, base q 18%. |
| **Resíduo a −20 e −30 dB, passado pela separação** | **Acerto bruto de 94–100% em todas as variantes.** |

⚠️ O resíduo é o achado mais importante: **o reconhecedor não distingue a voz do cantor de uma voz-guia vazando na caixa.** Com separação, até −30 dB a letra é lida quase inteira. A defesa contra "ficar calado com a voz-guia tocando" precisa vir de fora do reconhecedor:
- o "voz ativa ≥ 0,3" da SPEC-018 R8;
- o nível do microfone acima do vazamento estimado;
- não separar o áudio do microfone antes do reconhecimento.

O teste real do coordenador (T-018-15) precisa cobrir esse caso.

## Outros achados

- **O gate de compressão da OpenAI (2,4) derruba refrões legítimos.** Em 3 min de JFK em laço, 8 de 9 janelas tiveram razão de compressão de 2,52 e foram descartadas, embora o texto estivesse certo. Uma letra de karaokê repete o refrão da mesma forma.
- **Gates adotados na T-019-02** ✅ (aprovados pelo coordenador):
  - **Janela:** razão de compressão > 4. Os laços medidos ficaram entre 9 e 32; refrões e JFK, em 2,52.
  - **Segmento:** descartado se uma unidade de 1–4 palavras se repete 5 vezes seguidas. Isso pega "Lá, lá, lá, lá, lá, lá", que tem razão 1,71 e passava no base quantizado.
  - **Com o modelo real (base mix):**
    - 3 min de JFK em laço: as 9 janelas são mantidas, acerto 100% (358/358);
    - "la"/"a" sintéticos em pt/en: 0 segmentos, também no base quantizado.
  - **Testes unitários com os textos medidos:** `choruses_and_repeated_lines_pass_the_repetition_gates` e `decoder_loops_on_la_and_vowels_are_dropped`.
  - **Limite conhecido:** 4 repetições passam de propósito ("I love you" ×4 é letra). A alucinação "and with you" ×4 do base quantizado sobre a voz-guia vazando passa, mas esse caso é barrado pelo teste de vazamento: o modo letra só vale com ele aprovado (decisão do coordenador).
- **O gate de `no_speech`** pegou todas as frases inventadas sobre "a"/"la" e não derrubou nenhuma janela de fala real.
- **A detecção de idioma** precisa de voz na primeira janela. Para letra, o idioma vem da letra esperada (pt/en) e é passado forçado; a detecção só vale como reserva.

## Recomendação

1. **Modelo:** whisper-base multilíngue, **encoder `encoder_model_quantized.onnx` + decoder `decoder_model_merged.onnx`**, mais `config.json`, `generation_config.json` e `vocab.json`. Download de 232 MB.
   - Tempo: ~22 s para 4 min com a fila preparando.
   - Pico: ~0,8 GB sozinho, ~2,0 GB com a separação no mesmo processo.
   - O base todo quantizado gasta 360 MB a menos de pico, mas não passa da meta de tempo (~43 s).
2. **Sessões:** as mesmas do `Separator` (3 threads, sem spinning, sem arena).
3. **Confirmar com voz cantada** ⏳. Critério: acerto ≥ 80% em acapella real (SPEC-018). Se o base não chegar lá, a alternativa é o small, e aí a meta de tempo de R4 precisa ser revista.
