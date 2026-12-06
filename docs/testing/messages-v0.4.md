# Auditoria das mensagens de erro e aviso — v0.4.0

T-022-12 (SPEC-022), Agente 5, 2026-12-06, sobre `main @ 02804e8`. Só leitura de código.

Cada mensagem que o usuário pode ver foi conferida em três pontos:
1. **Diz o que aconteceu** em linguagem de usuário, sem termo técnico.
2. **Diz o que fazer**, ou oferece o botão que resolve.
3. **Usa a mesma palavra para a mesma coisa**, igual ao guia e ao [glossário](../user/14-glossario.md).

Os achados estão separados por dono (contracts §1). Os textos do Rust o coordenador distribui; os da UI vão para o T-022-05 (Agente 3).

## Método e evidência (Lei 17)

- ✅ **Levantamento automático**, com dois scripts ad hoc que não ficam no repositório:
  - **Rust:** todo literal em pt-BR fora de `#[cfg(test)]` em `apps/desktop/src-tauri/src` e `crates/`. Resultado: **288 textos**, mais as mensagens de várias linhas de `AppError::new(` conferidas à mão.
  - **UI:** toasts, `new Error`, `ErrorState`, alertas, avisos, constantes e motivos em `apps/desktop/src` (sem `*.test.*`). Resultado: **130 ocorrências**, somadas às telas lidas nas revisões de UX e acessibilidade.
- ✅ **Caminhos de passagem.** Rastreei por onde um erro técnico chega à tela:
  - `errorMessage()` (`ui.tsx:21`) mostra qualquer `message`;
  - `analysis_err` (`analysis.rs:174`) e `performance.rs:305/330` repassam o `to_string()` dos crates;
  - `From<io::Error>` (`error.rs:47`) e os `format!("…{e}")` também repassam o texto cru.
  - Os erros do reconhecimento de fala, ao contrário, **só vão para o log** (`live.rs:826`): estão certos.
- ❓ **Não exercido:** nenhuma mensagem foi disparada em execução. O texto exato dos erros do sistema (Windows), do ONNX Runtime e do cpal, mostrados como exemplo, é o típico desses componentes, não um texto capturado aqui.

## Resumo

**P1, no caminho principal (cantar, preparar, YouTube):**
- **Quatro passagens deixam texto técnico cru chegar à tela:**
  - a falha do modelo de separação (ONNX, caminhos de arquivo) em *Gerar automaticamente*, no preparo do YouTube e na voz guia;
  - a falha do microfone durante a música;
  - erros de arquivo com "(os error 5)";
  - erros do `play()` do vídeo, em inglês.
- **Duas mensagens mandam para o lugar errado:**
  - o teste de vazamento está na tela **Microfone**, não em "Ajustes" (`live.rs:102`);
  - o cartão se chama **Pontuação da letra**, mas o Rust diz "Ajustes → Pontuação pela letra" (`analysis.rs:519`).
- **A mesma coisa tem nomes diferentes:**
  - uma vez cantada aparece como "apresentação", "partida" ou "esta vez";
  - "métricas de treino" no Rust é "Métricas exploratórias" na tela;
  - "sonda de latência" no Rust é "Medir latência" na tela.

**P2:** mensagens corretas sem o "o que fazer". **P3:** mensagens raras ou internas.

## Vocabulário: decisões propostas

Valem para o Rust, a UI e o guia. O guia e o glossário eu ajusto depois da decisão (⏳).

| Coisa | Hoje | Proposta | Onde muda |
|---|---|---|---|
| Uma vez cantada | "apresentação" (Rust: 12 vezes; guia: 38), "partida" (UI: "A partida foi interrompida", "transforma esta partida em treino", "partidas com este microfone…"; guia: 61, misturado), "esta vez"/"a vez" | **apresentação** para uma vez cantada; **partida** só para Festa, Duelo e Desafio (como em "Nova partida", "Voltar para a partida"). Na fala curta do player, "esta vez é treino" continua. | UI (A3): `Player.tsx:185`, `Player.tsx:661`, `LeakTest.tsx:132`, `Mic.tsx:117`. Guia e glossário: A5. |
| Métricas sem referência | "métricas de treino" (`live.rs:516`), "Métricas exploratórias" (`Result.tsx`) | **medidas do treino**, o mesmo nome nos dois lugares (UX-14) | A4 (`live.rs:516`), A3 (`Result.tsx`) |
| Medir a latência | "sonda de latência" (`live.rs:463/468/491/648`) | **medição da latência**, como o botão "Medir latência" | A4 |
| Pontuação com letra | Cartão "Pontuação da letra" (`Settings.tsx`); Rust e guia: "Pontuação pela letra" | **Pontuação pela letra** em todo lugar. A mudança é só no título do cartão. | A3 |
| Deslocamento das notas | "offset" ("Ajuste o offset…", "Offset salvo", "Salve o offset…") | **atraso das notas** (UX-05). "Offset" fica no glossário como sinônimo. | A3 |
| Arquivo de referência | "importe um MIDI" | **importe um arquivo (MIDI ou UltraStar)**, e **Gerar automaticamente** antes (UX-04) | A2 (`analysis.rs:36/43`), A3 |

