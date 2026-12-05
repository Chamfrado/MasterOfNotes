# SPEC-017 — Adicionar músicas pelo celular (rede local)

Decisão: [ADR-0006](../docs/adr/ADR-0006-lan-access.md). Contrato: [contracts.md §5](../docs/architecture/contracts.md) (API HTTP) + `ipc.ts` ("Phone access").

## SPEC
- **R1. Ligar e desligar.** Na tela Fila e em Ajustes → "Celular", o host liga o acesso.
  - O app mostra o **QR code** e a **URL em texto** (acessibilidade), com um aviso de que todos precisam estar no mesmo Wi-Fi.
  - "Gerar novo código" troca o token e derruba os celulares. Desligar fecha o servidor.
  - Vem desligado por padrão e não liga sozinho ao abrir o app.
- **R2. Rede.**
  - **Porta:** 41420; se estiver ocupada, a próxima livre até 41429 (senão, erro `lan_port_unavailable`).
  - **IP mostrado:** o da interface usada para a rede local (`UdpSocket::connect` para um IP privado, sem enviar pacote). Sem rede local: `lan_no_network`.
  - **Origens aceitas:** só IP privado, link-local ou loopback; o resto recebe 403.
- **R3. Token.** 128 bits aleatórios, em hex, na URL do QR (`?t=`). A página guarda o token na sessão do navegador e o manda em `Authorization: Bearer <token>`. É comparado em tempo constante; sem token, ou com token errado, a resposta é 401 sem detalhes. Nunca vai para o disco nem para o log.
- **R4. O que o celular faz.** A página (`mobile.html`), em pt-BR, permite:
  - ver a fila (posição, quem canta, música e estado: preparando, pronta, sem referência, precisa do clipe oficial) e quem está cantando agora;
  - buscar na **biblioteca** ou no **YouTube** (ou colar um link), digitar o nome de quem vai cantar (lembrado no aparelho) e adicionar;
  - escolher o **clipe oficial** de um karaokê: ao adicionar, quando `looksKaraoke`, ou depois, num item com `needsOriginal`.

  A página atualiza o estado a cada 2 s. Não pode remover, reordenar, tocar nem mudar ajustes.
- **R5. Limites.**
  - Corpo de até 4 KB; nome de 1 a 40 caracteres; busca de 1 a 100 caracteres.
  - Por IP: até 20 adições/min e 10 buscas no YouTube/min; o excesso recebe 429 com uma mensagem pt-BR.
  - Fila com até 100 itens.
  - URLs validadas como na SPEC-015 R4.
- **R6. Arquivos servidos.** Só `/` (= `mobile.html`) e `/assets/*` do bundle do app, pelo resolvedor de assets do Tauri, com `Content-Type` correto, `X-Content-Type-Options: nosniff` e CSP `default-src 'self'` na página. Qualquer outro caminho dá 404.
- **R7. Acessibilidade e celular (Lei 16).** Layout para telas a partir de 320 px, alvos de toque de 44 px, contraste AA, tudo operável por leitor de tela. Erros da API aparecem como texto (`role="alert"`).
- **R8. Falhas.** Sem ferramentas do YouTube no PC, a busca no YouTube some e fica só a biblioteca e o link, com uma explicação. Com o servidor desligado, a página mostra "O acesso pelo celular foi desligado no computador."

Critérios:
- **Token errado:** então `/api/state` responde 401.
- **IP público:** dado um pedido vindo de 8.8.8.8 (simulado), então a resposta é 403.
- **Corpo grande:** dado um corpo de 5 KB, então a resposta é 413.
- **Limite de taxa:** na 21ª adição no mesmo minuto, a resposta é 429.
- **Adição válida:** dado `POST /api/queue {url, singer}`, então o item aparece na fila do PC (evento) e no `/api/state`.
- **Novo código:** depois de "Gerar novo código", o token antigo recebe 401.

## PLAN
- **Agente 4:**
  - `src-tauri/src/lan.rs`: servidor HTTP mínimo (`std::net` + `httparse`; era `tiny_http` até a QA), IP local, porta, token, limites, rotas;
  - QR via `qrcode`, que gera o SVG;
  - comandos `get_lan_status`, `start_lan_server`, `stop_lan_server`, `regenerate_lan_code`;
  - as rotas chamam as funções de `queue.rs`, `jobs.rs` e `youtube.rs`.
  - Testes em porta efêmera.
- **Agente 3:**
  - `mobile.html` + `src/mobile/**`: segunda entrada no `vite.config.ts`; usa `fetch`, não `ipc.ts`;
  - cartão QR na tela Fila e em Ajustes → Celular;
  - Vitest e E2E da página com rotas `/api` simuladas pelo Playwright.
- **Agente 5:** guia (QR, firewall, o que o celular faz).

## TASKS
| ID | Tarefa | Dono | Status |
|---|---|---|---|
| T-017-01 | `lan.rs`: servidor, token, IP privado, limites, rotas da API, assets; QR; comandos; testes | Agente 4 | done |
| T-017-02 | Página do celular (`mobile.html`) + cartão QR no PC; Vitest + E2E + a11y | Agente 3 | done |
| T-017-03 | Guia: celular, QR e Windows Firewall | Agente 5 | review |

