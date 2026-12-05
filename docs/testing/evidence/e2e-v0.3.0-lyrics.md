# E2E real — pontuação pela letra (v0.3.0, T-018-15 parte 1)

- **Data:** 2026-12-05 · **Executado por:** coordenador (Agente 0).
- **Código:** `main` @ 634b751.
- **Build:** `tauri build --debug --no-bundle` com o identificador isolado `com.masterofnotes.e2etest` (overlay de configuração); ONNX Runtime 1.31.1 com o SHA fixado (`cb2fa518…`).
- **Como foi conduzido:** o app real, via CDP (porta 9333), com IPC por `window.__TAURI_INTERNALS__.invoke`. O áudio do "Gerar da voz" segue o mesmo caminho da UI: URL de asset → `decodeAudioData` → mono 44,1 kHz → upload raw.
- **Conteúdo:** um filme de animação CC BY 3.0, com diálogos e uma canção cantada nos créditos. Foi baixado pelo app (job do YouTube) e, para o teste da biblioteca, recortado em 60 s da canção. Nada foi commitado, e as letras reconhecidas não estão aqui (Lei 19).
- **Cuidados:**
  - o processo foi encerrado só pelo PID próprio;
  - o servidor da rede local não foi ligado (sem prompt do Firewall);
  - nenhum UAC;
  - os dados `com.masterofnotes.e2etest` foram apagados no fim.

## Resultados

| # | Cenário | Resultado | Evidência |
|---|---|---|---|
| 1 | Instalar o modelo de fala (download real) | ✅ | Sem aceite → `terms_not_accepted`. Com aceite: 232.765.501 bytes em 29,5 s, 236 mensagens de progresso. `get_speech_model_status.installed.id = e627386c…8824`. Os 5 arquivos em `models/speech/<id>/` têm SHA-256 iguais aos de `speech::known_speech_models()` (encoder `58629933…`, decoder `51490374…`, config `f4d0608f…`, generation_config `61070cf8…`, vocab `50d6a919…`), sem sobra de staging. |
| 2 | LRCLIB: aceite e o que sai do PC | ✅ | `lyricsOnline = false` → `lyrics_online_off` ("Ative \"Buscar letras na internet\" em Ajustes…"). Com o aceite ligado, título e artista inventados → `null` em 527 ms, sem erro, e a letra ativa não mudou. No código, a consulta leva só `track_name`, `artist_name` e `duration` (`lyrics.rs:1079-1091`, `url::Url::parse_with_params`) pelo `http_client` com User-Agent `MasterOfNotes/<versão>` (`tools.rs:265`); timeout de 15 s e corpo ≤ 512 KB (`lyrics.rs:1017-1052`). |
| 3a | Letra pela voz no job do YouTube (T-018-16) | ✅ | Aceite do LRCLIB desligado. Etapas do job: download → separação (~14 min, build debug) → remux → **lyrics** (1 min 45 s para ~15 min de áudio) → `ready`. `song_lyrics`: `source auto`, `experimental`, idioma detectado `en`, ativa, revisão 1, `source_ref` "Reconhecida da voz", 71 linhas (58 s a 879 s). Os diálogos e a canção dos créditos saíram legíveis e batem com o que é falado e cantado. Referência gerada: `extracted`, 465 notas. |
| 3b | "Gerar da voz" na biblioteca (`upload_song_audio` + `generate_lyrics`) | ✅ | Clipe de 60 s da canção (webm na pasta da biblioteca, rescan). Etapas `separating` → `recognizing` → `saving`. `SongLyrics`: `auto`, `experimental`, `en`, ativa, 8 linhas. As linhas seguem os versos cantados. 63,7 s no build debug, puxado pela separação. |
| 3c | "Gerar da voz" numa música do YouTube já preparada | ❌ achado | Retorna `null` (sem voz), porque o arquivo da biblioteca já tem o áudio **instrumental** (remux da SPEC-016). Mesmo assim, o botão aparece para músicas do YouTube (`LyricsSection.tsx:203`). Veja o achado A2. |
| 4a | Modo letra sem o teste de vazamento | ✅ | `lyricsScoring = combined`, com letra ativa e modelo instalado. `start_performance` → `lyricsMode off`, `lyricsReason` "Faça o teste de vazamento (Ajustes) para pontuar pela letra.". |
| 4b | Teste de vazamento + execução no modo letra | ⏳ | O teste de vazamento reprovou duas vezes (`guideScore` 0,15 e 0,09; limite de 0,05). O microfone captava música tocando no ambiente: o app instalado do proprietário estava tocando e cantando na mesma hora (log dele, 13:31–13:32). Conforme a regra, o teste não foi forçado. Por isso a análise do fim da música ("Analisando a letra…"), o cartão da letra e a linha em `performances` **não** foram exercitados no app real. Ficam para uma rodada com o ambiente em silêncio ou com fones. O caminho do reconhecedor real foi exercitado em 3a/3b. |
| 5 | Privacidade: nenhum arquivo de áudio criado | ✅ (parcial) | As listagens completas dos dados do app antes e depois do cenário 4 só diferem no log e no `masterofnotes.db-wal`. Ao fim de todos os cenários, os dados do app têm só `masterofnotes.db{,-shm,-wal}`, o log, `models/` e `tools/`. Nenhum wav/mp3/f32/pcm/bin/ogg/flac/m4a/webm. Como o 4b não rodou, o buffer de 16 kHz da execução não foi verificado neste teste (já é coberto pelo teste `live.rs` "nenhum arquivo além do t.db"). |