## Achados por dono

Colunas:
- **Pr.**: prioridade.
- **Falha**: 1 = termo técnico ou texto cru; 2 = sem saída; 3 = vocabulário ou lugar errado.

### Agente 1 (src-tauri: `error.rs`, `mic.rs`, `reference.rs`, `jobs.rs`, `tools.rs`, `youtube.rs`, `lyrics.rs`, `db.rs`, `lib.rs`, `commands.rs`, `settings.rs`)

| ID | Pr. | Mensagem hoje | Arquivo:linha | Falha | Texto sugerido |
|---|---|---|---|---|---|
| MSG-01 | P1 | "Erro de leitura/gravação de arquivo: {e}". Mostra o texto do Windows, ex. "Acesso negado. (os error 5)". | `error.rs:47` | 1, 2 | Por tipo de erro, mantendo o `{e}` no log:<br>• `PermissionDenied`: "O Windows não deixou o app usar um arquivo. Feche outros programas que possam estar com ele aberto e tente de novo."<br>• `StorageFull`: "O disco está cheio. Libere espaço e tente de novo."<br>• `NotFound`: "Um arquivo do app sumiu. Tente de novo."<br>• outros: "Não foi possível ler ou gravar um arquivo. Tente de novo." |
| MSG-02 | P1 | "Problema com o microfone: {e}. Verifique se ele está conectado e liberado…". O `{e}` vem do cpal, em inglês. | `mic.rs:46` | 1 | Por tipo de `AudioError`:<br>• não encontrado: "O microfone escolhido não foi encontrado. Conecte-o ou escolha outro na tela Microfone."<br>• outros: "O microfone parou de responder. Confira o cabo e se o Windows libera o microfone para apps (Configurações → Privacidade → Microfone)." |
| MSG-03 | P1 | "Pasta de dados indisponível: {e}" (7 cópias) e "Pasta de dados do aplicativo indisponível: {e}" | `lib.rs:74`, `jobs.rs:477`, `lyrics.rs:1473`, `speech_model.rs:50`, `tools.rs:114` (+ A2: `analysis.rs:206`, `guide.rs:63/449`) | 1, 2 | Uma função comum: "Não foi possível usar a pasta de dados do app. Confira se há espaço no disco e tente de novo." O `{e}` vai para o log. |
| MSG-04 | P2 | "Referência inválida: {e}." O `{e}` são os textos do `scoring-engine`, em minúscula e técnicos: "nota nº 3: altura MIDI 130 fora da faixa 24–108", "MIDI com timecode SMPTE", "quebra de linha sem a batida (modo RELATIVE)". | `reference.rs:72` | 1, 2 | "Este arquivo não pôde ser usado como referência ({e}). Tente outro arquivo ou use Gerar automaticamente." O detalhe fica entre parênteses para quem entende, e a saída vem no fim. |
| MSG-05 | P2 | "Instale o modelo de separação em Ajustes para preparar a referência." | `jobs.rs:455` | 3 | "…em Ajustes → Referência automática…", como nas outras cinco mensagens iguais. |
| MSG-06 | P2 | "O caminho das ferramentas tem caracteres inválidos." | `youtube.rs:456` | 1, 2 | "Não foi possível usar as ferramentas do YouTube. Remova e instale de novo em Ajustes → YouTube." |
| MSG-07 | P2 | "Este vídeo não pôde ser baixado (o YouTube não entregou o arquivo completo)." | `youtube.rs:441` | 2 | Acrescentar "Tente de novo." |
| MSG-08 | P3 | "O download veio corrompido (a verificação SHA-256 falhou). Nada foi instalado. Tente de novo." | `tools.rs:171` | 1 | "O download veio com defeito e foi descartado. Nada foi instalado. Tente de novo." |
| MSG-09 | P3 | "A atualização do banco para a versão {version} encontrou {violations} referência(s) inconsistente(s)…" Aqui "referência" é chave estrangeira, e se confunde com a referência melódica. | `db.rs:83` | 3 | "A atualização dos dados do app encontrou {n} registro(s) inconsistente(s) e foi desfeita. Nada foi alterado. Volte para a versão anterior do app." |
| MSG-10 | P3 | "Erro ao acessar o banco de dados local.", "Dado interno corrompido.", "Falha interna ao processar a biblioteca." | `error.rs:40/54`, `commands.rs:149` | 2 | Acrescentar a saída: "Feche e abra o app de novo. Se continuar, veja Solução de problemas no guia." |
| MSG-11 | P3 | "Resposta inesperada do LRCLIB.", "A resposta do LRCLIB é grande demais.", "Endereço do LRCLIB inválido." | `lyrics.rs:1173/1178/1185` | 2 | Acrescentar "Tente de novo mais tarde." |

