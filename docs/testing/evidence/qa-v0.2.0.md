# QA independente — v0.2.0

- **Data:** 2026-12-05.
- **Revisor:** subagente sem contexto, só leitura, a pedido do coordenador.
- **Base:** `v0.1.7..63a7073`.
- **Escopo:** `lan.rs`, `queue.rs`, worker do `jobs.rs`, download e entrada na biblioteca, página do celular, migração 004 e a integridade da pontuação. Já tinham sido revisados antes: [security-review-v0.2.0.md](security-review-v0.2.0.md) (ferramentas) e [e2e-v0.2.0.md](e2e-v0.2.0.md) (teste ponta a ponta real).
- **Provas de conceito:** feitas numa cópia do código (`git archive`) fora do repositório.

## Achados e correção

| ID | Nível | Achado | Onde | Correção (tarefa) |
|---|---|---|---|---|
| A1 | ALTO | `GET /api/jobs/suggestions` e `POST /api/jobs/original`, sem id, fatiam `p[10..9]`: pânico, e com `panic = "abort"` o app fecha. Precisa do token. ✅ PoC | `lan.rs` | `strip_prefix`/`strip_suffix` + teste (T-018-02) |
| A2 | ALTO | O tiny_http 0.12 lê a linha do pedido e os cabeçalhos sem limite, antes do token: 512 MB numa linha levaram o processo a 1 GB. Qualquer aparelho na rede consegue. ✅ PoC | `tiny_http` via `lan.rs` | Servidor próprio com `std::net` + `httparse`: cabeçalho de até 8 KB, timeouts, `Connection: close`, teto de conexões (T-018-02) |
| M1 | MÉDIO | Sem timeout de socket: 4 clientes lentos prendem os 4 workers, a API para de responder e o "Desligar" trava no `join`. ✅ PoC | `lan.rs` | Igual à A2 (T-018-02) |
| M2 | MÉDIO | O celular troca o clipe de um job `ready`; o worker refaz tudo e uma referência `validated` vira `experimental`. ✅ PoC (status 200 → `waiting`); o resto, pela leitura do código | `jobs.rs` `choose_original`, `queue::add` | Clipe só em `needs_original`/`no_reference`; o worker nunca substitui uma referência validada (T-018-03) |
| B1 | BAIXO | O opener só permitia `github.com`, então os links do YouTube na página da música não abriam | `capabilities/default.json` | Escopo `https://www.youtube.com/watch?v=*` (6e477ae) |
| B2 | BAIXO | Nome de quem canta aceita caracteres de controle, bidi e de largura zero (falsificação no placar). ✅ PoC | `sessions.rs` `clean_name` | Recusar esses caracteres (T-018-04) |
| B3 | BAIXO | `COLLATE NOCASE` só iguala maiúsculas e minúsculas em ASCII: "érica"/"ÉRICA" viram duas pessoas. ✅ PoC | `participants` | Comparar com `to_lowercase()` (T-018-04) |
| B4 | BAIXO | Download sem limite de duração ou de tamanho (disco) | `youtube.rs` | `--match-filter "!is_live & duration<=1200"` + `--max-filesize` (T-018-03) |
| B5 | BAIXO | O worker usa uma cópia antiga do job depois de esperar o `ToolsInUse`. ❓ só pela leitura do código | `jobs.rs` | Reler o job do banco (T-018-03) |
| I1 | INFO | Um asset inexistente devolve o `index.html` com status 200, porque o resolvedor do Tauri cai nele (contraria a R6) | `lan.rs` | 404 quando o caminho não é `.html` e a resposta é `text/html` (T-018-02) |
| I2 | INFO | Um `.mp4.part` pode ficar para trás em `<biblioteca>/YouTube` | `youtube.rs` | O `resume` apaga os `*.part` (T-018-03) |
| I3 | INFO | Um round `skipped` vira `completed` se a música terminar depois | `live.rs` | Não concluir round `skipped` (T-018-04) |
| I4 | INFO | O token fica no histórico do navegador do celular | — | Aceito. "Gerar novo código" resolve |
| I5 | INFO | Com VPN de túnel completo, o QR pode apontar para o IP da VPN | `lan_ip()` | Aceito. A URL aparece em texto; o guia orienta |
| I6 | INFO | Uma busca ocupa um worker por até 20 s | `lan.rs` | Melhora com o teto de conexões da A2 |

