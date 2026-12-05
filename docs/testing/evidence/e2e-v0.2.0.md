# E2E real do app v0.2.0 (T-018-01)

Executor: Agente 4 · 2026-12-05, 07:55–08:50 · `main` @ 7147296, mais a correção e81fc3c (B1) a partir do passo 6.

**Como foi rodado**
- Build `tauri build --debug --no-bundle --config overlay.json`. O overlay só troca o `identifier` para `com.masterofnotes.e2etest`.
- Os dados ficaram isolados em `%APPDATA%\com.masterofnotes.e2etest` e `%LOCALAPPDATA%\com.masterofnotes.e2etest` (perfil WebView2).
- O app real foi dirigido pela UI. Playwright conectou por CDP (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=…`) à janela do próprio exe. Não houve `pnpm dev` nem instalador.
- Diálogos nativos (Playwright não alcança):
  - modelo de separação: invoke `install_separation_model`, com cópia do modelo verificado (SHA `534b…e111`);
  - pasta da biblioteca: invoke `set_library_folder`, com uma pasta temporária.
- `ORT_DYLIB_PATH` apontou para o onnxruntime 1.31.1 verificado.

**Mídia** (Lei 19): só Creative Commons, com licença confirmada por `yt-dlp --print license` ("Creative Commons Attribution license (reuse allowed)"). Nada de mídia, URL, título ou artista neste repositório.
- V1: vídeo CC BY com voz, ~2,6 min.
- V2: vídeo CC BY com voz, ~3,5 min.
- V3: instrumental CC BY rotulado "karaokê", ~1,9 min.
- V4: vídeo CC BY com voz, ~3,6 min.
- V5: vídeo CC BY com voz, ~2,8 min.

**Carga de CPU.** O Agente 2 deixou a CPU em 100% de propósito até ~08:50, e o início não foi informado. Os tempos marcados com ⚠ foram medidos com essa carga certa. Os anteriores (07:55–08:22) podem ter sido afetados (❓).

Legenda: ✅ executado e passou · ❌ executado e falhou · ⏳ não executado · ❓ suposição ou limite do teste.

## Resumo

| Passo | Resultado |
|---|---|
| 1. Primeira abertura (migração 004) | ✅ |
| 2. Ferramentas: instalar e atualizar o yt-dlp | ✅ |
| 3. Música com voz (download → preparo → pronta) | ✅ |
| 4. Fila: 2 pessoas, preparo durante a música, contagem, placar, encerrar, histórico | ✅ |
| 5. Karaokê R4 (`needs_original` → clipe → `no_reference`) | ✅ |
| 6. Celular (token, limites, código novo, desligar, página a 360 px) | ✅ depois da correção. O passo "desligado → recusada" falhou antes dela (B1) |
| 7. Robustez (fechar no meio, cancelar, tentar de novo, sem pasta) | ✅ |
| 8. Log (sem token, sem erro inesperado) | ✅ |

| # | Nível | Achado | Estado |
|---|---|---|---|
| B1 | BUG (baixo) | No Windows, "Desligar" não fechava a porta, e a próxima conexão ficava pendurada para sempre | Corrigido em e81fc3c (lan.rs), aprovado pelo coordenador |
| O1–O6 | Observação | Ver a seção "Observações" | Para o coordenador decidir |

## 1. Primeira abertura ✅

- Banco novo: `user_version` = 4.
- Tabelas: `game_sessions`, `melody_references`, `participants`, `performances`, `queue_items`, `rounds`, `settings`, `song_jobs`, `songs`.
- O CHECK de `game_sessions.mode` aceita `'queue'`.
- `get_queue` criou a sessão de fila 1. `list_sessions` e `get_tools_status` responderam sem erro.
- No log aparecem as migrações v1→v4 e nenhum WARN.

## 2. Ferramentas ✅

| Item | Resultado |
|---|---|
| Lista em Ajustes → YouTube | yt-dlp 2026.10.26 · 22,5 MB (Unlicense) e ffmpeg 9.1 · 113,9 MB (GPL-3.0), com link da fonte oficial |
| "Instalar" antes do aceite | Desabilitado ✅ |
| Instalação real | Uma barra de progresso para cada ferramenta. "Instaladas em …" depois de **17,7 s** |
| Estado | `ytDlpVersion` 2026.10.26 · `ffmpegVersion` 9.1 · `ytDlpSha256` `f5389d36…7a7d` |
| "Atualizar yt-dlp" | "yt-dlp atualizado: versão 2026.11.23." em **8,2 s**. Não deu 403 nem rate limit |
| `ytDlpSha256` depois de atualizar | **Mudou**: `f5389d36…` → `622ed480…` (a versão também mudou) |

## 3. Música com voz (V1) ✅

Fluxo: Biblioteca → "Adicionar do YouTube" → colar o link → "Usar link".

| Etapa | Tempo acumulado |
|---|---|
| Download | 2,4 → 11,5 s |
| decode | → 12,6 s |
| separate | → 99,1 s (~86 s de separação) |
| transcribe | → 101,1 s |
| remux | → 103,1 s |
| Pronta (`ready`) | **103 s** no total |

Verificações:
- **Arquivo** em `<bib>/YouTube/`: `.mp4`, H.264 1920×1080 com AAC 44,1 kHz estéreo, 2:37,5, 43 MB.
- **Música** (`list_songs`): `sourceUrl` preenchido com a URL normalizada. `referenceStatus` = `experimental`.
- **Referência** (`get_reference`): `source` `extracted`, `status` `experimental`, 186 notas, `voiceLevelDb` −0,96.
- **Nível da voz** (ffmpeg `volumedetect`; o áudio original foi baixado à parte só para medir e depois apagado):

  | Sinal | Média | Pico |
  |---|---|---|
  | Original | −24,6 dB | −2,3 dB |
  | Arquivo da biblioteca (sem voz) | −31,7 dB | −9,3 dB |
  | Resíduo (original − biblioteca) = o que foi removido | −25,5 dB | −2,4 dB |

  O arquivo final é 7,1 dB mais baixo, e a parte removida concentra a energia da faixa (voz e violão).
  ❓ Não houve análise por banda. Uma parte do resíduo pode ser violão ou artefato da separação.
- **Player**: "Cantar …" → "Começar". O vídeo avança (`currentTime` subindo, `readyState` 4, 1920 px, sem `error`, sem mudo). A tela mostrou "Treino — fora do ranking", porque a referência é experimental.

## 4. Fila ✅

Montagem:
- Ana pôs V1, da biblioteca, e o item ficou "Pronta".
- Beto pôs V2 pela opção "Do YouTube", com link novo.
- Ana começou a cantar logo em seguida.

| Momento | Estado (tempo da música da Ana) |
|---|---|
| 2 s | Ana `playing` · Beto `downloading` |
| 14 s | Beto `preparing/separate` |
| 131 s | Beto `ready`, referência `experimental`, **pronto enquanto a Ana ainda cantava** (131 de 158 s) |
| 165 s | Resultado da Ana |

Sequência depois do resultado:
1. "Voltar para a fila" → região "Próxima música" com "Beto canta … em 8 s", contador 10 → 8, e os botões "Cantar agora" e "Cancelar".
2. A contagem abriu o Player do Beto sozinha. A música foi até o fim e veio o Resultado.
3. Depois da última música, a região diz "A próxima música começa assim que uma estiver pronta." (espera, conforme o projeto).
4. Placar da noite: Ana 0 (1 música) e Beto 0 (1 música), os dois na posição 1.
5. "Encerrar a noite" → confirmação → fila vazia e o aviso "Noite encerrada. O placar está no Histórico."
6. Jogar → Histórico: "Fila · 07:58 · Melhor da noite: Ana (0) · Encerrada". `list_sessions` mostra a sessão 1 `completed`, com 2 rodadas `completed`.

❓ A nota foi 0 porque ninguém cantou. A pontuação com voz real não foi exercitada neste E2E.

## 5. Karaokê R4 (V3) ✅

1. Biblioteca → link do instrumental.
   - Download → decode → separate.
   - Aos **94 s**: `needsOriginal`, com a mensagem "Este vídeo é de karaokê (sem voz). Escolha o videoclipe oficial para gerar a referência."
   - O card mostra "Precisa do clipe oficial" e o botão "Escolher clipe oficial".
2. O diálogo "Escolha o videoclipe oficial" abriu com a busca já preenchida pelo título. Colei o link de um clipe CC qualquer (V1).
   - O job baixou, separou, transcreveu e alinhou.
   - Aos **122 s**: `noReference`, com a mensagem R4 "O karaokê parece estar em outro tom ou andamento que o clipe. Escolha outro clipe ou use Gravar cantando."
   - Nada travou. O card oferece "Escolher clipe oficial" e "Tentar de novo".
3. A música ficou na biblioteca com `referenceStatus` `none` e sem `referenceSourceUrl`.

❓ A tolerância de ±50 ms do alinhamento só tem cobertura no teste sintético (scoring/jobs). Aqui só vimos o caminho de rejeição.

❓ As sugestões automáticas de clipe estavam vazias 3 s depois de abrir o diálogo. Não esperei mais.

## 6. Celular ✅ (depois de B1)

Ligado pela tela Fila. O QR aparece como imagem, e a URL e o token foram lidos da UI. A URL é `http://<ip-lan>:41420/?t=<32 hex>`.

**curl no IP da LAN:**

| Teste | Esperado | Obtido |
|---|---|---|
| Sem token / token errado | 401 | 401 · `{"code":"unauthorized",…}` ✅ |
| Token certo | 200 | 200 ✅ |
| Corpo de 5 KB em `POST /api/queue` | 413 | 413 · `too_large` ✅ |
| `POST /api/queue` válido | Aparece no PC | 201, e o item aparece na fila do PC (UI e `get_queue`) ✅ |
| 21 adições no mesmo minuto | 429 na 21ª | 20 × 201, e a 21ª deu 429 `rate_limited` ✅ |
| "Gerar novo código" | Token antigo 401 | Antigo 401 e novo 200 ✅ |
| Desligado | Conexão recusada | **Antes de e81fc3c: a conexão ficou pendurada sem resposta ❌ (B1).** Depois: curl exit 7 (recusada) 3 vezes, sem LISTEN, e "Ligar" de novo voltou na mesma porta 41420 ✅ |

Para o teste de limite, esperei a janela de 60 s depois da adição feita pela página do celular.

**Página do celular** no Chromium do Playwright, a 360×740 com toque:
- Resposta 200, com os cabeçalhos:
  - `Content-Security-Policy: default-src 'self'`
  - `X-Content-Type-Options: nosniff`
  - `Cache-Control: no-store`
  - `Referrer-Policy: no-referrer`
- Carregou sob a CSP real, com **0 erros ou avisos no console** e `scrollWidth` 360 (sem rolagem horizontal).
- Adicionar pelo celular funcionou: "Cel" pôs uma música da biblioteca e ela apareceu na fila do PC.

**IP público:** não dá para simular na LAN ⏳. Fica a cobertura do teste unitário (origem 8.8.8.8 → 403).

**Firewall do Windows**, informado pelo proprietário: na primeira vez que o servidor abre `0.0.0.0:41420`, o Windows mostra o prompt do Firewall pedindo administrador. É o que o usuário vai ver. O curl no próprio PC não depende dessa regra.
❓ Não testei um celular de verdade no Wi-Fi, que depende da regra do Firewall.

### B1: "Desligar" não fechava a porta no Windows (corrigido)

- **Reprodução.** Ligar o acesso pelo celular → Desligar → `curl -H "Authorization: Bearer <token>" http://<ip-lan>:41420/api/state`. O curl fica pendurado, sem resposta e sem timeout. O `netstat` mostrou a conexão ESTABLISHED presa ao processo do app.
- **Causa.** `lan.rs` faz o bind em `0.0.0.0`. Ao ser destruído, o tiny_http 0.12 (`lib.rs:422-430`) acorda a thread de `accept` conectando no endereço do bind, ou seja, `0.0.0.0:porta`. O Windows recusa esse destino. Então o listener seguia aberto até chegar o próximo cliente, que era aceito e posto numa fila que nenhum worker lia mais.
- **Por que o teste não pegava.** A própria sondagem por `connect` do teste acordava a thread. A segunda tentativa era recusada, e o teste passava.
- **Correção (e81fc3c, só lan.rs).**
  - O `Drop` de `Running` solta o `Server` primeiro (`Option<Arc<Server>>` + `take()`).
  - Depois acorda o `accept` por `connect_timeout(127.0.0.1:porta, 500 ms)`. Se falhar, só registra WARN.
  - O comentário `ponytail:` cita o tiny_http 0.12, para tirar quando o crate corrigir.
  - O bind continua em `0.0.0.0`, para que uma troca de IP não derrube o servidor.
- **Teste.**
  - Depois de `drop(running)`, a porta fica livre: verificado por `TcpListener::bind` em poll, sem `connect`.
  - Ligar → Desligar → Ligar volta na mesma porta.
  - Sem o wake, o teste **falha** ("stopped"). Com ele, passa.
- **Impacto.** Baixo para segurança: depois de "Desligar" nenhum pedido era atendido e nada vazava. Mas o celular ficava pendurado em vez de receber erro. Cada conexão nessa janela segurava uma thread e um socket, e um "Ligar" logo em seguida caía na porta 41421.

## 7. Robustez ✅

| Cenário | Resultado |
|---|---|
| Fechar o app no meio do download (V4, `CloseMainWindow` com 10% baixado) | O app saiu. **Nenhum yt-dlp ou ffmpeg sobrou** (`Get-Process`/`tasklist`). Antes de fechar havia 2 processos `yt-dlp.exe` da pasta do teste: o bootloader e o filho ✅ |
| Reabrir | Log: "song jobs: 1 interrupted job(s) back to waiting". O worker retomou na hora: na primeira consulta, 0 s depois de abrir, já estava `downloading`. Por isso o `waiting` só aparece no log ✅ |
| Fechamento externo durante `separate` | **Fechado pelo proprietário**, não foi crash: ele fechou os apps por causa do prompt do Firewall. Também não sobrou nenhum processo. Ao reabrir, o log de novo mostrou "back to waiting", e o job terminou `ready` ✅ (⚠ separação de ~227 s) |
| Sem pasta de biblioteca (pasta renomeada com o app aberto) | A UI aceitou o link ("Preparando …"). O job foi para `failed` com a mensagem "Escolha a pasta da biblioteca antes de adicionar músicas do YouTube." (`no_library_folder`, WARN no log) ✅ |
| Tentar de novo (pasta restaurada, botão "Tentar de novo: …" no card) | Download → preparo → `ready` ✅ (⚠ separação de ~378 s) |
| Cancelar a contagem da próxima música (fila real; adiantei o vídeo para o fim) | A região some, nada começa em 12 s (mais que os 10 s da contagem) e os 20 itens seguem `queued` ✅ |
| Cancelar um job | Não existe, por projeto (`jobs.rs:535`: "no per-job cancel in the contract; closing the app ends the processes"). Quem cancela é o fechamento do app, como mostra a primeira linha ✅ |

## 8. Log ✅

`%LOCALAPPDATA%\com.masterofnotes.e2etest\logs\Master Of Notes.log` tem 47 linhas da sessão inteira, desde a migração v1: **46 INFO, 1 WARN, 0 ERROR**.

- O único WARN é o `no_library_folder` provocado no passo 7.
- **Nenhum dos 4 tokens** gerados aparece no log nem no stdout do app.
- O servidor do celular registra só "phone access on port 41420" e "phone access off".

## Observações e decisões do coordenador

| # | Decisão |
|---|---|
| O1 | Corrigida (sessions.rs): `list_sessions` deixa de fora a sessão de fila sem rodadas, e o `get_queue` não mudou |
| O2, O3, O4, O6 | Ficam como estão. No O6, o empate divide a posição, e isso está correto |
| O5 | Fica como está nesta versão; é um **problema conhecido** |

- **O1.** Logo depois de "Encerrar a noite", o Histórico já mostrava uma sessão de fila nova e vazia, "Em andamento". Ao reabrir a tela Fila, `get_queue` cria a próxima sessão na hora (`queue.rs:96-111`). A correção vale também para a lista "em andamento" da tela Jogar.
- **O2.** Ao colar um link, o aviso diz "Preparando “<URL>”" e o card do job mostra a URL até o download trazer o título. É cosmético.
- **O3.** Depois de escolher o clipe (R4), a primeira consulta, em menos de 1 s, mostrou `preparing/decode` antes de `downloading`: a etapa antiga do job aparece por um instante. É cosmético.
- **O4.** A detecção de karaokê sem voz só acontece depois da separação inteira (~86–94 s). Funciona, mas o usuário espera esse tempo para saber que precisa do clipe.
- **O5.** `durationMs` e `playable` das músicas do YouTube ficam `null`/`unknown` até o Player abrir o vídeo pela primeira vez. As 2 músicas tocadas têm 157 501 e 208 422 ms. Isso é o comportamento atual da biblioteca, só registro.
- **O6.** Empate no placar (0 e 0): os dois ficam na posição 1, e o Histórico escolhe o primeiro como "Melhor da noite".

## Isolamento e limpeza ✅

- `%APPDATA%\com.masterofnotes.app`:
  - nunca foi tocado;
  - os 10 arquivos (nome, tamanho e data) estão iguais à foto tirada antes do teste.
- `%APPDATA%\com.masterofnotes.karaoke`:
  - só li e copiei o modelo;
  - modelo, banco, WAL, SHM e `.bak-v1` estão iguais à foto.
  - A única diferença, em `%LOCALAPPDATA%\com.masterofnotes.karaoke`, é o log do **app instalado do proprietário**, que já estava aberto antes do teste (7690 → 7884 bytes). O build de teste usa outro `identifier` e não escreve lá.
- Apagados no fim:
  - `%APPDATA%\com.masterofnotes.e2etest` e `%LOCALAPPDATA%\com.masterofnotes.e2etest` (perfil WebView2);
  - a pasta de biblioteca de teste;
  - o áudio baixado para medição;
  - capturas de tela, cópias do modelo e do onnxruntime.
- O app de teste foi fechado só pelo PID do build, nunca pelo nome da imagem.
- Disco: 40–42 GB livres durante todo o teste.

## T-018-02: correções da QA independente no `lan.rs` (re-teste no app real)

Build isolado novo (mesmas regras). A biblioteca de teste tinha só um arquivo sintético de 256 bytes (sem mídia).

**Achados corrigidos**
- **A1.** `/api/jobs/suggestions` e `/api/jobs/original` sem id fatiavam `[10..9]` e entravam em pânico (abort no release). As rotas agora usam `strip_prefix`/`strip_suffix`.
- **A2 e M1.** O tiny_http 0.12 lia o cabeçalho sem limite e não tinha timeout de socket. Foi trocado por um servidor próprio com `std::net::TcpListener` + `httparse`:
  - cabeçalho de até 8 KB em buffer fixo (431);
  - corpo só por `Content-Length`, até 4 KB (413); POST sem tamanho → 411; `chunked` → 400;
  - 5 s para ler o pedido e por escrita; `Connection: close`;
  - no máximo 16 conexões;
  - accept não bloqueante com poll de 50 ms: o `stop` não precisa de conexão de "despertar" e não espera os clientes lentos.
  - A dependência `tiny_http` saiu do Cargo.toml e do lock.
- **I1.** O resolvedor do Tauri devolve o `index.html` para um asset inexistente e **com o MIME da extensão pedida**: `/assets/x.js` vinha como 200 `text/javascript` contendo HTML. Por isso a checagem por `text/html` sugerida não pegava, e eu mesmo vi isso no app real. Agora só é servido o nome que existe exatamente no bundle (`asset_resolver().iter()`, que não descompacta nada).

**App real**

| Teste | Resultado |
|---|---|
| Sem token / token errado / token certo | 401 / 401 / 200 ✅ |
| Corpo de 5 KB | 413 ✅ |
| POST sem `Content-Length` · `chunked` · cabeçalho de 9 KB | 411 · 400 · 431 ✅ |
| A1: `GET /api/jobs/suggestions` e `POST /api/jobs/original` | 404 e 404, e o app continua vivo ✅ |
| I1: `/assets/nao-existe.js` · JS real do bundle · página | 404 · 200 `text/javascript` · 200 `text/html` ✅ |
| Cabeçalhos da página | CSP `default-src 'self'`, nosniff, no-referrer, no-store e `Connection: close` ✅ |
| 21 adições | 20 × 201, e a 21ª deu 429 ✅ |
| A2: 4 conexões mandando uma linha sem CRLF por 3 s, sem token | Cada uma foi cortada depois de ~0,3 MB. A memória do processo ficou em 36 MB antes e depois (era 1 MB → 1028 MB na PoC da QA) ✅ |
| M1: 6 clientes lentos, mais um pedido legítimo | 200 em 38 ms ✅ |
| Teto: 26 conexões abertas | 10 fechadas na hora (16 é o teto). Com tudo cheio, o pedido legítimo é recusado; depois do timeout de 5 s, volta o 200 ✅ (limite conhecido: o teto é global, ver o `ponytail:` no código) |
| Página do celular a 360 px | 200 sob a CSP real, 0 erros, avisos ou falhas de rede, `scrollWidth` 360. Adicionar pelo celular funcionou e o item aparece no PC ✅ |
| "Gerar novo código" | Antigo 401, novo 200 ✅ |
| Desligar | Conexão recusada 3 de 3 vezes (curl exit 7), sem LISTEN. Desligar levou 0,2 s, e "Ligar" de novo volta na 41420 ✅ |
| Log | 11 INFO, 0 WARN, 0 ERROR. Nenhum dos 3 tokens aparece ✅ |
| Dados reais | Os 10 arquivos estão iguais à foto. Os dados do e2etest e a biblioteca de teste foram apagados ✅ |

**Testes automatizados**
- `read_request_limits`: cobre 431 (cabeçalho sem fim e excesso de cabeçalhos), 411, `chunked`, `Content-Length` duplicado ou inválido, corpo acima de 4 KB não lido, pipelining ignorado e pedidos truncados.
- Rotas sem id: 404.
- `only_bundled_assets`.
- No socket real:
  - 201, e 413 antes de ler o corpo;
  - cabeçalho de 1 MB cortado em menos de 3 s;
  - pedido em paralelo com 6 clientes lentos em menos de 1 s;
  - `stop` em menos de 1 s com clientes lentos conectados;
  - porta livre (por `bind`); Ligar → Desligar → Ligar na mesma porta.
- Mutações conferidas:
  - com a fatia antiga, o teste de rotas entra em pânico;
  - servindo em série, o teste "served in parallel" falha.

## T-018-05: últimos achados da re-revisão (re-teste no app real)

| # | Correção | App real |
|---|---|---|
| N1 | Máximo de 4 conexões por IP dentro do teto global de 16 (`Slots`, contagem pura e testada) | PoC do revisor a partir de 127.0.0.1: 16 conexões sem token, 1 byte a cada 4 s, reabrindo sempre. Só 4 ficaram abertas, e 949 tentativas foram fechadas na hora. Pedidos legítimos de outro IP (o IP da LAN): **20/20 atendidos** (~10 ms) ✅ |
| N2 | Cada `read` espera no máximo o que falta até o prazo do pedido | Cliente mandando o cabeçalho aos poucos (1 byte aos 4 s): cortado aos **5,04 s**. Antes era ~9 s ✅ |
| N3 | Um clipe enviado junto com o link de um job `ready`/`failed` adiciona o item sem o clipe, e o job não muda | Coberto por teste (`ready` e `failed`) ⏳ fora do app real |
| — | `Content-Length` só com dígitos ASCII | `+5` → 400 ✅ |
| — | Nomes: U+00AD, U+034F, U+061C, U+180E e U+2061–2064 contam como invisíveis | Coberto por teste |

Mutações conferidas:
- sem o limite por `read`, o teste do N2 falha;
- com `MAX_PER_IP` = 16, o teste de socket do N1 falha;
- com a condição antiga, o teste do N3 falha.

Log: 6 INFO, sem token. Desligar → conexão recusada.

Os dados reais não foram tocados pelo build de teste. O WAL/SHM do `com.masterofnotes.karaoke` mudou porque o **app instalado do proprietário** abriu às 09:38:05 e escreveu no próprio banco às 09:38:06 e às 09:38:48. O build de teste só abriu às 09:39:30, com outro `identifier`.

## Pendências e limites

- ⏳ IP público: não dá para simular.
- ⏳ Celular de verdade no Wi-Fi: depende do Firewall.
- ❓ Pontuação com voz real: ninguém cantou.
- ❓ ±50 ms: só no teste sintético.
- ❓ Separação por banda: medi só o nível total.
- ❓ Tempos de 07:55–08:22: podem ter sido feitos sob a carga do Agente 2.