### Agente 2 (`analysis.rs`, `guide.rs`, `prepare.rs`, crates `song-analysis`, `audio-engine`, `scoring-engine` base, `speech`)

| ID | Pr. | Mensagem hoje | Arquivo:linha | Falha | Texto sugerido |
|---|---|---|---|---|---|
| MSG-20 | P1 | `analysis_err` repassa o `AnalysisError` cru: "Falha no modelo de separação: erro ao separar a voz (<texto do ONNX Runtime>).", "…: o componente ONNX Runtime não foi encontrado (C:\…). Reinstale…", "…: não foi possível abrir o modelo (…)", "…: o modelo devolveu um formato inesperado." Aparece em *Gerar automaticamente*, no preparo do YouTube e na voz guia. | `analysis.rs:174`, `song-analysis/src/lib.rs:80`, `separate.rs:61/129/135/155` | 1 | Mapear por variante, com o detalhe no log:<br>• runtime ausente: "Falta um componente do app para separar a voz. Reinstale o Master Of Notes."<br>• modelo não abre ou formato inesperado: "O modelo de separação não funcionou. Remova e instale de novo em Ajustes → Referência automática."<br>• outros: "Não foi possível separar a voz desta música. Tente de novo." |
| MSG-21 | P1 | "Áudio inválido." (3×) e "Áudio inválido: os canais têm tamanhos diferentes." | `analysis.rs:182/197/399`, `prepare.rs:79` | 1, 2 | "Não foi possível ler o áudio deste vídeo. Tente de novo; se continuar, converta o vídeo para MP4 (H.264 e AAC)." |
| MSG-22 | P1 | "Carregue o áudio da música antes de preparar a voz guia." O usuário não tem como "carregar áudio": é o token interno. | `guide.rs:515` | 1, 2 | "Não foi possível ler o áudio desta música. Tente de novo." (igual à `analysis.rs:128`) |
| MSG-23 | P2 | "Não encontramos uma voz clara neste vídeo… Use Gravar cantando ou importe um MIDI." e "Quase nenhuma nota… importe um MIDI." | `analysis.rs:36/43` | 3 | "…Use Gravar cantando ou importe um arquivo (MIDI ou UltraStar)." |
| MSG-24 | P2 | "Espere a música com pontuação pela letra terminar para preparar a voz guia." | `guide.rs:410` | 3 | "Espere a análise da letra terminar e prepare a voz guia em seguida." |
| MSG-25 | P3 | "A música não tem voz para guardar." (outra forma da `guide.rs:355`) | `guide.rs:145` | 3 | Usar o mesmo texto da `guide.rs:355`. |
| MSG-26 | P3 | Os textos dos crates em minúscula e técnicos ("microfone não encontrado", "erro no dispositivo de áudio: {0}", "token fora do alfabeto de bytes", "o encoder não devolveu last_hidden_state"). Hoje só chegam à tela pela MSG-02, MSG-20 e MSG-30. | `audio-engine/src/lib.rs:33`, `capture.rs:246/265`, `speech/src/*` | 1 | Nada a mudar nos crates, desde que a borda (MSG-02, MSG-20, MSG-30) traduza. Os do `speech` já ficam só no log. |