Os dados do proprietário (`com.masterofnotes.app` / `.karaoke`) têm o mesmo conjunto de 725 arquivos antes e depois. As diferenças em tamanho e data (log, `db-wal` e cache do WebView de `.karaoke`) vêm do uso do próprio proprietário no período, registrado no log dele, e não deste teste: o identificador isolado usa outras pastas.

## Achados

| ID | Severidade | Achado | Onde |
|---|---|---|---|
| A1 | MÉDIO | **Laços de palavra única entre segmentos.** Sobre música ou gritos, o reconhecedor emite muitos segmentos seguidos de uma palavra só, idênticos e a cada ~2 s (ex.: 16 linhas iguais em ~30 s e 14 linhas iguais em ~28 s). O gate de repetição age **dentro** de um segmento ("unidade de 1–4 palavras repetida 5×"), não entre segmentos. Resultado: linhas-lixo na letra automática, que o usuário tem que editar. Também podem gerar palavras "esperadas" que ninguém canta. Sugestão: aplicar o mesmo laço de n-grama sobre a sequência de segmentos (ou fundir segmentos consecutivos idênticos) antes de virar linhas. | `crates/speech/src/whisper.rs` (gate de repetição), `apps/desktop/src-tauri/src/lyrics.rs` (`recognize_and_store`: segmentos → linhas) |
| A2 | BAIXO | **"Gerar da voz" em música do YouTube preparada sempre dá "sem voz",** porque o arquivo é o instrumental. Para essas músicas, a letra pela voz já é gerada no job. Sugestão: esconder o botão quando `song.sourceUrl` existir (ou explicar), e ajustar a frase do cap. 17 do guia. | `apps/desktop/src/screens/LyricsSection.tsx:203` |
| A3 | INFO | O canal de progresso do `generate_lyrics` termina com a mensagem de fim do Channel. A UI real usa `Channel` do `@tauri-apps/api` e não a vê. Não é defeito. | — |

## Pendente
- **4b, decisão do proprietário (2026-12-05): não refazer.** Sem fones, a música tocando no ambiente reprova o teste de vazamento, e o proprietário dispensou o teste com fones. O fim da música no modo letra fica coberto por:
  - `perf_lyrics_end_of_song`: o caminho real do `live.rs`, com o reconhecedor real e a preempção (T-019-04);
  - os testes de `live.rs` sobre o buffer só em memória;
  - o E2E com o fake (`lyrics.e2e`, 8/8).

  O cartão no WebView real e a linha em `performances` vão ser conferidos no uso real da v0.3.0.
- **4b em ambiente silencioso (se for refeito):** teste de vazamento aprovado → execução no modo letra → "Analisando a letra…" → cartão da letra (com o cantor calado, a razão deve ficar perto de 0) → `performances.lyrics_mode`/`metrics_json.transcript` → listagem de privacidade.
- **Acerto com voz cantada real** (acapellas CC e gravações do proprietário): T-019-01/T-018-15.