## Verificado sem achado
- **Token:** comparado em tempo constante; 128 bits; trocado a cada vez que o servidor liga e em "Gerar novo código"; nunca aparece no log.
- **Rotas:** caminhos exatos, sem decodificar `%` (cobre `/api/../`, `%2e`, `//`, OPTIONS e HEAD). Não há CORS, e o DNS rebinding só alcança os arquivos estáticos.
- **Limites:**
  - origem: IPv4 mapeado é tratado e `X-Forwarded-For` é ignorado;
  - mapa de taxa por IP: é limpo, não cresce sem parar;
  - corpo: lido só depois do token, com teto de 4 KB.
- **Página do celular:** CSP, `nosniff`, `no-referrer` e `no-store`; sem `dangerouslySetInnerHTML`; QR por `<img>`.
- **Fila:** não toca item que não está pronto; não remove item que está tocando; limite de 100 itens dentro da transação; prioridade e retomada corretas.
- **Migração 004:** dados e ids preservados; backup `bak-v3`; CHECK e FK mantidos; NULL repetido aceito no índice único; transação com `foreign_key_check`.
- **Pontuação:** referência extraída é sempre `experimental`; o ranking oficial só conta `competitive = 1`; o placar da noite fica separado.
- **Leis:** sem `unwrap()` fora de testes; mensagens em pt-BR; sem mock em produção; sem mídia de terceiros.

## Execução
- ✅ `cargo test -p master-of-notes`: 130 passaram, 13 ignorados.
- ✅ `cargo test -p game`: 16 passaram.
- ✅ vitest: 258 passaram.
- ✅ PoCs em Rust (LAN e tiny_http).
- ⏳ Não rodou: app real, build release, Playwright e celular de verdade. Esses ficaram com o E2E e com os portões da release.

## Re-revisão do servidor novo (`std::net` + `httparse`, main 4e0fcbf)
- **Fechados:**
  - por PoC: A1, A2, M1 e I1;
  - pela leitura do código: M2, B1–B5, I2 e I3.
- **Parser:**
  - sem caminho de pânico ou `unwrap` no `lan.rs`;
  - 8192 bytes de cabeçalho são aceitos e 8193 dão 431;
  - `Content-Length` duplicado, negativo, em lista ou com overflow dá 400;
  - `Transfer-Encoding` e obs-fold dão 400;
  - sem request smuggling, porque é um pedido por conexão.
- **Achados novos:**

| ID | Nível | Achado | Correção (tarefa) |
|---|---|---|---|
| N1 | MÉDIO | Um cliente sem token ocupa as 16 vagas e o acesso pelo celular para para todos. O app não cai e nenhum dado se perde. ✅ PoC | Até 4 conexões por IP (T-018-05) |
| N2 | BAIXO | O prazo de leitura de 5 s vira ~10 s, porque o timeout é por `read`. ✅ PoC | Timeout = tempo restante (T-018-05) |
| N3 | BAIXO | Regressão do M2: adicionar um link já `ready`/`failed` com clipe recusa a adição inteira. ✅ PoC | Aplicar o clipe só quando `accepts_original()` (T-018-05) |
| — | INFO | `Content-Length` aceita `+5`/`" 5 "`; `is_format_char` não pega alguns caracteres raros | Só dígitos; mais caracteres na lista (T-018-05) |

- **Continuam abertos e aceitos:** I4, I5 e I6 (uma busca ocupa uma das 16 vagas).