### Agente 4 (`live.rs`, `performance.rs`, `queue.rs`, `lan.rs`, `sessions.rs`, `scoring-engine` ultrastar/lyrics)

| ID | Pr. | Mensagem hoje | Arquivo:linha | Falha | Texto sugerido |
|---|---|---|---|---|---|
| MSG-30 | P1 | Falha do microfone durante a música: `AppError::new("mic_unavailable" \| "mic_error", e.to_string())`. Na tela, aparece como "A partida foi interrompida. microfone não encontrado" (em minúscula, sem saída) ou com o texto do cpal em inglês. | `performance.rs:305/330` | 1, 2 | Usar a mesma tradução da MSG-02 (`mic::audio_err`, depois de corrigida). |
| MSG-31 | P1 | "Faça o teste de vazamento (Ajustes) para pontuar pela letra." O teste fica na tela **Microfone**. | `live.rs:102` | 3 | "Faça o teste de vazamento na tela Microfone para pontuar pela letra." |
| MSG-32 | P1 | "Faça o teste de vazamento do microfone (ou use fones) para pontuar no ranking." "(ou use fones)" sugere que usar fones basta, mas o teste continua obrigatório. | `live.rs:501` | 2, 3 | "Para valer ranking, faça o teste de vazamento na tela Microfone. Com fones de ouvido ele passa fácil." |
| MSG-33 | P2 | "Esta música não tem referência melódica: não há pontuação, só métricas de treino." | `live.rs:516` | 3 | "…não há nota, só as medidas do treino. Prepare a referência para pontuar." (o botão do Resultado já leva lá) |
| MSG-34 | P2 | "A sonda de latência não produziu resultado." e "O teste de vazamento não produziu resultado." | `live.rs:648/678` | 1, 2 | "A medição da latência não deu resultado. Tente de novo, com palmas secas junto com os cliques." / "O teste de vazamento não deu resultado. Tente de novo em silêncio." |
| MSG-35 | P2 | "A outra tela está usando o microfone." | `live.rs:254` | 2 | "A tela da TV está usando o microfone. Espere a música de lá acabar." (ou "Este computador…", conforme o lado) |
| MSG-36 | P3 | Guardas internas que não deveriam aparecer: "A sonda de latência roda sozinha: sem teste de vazamento, rodada ou participante.", "A gravação da referência roda sozinha…", "O teste de vazamento não pertence a uma rodada…" | `live.rs:450/463/468/480` | 1 | Se aparecerem, é bug. Basta uma mensagem genérica com saída: "Não foi possível começar. Volte e tente de novo." |
| MSG-37 | P3 | "Pedido inválido." (5×) e "Aplicativo indisponível." (celular) | `lan.rs:358/426/748/770/797/703` | 2 | "Pedido inválido. Atualize a página e tente de novo." / "O app no computador não respondeu. Tente de novo em instantes." |

### Agente 3 (UI: `apps/desktop/src`)