## STATUS
Criada em 2026-12-05 (coordenador).
- 2026-12-05 — **T-017-01 em andamento** (Agente 4). Pronto em `lan.rs`:
  - servidor `tiny_http` com 4 workers, nas portas 41420–41429;
  - IP da rede local via `UdpSocket::connect`;
  - token de 128 bits (`getrandom`), comparado em tempo constante (`subtle`);
  - origem: IP privado, link-local ou loopback (incluindo IPv4-mapped); o resto recebe 403;
  - corpo de até 4 KB (413) e 20 adições ou escolhas de clipe por IP por minuto (429);
  - `/`, `/assets/*` (pelo resolvedor do Tauri; `X-Content-Type-Options: nosniff`, CSP `default-src 'self'`, `Referrer-Policy: no-referrer`) e `/api/state` (com `youtubeAvailable`), `/api/library`, `POST /api/queue`, `POST /api/jobs/<id>/original` (só para jobs da fila ativa; job ocupado = 409);
  - QR em SVG (`qrcode`) e os 4 comandos.
  - **Falta:** `GET /api/search` e `GET /api/jobs/<id>/suggestions`, que esperam `youtube::search` e `jobs::suggest_original_clips` (Agente 1).
- 2026-12-05 — **T-017-01 em `review`** (Agente 4):
  - `GET /api/search` (1–100 caracteres; 10 buscas/min/IP, sugestões incluídas; sem ferramentas = 503 `tools_not_installed`);
  - `GET /api/jobs/<id>/suggestions` (só para jobs da fila ativa);
  - `AddToQueue.title` repassado ao `create_job`, e a URL é usada quando ele não vem.
  - Códigos de erro extras da API: `unauthorized` 401, `forbidden` 403, `too_large` 413, `rate_limited` 429, `busy` 409.
- 2026-12-05, Agente 3: T-017-02 em `review`. Cartão "Celular" na Fila e em Ajustes (QR como `<img>` data:, URL em texto, novo código, desligar). `mobile.html` + `src/mobile/**` como segunda entrada do Vite (o bundle não tem `@tauri-apps/*`): token de `?t=` na sessão, fila a cada 2 s, biblioteca/YouTube/link, clipe oficial, erros como `role="alert"`, 320 px e alvos ≥ 44 px. Vitest + `e2e/mobile.e2e.ts` (API simulada por `page.route`, com axe).
- 2026-12-05 — **QA independente** ([qa-v0.2.0.md](../docs/testing/evidence/qa-v0.2.0.md)) → T-018-02 (Agente 4):
  - O `tiny_http` saiu, porque o cabeçalho não tinha limite e um cliente lento travava o servidor. Entrou um servidor próprio com `std::net` + `httparse`:
    - cabeçalho de até 8 KB (431) e corpo só por `Content-Length` (411/413);
    - prazo de 5 s e `Connection: close`;
    - até 16 conexões, com accept não bloqueante.
  - As rotas de job usam `strip_prefix`/`strip_suffix`, e as rotas sem id deixaram de derrubar o app.
  - Os assets só saem se o nome existir exatamente no bundle.
  - Reteste no app real em `e2e-v0.2.0.md`.
- T-017-03 `review` (Agente 5, 2026-12-05), só o texto. Parte do celular em [16-fila-e-celular.md](../docs/user/16-fila-e-celular.md#pedir-músicas-pelo-celular):
  - ligar (tela Fila ou Ajustes → Celular), QR + endereço em texto, mesmo Wi-Fi, desligado por padrão;
  - aviso do Firewall do Windows (só Redes privadas) e perfil de rede "Rede privada";
  - o que o celular pode e não pode; sem ferramentas não há busca no YouTube; limites por minuto;
  - Gerar novo código, desligar e a mensagem do celular; resumo de segurança; porta 41420–41429.
  - Também: capítulo 12 (Rede local) e FAQ do 13 (celular não abre, Firewall em rede pública, limite).
  - ⏳ Capturas e rótulos reais (botão de ligar/desligar; textos da janela do Firewall) depois da UI em main.
- T-017-03 `review` (Agente 5, 2026-12-05), com a UI em main (e39d4cf; conferido de novo sobre 2efa051): capítulo 16, parte do celular: cartão Celular (Ligar acesso pelo celular, endereço, Gerar novo código, Desligar), página Fila do karaokê, mensagens reais (código vencido, acesso desligado, limite), Firewall descrito sem texto literal da janela. Capturas: celular-qr (QR real de endereço de exemplo, crate qrcode) e celular-pagina (360 px, /api simulado). Verificador de links: 17 páginas, 0 problemas. Mídia total: 12,2 MB.
- Agente 5, rodada final sobre main 3db6f2e (UI congelada): todas as capturas do guia regeneradas uma vez (21 grupos ✅, 63 arquivos, 12,3 MB); comportamentos da QA no guia (limite de 20 min, ao vivo/estreias, regras de troca do clipe, referência validada preservada, regras do nome, pulada fora do placar) e a aprovação de administrador do Firewall; CHANGELOG [Unreleased] escrito. Verificador de links: 17 páginas, 0 problemas.
