# Revisão de segurança e QA: ferramentas do YouTube (T-015-05)

Revisor: Agente 4 · 2026-12-05 · `main` @ e0804d5.

**Escopo.** Só leitura de `apps/desktop/src-tauri/src/tools.rs`, `youtube.rs` e `jobs.rs` (camada de banco).

**Régua.** ADR-0005, SPEC-015 R1/R4/R8, Lei 09 e Lei 13.

**Fora do escopo.** O código do download e da biblioteca (`download_video`, `download_audio`, `add_to_library`) ainda não está em `main`.

**PoC.** Três sondas, na branch descartável `agent-4/t-015-05-poc` (e24f460). A cópia arquivada está em [security-review-v0.2.0-probes.rs](security-review-v0.2.0-probes.rs). As três foram executadas no Windows 11 e passaram (`cargo test -p master-of-notes --lib -- security_poc --nocapture --test-threads 1`).

Nenhum arquivo do Agente 1 foi alterado.

Legenda: ✅ verificado (leitura do código, PoC ou fonte da dependência) · ❓ suposição a confirmar.

## Resumo

| # | Nível | Achado | Onde |
|---|---|---|---|
| M1 | MÉDIO | Timeout e cancelamento não funcionam quando um processo neto herda os pipes, e os netos ficam vivos | tools.rs:482–556 |
| M2 | MÉDIO | `yt-dlp -U` troca a confiança: sai o hash fixado e revisado e entra "a última release do GitHub" | tools.rs:397–436 |
| B1 | BAIXO | Instalar ou remover não espera o yt-dlp/ffmpeg em uso: a remoção para no meio e a pasta `tools.old` fica para trás | tools.rs:295–307, 364–365, 438–443 |
| B2 | BAIXO | Plugins do yt-dlp e variáveis de ambiente do usuário não são isolados (`--ignore-config` não cobre plugins) | youtube.rs:101–108, tools.rs:410–414 |
| B3 | BAIXO | O ffmpeg lê mídia baixada sem `-protocol_whitelist` nem formato fixo (defesa em profundidade) | tools.rs:604–607, 660–666 |
| B4 | BAIXO | Erros de E/S chegam ao usuário com o texto cru do sistema, sem explicar a causa (Lei 13) | error.rs:46–51 via tools.rs:441, 297–305 |
| B5 | BAIXO | O título do job agora vem do usuário (`AddToQueue.title`, inclusive pelo celular): ele nunca pode virar nome de arquivo nem argumento | jobs.rs:134–176 |
| I1 | INFO | O log guarda os últimos 4 KB do stderr do yt-dlp/ffmpeg, que podem trazer caminhos com o nome do usuário do Windows (log local, não enviado) | youtube.rs:116, tools.rs:404, 584 |

Nenhum achado ALTO.

## Achados

### M1 — Netos seguram os pipes; timeout e cancelamento não cortam (MÉDIO)

- ✅ O `run` mata só o filho direto (`child.kill()`, tools.rs:523/532). Depois, lê o stdout até o fim (`consume`, :529) e faz `join` da thread do stderr (:543).
  - Um neto que herdou stdout/stderr mantém os pipes abertos. Então o timeout dispara, mas o `run` só retorna quando o neto termina.
  - O neto continua rodando depois disso.
- ✅ **PoC** `grandchild_holding_the_pipe_outlives_the_timeout`: `cmd /c ping -n 6`, com timeout de 0,5 s, retornou `TimedOut` só depois de **5,1 s**.
- **Cenários:**
  - ❓ O yt-dlp faz download e merge com o ffmpeg, que é neto.
  - ❓ O `yt-dlp.exe` é um onefile do PyInstaller, em que o bootloader dispara um processo Python filho. Isso vale até para a busca (timeout de 20 s, R3), a não ser que o bootloader ponha esse filho num Job Object com kill-on-close.
  - Efeito: o "Cancelar" do usuário e o timeout de 20 s, 180 s ou 10 min viram "espera o neto acabar". Um ffmpeg órfão continua segurando arquivos em `downloads/<job>/`, e a limpeza falha (é a mesma causa de B1).