| ID | Pr. | Mensagem hoje | Arquivo:linha | Falha | Texto sugerido |
|---|---|---|---|---|---|
| MSG-40 | P1 | O `play()` do vídeo falhou: `dispatch({ type: "FAIL", message: errorMessage(e) })`. Mostra a `DOMException` em inglês ("The play() request was interrupted…", "NotAllowedError…"). | `Player.tsx:200`, `Player.tsx:276` | 1, 2 | "O vídeo não começou a tocar. Clique em Continuar para tentar de novo." O `e` vai para o `console.warn`. |
| MSG-41 | P1 | "A partida foi interrompida. ${errorMessage(e)}" | `Player.tsx:185` | 3 | "A apresentação foi interrompida. ${…}" (vocabulário). Com a MSG-30, o resto da frase passa a ter saída. |
| MSG-42 | P1 | `errorMessage` mostra qualquer `message`, inclusive os erros dos plugins (dialog, opener, updater) em inglês. Sem mensagem, cai em "Erro desconhecido.", sem saída. | `components/ui.tsx:21-24` | 1, 2 | O texto padrão vira "Algo deu errado. Tente de novo; se continuar, feche e abra o app." Nos `catch` dos plugins, um texto próprio: "Não foi possível abrir a janela de escolha de arquivo.", "Não foi possível abrir o navegador." |
| MSG-43 | P1 | "Importe uma referência melódica em alguma música da biblioteca para fazer o teste." | `LeakTest.tsx:117` | 2, 3 | "Prepare a referência de alguma música da biblioteca para fazer o teste.", com botão **Abrir biblioteca** (UX-01, UX-04). |
| MSG-44 | P2 | "Nenhuma nota foi encontrada. Nada foi salvo." (Gerar automaticamente) e "Poucas notas detectadas. Nada foi salvo." (Gravar cantando), os textos usados quando o Rust não manda motivo. | `Reference.tsx:484`, `Reference.tsx:631` | 2 | "…Nada foi salvo. Use Gravar cantando ou importe um arquivo." / "…Nada foi salvo. Cante mais perto do microfone, de fones, e grave de novo." |
| MSG-45 | P2 | "Não foi possível ler o vídeo (HTTP ${res.status})." e, no celular, "O computador respondeu com erro ${res.status}." | `songAudio.ts:14`, `mobile/api.ts:48` | 1 | "Não foi possível ler o vídeo desta música. Confira se o arquivo ainda está na pasta e tente de novo." / "O computador não conseguiu atender. Tente de novo em instantes." |
| MSG-46 | P2 | "A referência desta música não tem notas." (teste de vazamento) | `LeakTest.tsx:66` | 2 | "A música do teste (${song.title}) está com a referência vazia. Prepare a referência de novo e repita o teste." |
| MSG-47 | P2 | "A TV começou a cantar: cancelamos o processamento para não disputar o processador. Tente de novo entre as músicas." | `tv/remote.tsx:25` | 1 | "A TV começou a cantar, então o preparo foi cancelado para a música não travar. Tente de novo entre as músicas." |
| MSG-48 | P2 | "Ajuste o offset pelo vídeo antes de validar.", toasts "Offset salvo…" e "Offset aplicado…", "Salve o offset antes de validar." | `Reference.tsx:227` e os toasts do `Editor` | 3 | "Ajuste o atraso das notas pelo vídeo antes de validar.", "Atraso salvo…" (UX-05) |
| MSG-49 | P2 | O título do cartão "Pontuação da letra" | `Settings.tsx` (`LyricsScoring`) | 3 | "Pontuação pela letra", como o guia e o Rust. |
| MSG-50 | P3 | "Não deu para medir." (texto padrão da latência) | `LatencyProbe.tsx:105` | 2 | "Não deu para medir. Bata palmas secas junto com os cliques e tente de novo." |
| MSG-51 | P3 | "Painel de feedback: completo" (toast) e "Painel de feedback no player" (Ajustes) | `Player.tsx:324`, `Settings.tsx` | 3 | Dispensa: "feedback" e "player" são de uso comum. Fica registrado caso o vocabulário seja revisto. |

## Conferidas e certas

Estas não precisam mudar:
- **YouTube:** todo o `youtube.rs` e `yt_error`. Cada texto diz o que houve e o que fazer: "Atualizar yt-dlp", "Verifique a internet", "Este vídeo não está disponível (privado, removido…)".
- **Fila e celular:** `queue.rs`, `lan.rs:152/174/690/815`.
- **Voz guia:** `guide.rs:355/364/378`.
- **Preparo de clipe:** `jobs.rs:221-240/457-460`.
- **Treino:** os motivos `REASON_*` de `live.rs:92-111` (menos 102 e 501), `performance.rs:78/80`.
- **Instalação:** `tools.rs` (menos 171), `speech_model.rs`.
- **TV:** "Conecte a TV como tela estendida (Windows + P → Estender)." (`tv_window.rs:61`), `TV_BUSY`, `TV_CLOSED`.
- **Interface:** `CODEC_HINT` (técnico, mas com a ação exata que funciona), os títulos de `ErrorState` (todos com **Tentar de novo**), as mensagens de validação de formulário.

## O que muda no guia (Agente 5)

⏳ **Depois que os textos mudarem**, o guia cita várias destas mensagens entre aspas e acompanha:
- 13-problemas-e-faq;
- 04-microfone;
- 05-referencia-melodica;
- 06-cantar;
- 17-pontuacao-pela-letra;
- 18-voz-guia.

⏳ **Depois da decisão de vocabulário:**
- o glossário ganha as entradas **Apresentação** e **Partida**;
- "Offset" passa a apontar para "Atraso das notas".