- O Agente 1 já registrou o problema no comentário `ponytail` (tools.rs:482).
- **Proposta:**
  1. Job Object com `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, atribuído logo após o `spawn`. O kill vira fechar o job, o que mata a árvore inteira.
  2. Depois do kill, não esperar os pipes sem prazo: dar um teto curto ao `join` do stderr e ao `consume`, ou fechar os handles de leitura.
- Para confirmar com o binário real (❓): `yt-dlp.exe --version` deixa dois processos? No Process Explorer, a árvore mostra um processo pai e um filho `yt-dlp.exe`.

### M2 — `yt-dlp -U` sai da cadeia do hash fixado (MÉDIO, risco aceito na ADR-0005, item 3)

- ✅ A instalação confere o SHA-256 e o tamanho fixados no código (tools.rs:257–264), antes de renomear ou extrair.
- ✅ O `-U` (tools.rs:410–412) baixa a release mais recente do GitHub e substitui o binário. Depois disso, o app não confere mais nada além do formato da saída de `--version` (tools.rs:417–425).
  - ❓ O yt-dlp confere o `SHA2-256SUMS` baixado da **mesma** release. Isso protege contra download corrompido, mas não contra uma release ou conta comprometida. Pelo que sei, o cliente não verifica a assinatura `.sig`; precisa confirmar no `update.py` da versão fixada.
- **Avaliação:** o aceite do usuário e a verificação do próprio yt-dlp bastam para o risco que a ADR assumiu (o YouTube quebra versões antigas). Mesmo assim, a confiança passa de "binário revisado e fixado" para "o que estiver em `latest`". O pior caso é um comprometimento da cadeia de suprimentos do yt-dlp, executando como o usuário. A Lei 09 pede pelo menos rastreabilidade.
- **Proposta, do mais barato ao mais caro:**
  1. Depois do `-U`, gravar no log e em `settings.youtubeTools` o SHA-256 do binário novo, ao lado da versão. Na tela, mostrar "versão X (atualizada pelo yt-dlp, fora da verificação do app)".
  2. Fixar o canal: `-U` → `--update-to stable` (o padrão hoje, mas explícito evita surpresa se o padrão mudar).
  3. Cada release do app atualiza o yt-dlp fixado: o "Reinstalar" volta ao binário verificado. Hoje não existe essa ação; o "Remover + Instalar" faz isso.
  4. (Caro) O app verifica a assinatura GPG do `SHA2-256SUMS` com a chave pública do yt-dlp fixada no código. Isso exige uma biblioteca OpenPGP, então não recomendo agora.

### B1 — Instalar, remover e atualizar sem coordenar com processos em uso (BAIXO)

- ✅ **PoC** `tools_folder_with_a_running_exe` (Windows 11) mediu:
  - **renomear** a pasta de um exe em execução funciona;
  - **apagar** não funciona: o `remove_dir_all` apaga os outros arquivos e para no exe em uso, com `PermissionDenied`.
- **Consequências:**
  - `remove_tools` (tools.rs:441) com uma busca ou download rodando: o `ffmpeg.exe` é apagado, o `yt-dlp.exe` fica, e o erro é "Erro de leitura/gravação de arquivo: Acesso negado. (os error 5)". A configuração não é limpa (o `?` retorna antes de `write_setting`). O estado ainda é coerente ("não instalado", porque falta o ffmpeg), mas a remoção ficou pela metade.
  - `install_tools`/`swap_in` com um processo rodando: a troca funciona, e o processo antigo continua rodando a partir de `tools.old`. O `remove_dir(&old)` final falha calado (:305), e a pasta `tools.old` fica no disco. A **próxima** instalação falha em `remove_dir(&old)?` (:297) se aquele processo ainda estiver vivo.
  - O `TOOLS_BUSY` só exclui instalar/atualizar/remover entre si, não o worker de jobs nem a busca.
- **Proposta:** durante install/update/remove, pausar o worker e recusar novas buscas (`busy`), e esperar ou cancelar o processo em curso. Com o M1 resolvido, cancelar mata a árvore. No início da instalação, tratar o `remove_dir(&old)` como melhor esforço.

### B2 — Plugins e ambiente do yt-dlp (BAIXO)

- ✅ Todas as chamadas do yt-dlp passam `--ignore-config` (youtube.rs:103; tools.rs:411, 414).
- ❓ No yt-dlp, `--ignore-config` vale para arquivos de configuração, mas **não** para plugins. Plugins Python são carregados de `%APPDATA%\yt-dlp\plugins`, `%APPDATA%\yt-dlp-plugins`, `<pasta do exe>\yt-dlp-plugins` e do `PYTHONPATH`. As versões recentes têm `--no-plugin-dirs`; é preciso confirmar com `yt-dlp.exe --help` da 2026.10.26.
- ❓ O processo herda todo o ambiente do usuário. Variáveis como `HTTP(S)_PROXY`, `REQUESTS_CA_BUNDLE`/`SSL_CERT_FILE` e `PYTHON*` mudam o comportamento, mas não sei se o bootloader do PyInstaller ignora as `PYTHON*`.
- **Por que é BAIXO:** quem escreve em `%APPDATA%` ou no ambiente do usuário já executa código como ele. Não é fronteira de privilégio. O efeito real é previsibilidade: um usuário que tem plugins do yt-dlp para uso próprio os veria rodando dentro do app.
- **Proposta:** adicionar `--no-plugin-dirs`, se existir na versão fixada, e confirmar a lista de configurações carregadas com `yt-dlp -v --ignore-config --version` (o verbose lista as fontes). Mantenha as variáveis de proxy, porque há redes que precisam delas.

### B3 — ffmpeg sem lista de protocolos (BAIXO, defesa em profundidade)

- ✅ `decode_stereo_44k` e `remux_audio` rodam `ffmpeg -i <arquivo baixado>` com detecção automática de formato. Não usam `-protocol_whitelist file,pipe` nem `-f`.
- ✅ Os caminhos são internos e absolutos (começam pela letra do drive), então não viram opção nem protocolo.
- O conteúdo vem do YouTube via yt-dlp, mas é dado não confiável. Há casos conhecidos de arquivo "de vídeo" que é na verdade uma playlist HLS/concat, fazendo o ffmpeg ler arquivos locais ou a rede. No remux (`-c:v copy`), isso poderia copiar um arquivo local para dentro do mp4 da biblioteca.
- **Proposta:** `-protocol_whitelist file,pipe` antes de cada `-i`; prefixo `file:` no caminho; no remux, `-f mp4` (ou o formato esperado) na entrada do vídeo.

### B4 — Mensagens de erro de E/S (BAIXO, Lei 13)

- ✅ Erros de E/S chegam ao usuário pelo `From<io::Error>` como "Erro de leitura/gravação de arquivo: Acesso negado. (os error 5)", com o texto do sistema em pt-BR misturado ao código. No cenário do B1, a mensagem não diz o que fazer.
- ✅ Nenhuma mensagem vaza token, URL privada ou caminho de outro usuário. As mensagens próprias de tools/youtube/jobs estão em pt-BR e são acionáveis.
- **Proposta:** nos pontos de B1, mapear `PermissionDenied` para "As ferramentas estão em uso por um download ou preparo. Espere terminar e tente de novo."

### B5 — `job.title` controlado pelo usuário (BAIXO, para a próxima entrega)

- ✅ Desde o T-016-05, o `AddToQueue.title` (IPC e `POST /api/queue` do celular, corpo de até 4 KB) chega ao `create_job`, que só faz trim e corta em 300 caracteres (jobs.rs:153–160).
- ✅ Hoje ele só é usado como texto e na consulta de sugestões. A consulta continua sendo um argumento único `ytsearchN:<texto> clipe oficial` (jobs.rs:281, youtube.rs:177–178), de até 80 + 14 caracteres: sem injeção.
- ❓ A R6 manda nomear o arquivo pelos metadados do yt-dlp. O download ainda não está em `main`, então fica o alerta para essa entrega: nunca usar `job.title` em nome de arquivo nem como argumento. Se usar, ele precisa passar pelo mesmo saneamento (reservados, `..`, `:`, caracteres de controle, 120 caracteres).

### I1 — Conteúdo do log (INFO)

- ✅ Falhas do yt-dlp/ffmpeg gravam no log local `{e:?}`, com os últimos ~4 KB do stderr. Isso pode trazer o caminho `C:\Users\<nome>\AppData\...` e títulos de vídeo.
- O log não sai da máquina (Lei 10), e não há token nem segredo nele. Não precisa de ação; só registro para a Lei 13 ("sem coletar dado sensível").

## Verificado sem achado ✅

**1. Download** (tools.rs:200–255, 257–264, 295–307, 351–394)
- **TLS:** `reqwest` 0.13.5 com `https_only(true)`, que vale **também nos redirects** (o GitHub redireciona para `objects.githubusercontent.com`; ver `async_impl/client.rs:1025` `.with_https_only(...)` e `:2627`). Usa rustls com `ring`. Há timeouts de conexão (20 s) e de leitura (60 s).
- **Teto de tamanho:** a contagem é feita em fluxo, e o download é abortado acima do tamanho fixado (:238–242).
- **Hash antes de executar:** o tamanho e o SHA-256 são conferidos antes de renomear o exe ou abrir o zip (:267–268). Nada roda antes de `swap_in`; o `installed()` só considera a pasta `tools/` com a configuração aceita.
- **Nada pela metade:**
  - qualquer erro antes da troca: o staging é apagado (:391) e nada muda (testes `tampered_download_installs_nothing`);
  - uma `tools.new` velha de um crash é apagada no início (:365);
  - a troca usa dois `rename` com rollback (:295–307);
  - crash entre os dois renames: fica sem `tools/` ("não instalado") e uma reinstalação resolve.
- **Uma operação por vez** (`TOOLS_BUSY`).

**2. Zip do ffmpeg** (tools.rs:274–284)
- Só a entrada fixa (`by_name`) é lida, e ela é gravada num caminho fixo (`staging/ffmpeg.exe`). O nome da entrada nunca vira caminho, então **não há zip-slip** (`..`, absoluto ou link).
- Zip-bomb não se aplica: o arquivo tem hash fixado, então o conteúdo descompactado é conhecido. Um teto (`src.size()`) seria só redundância.
- `zip` 9.7.3, sem usar `extract()`.

**3. Processos**
- `std::process::Command`, sem shell, com `CREATE_NO_WINDOW` e stdin nulo (tools.rs:457–469). Os exes têm caminho absoluto em `app_data/tools`.
- O texto do usuário só entra como um argumento único `ytsearchN:<consulta>` (youtube.rs:177–178), sempre depois de opções fixas. Uma consulta que começa com `-` ou contém `--exec` vira parte da string de busca, nunca uma opção. O std do Rust faz a citação no estilo `CommandLineToArgvW` para `.exe`, que é o que o Python/PyInstaller usa.
- A saída da busca tem limite de 2 MB (youtube.rs:181–184), e o JSON é validado com ids de 11 caracteres e títulos de até 300 (youtube.rs:216–247).
- Timeouts: busca 20 s, `-U` 180 s, `--version` 30 s, ffmpeg 10 min. A eficácia depende do M1.

**4. `normalize_url`** (youtube.rs:50–96)
- ✅ **PoC** `normalize_url_bypass_attempts`, com 26 casos.
- **Recusados:** `youtube.com.evil.com`, `evilyoutube.com`, `www.youtube.com@evil.com`, `%2F@`, `\` (que o WHATWG trata como `/`), `о` cirílico (punycode), ponto final no host, `v=` com `%2F`/`%00`/espaço/`%0A--exec`, `../`, UNC, `data:`, IP literal.
- **Aceitos e reconstruídos:** `\n` no meio (o WHATWG remove), fullwidth `ｙｏｕｔｕ.ｂｅ` (o IDNA mapeia para `youtu.be`), `#fragmento`, `v=` repetido (vale o primeiro), maiúsculas.
- A saída é **sempre** `https://www.youtube.com/watch?v=` + 11 caracteres `[A-Za-z0-9_-]`, reconstruída do zero. Nenhum texto do atacante sobrevive.

**5. `jobs.rs`**
- Todo SQL é parametrizado.
- URLs normalizadas na entrada (`create_job`, `choose_original`).
- O `busy` do `choose_original` é checado e atualizado dentro da mesma trava do banco que o worker usa, então não há TOCTOU.
- O título é cortado.
- `song_file_ok` só lê o caminho gravado no banco.

**6. Log e mensagens**
- Nenhum token ou segredo em log ou mensagem.
- A URL das ferramentas no log é pública.
- As mensagens são em pt-BR e acionáveis (sugerem "Atualizar yt-dlp" quando cabe).
