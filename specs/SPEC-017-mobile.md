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
  - `src-tauri/src/lan.rs`: `tiny_http` numa thread, IP local, porta, token, limites, rotas;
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
| T-017-01 | `lan.rs`: servidor, token, IP privado, limites, rotas da API, assets; QR; comandos; testes | Agente 4 | todo |
| T-017-02 | Página do celular (`mobile.html`) + cartão QR no PC; Vitest + E2E + a11y | Agente 3 | todo |
| T-017-03 | Guia: celular, QR e Windows Firewall | Agente 5 | review |

## STATUS
Criada em 2026-12-05 (coordenador).
- T-017-03 `review` (Agente 5, 2026-12-05), só o texto. Parte do celular em [16-fila-e-celular.md](../docs/user/16-fila-e-celular.md#pedir-músicas-pelo-celular):
  - ligar (tela Fila ou Ajustes → Celular), QR + endereço em texto, mesmo Wi-Fi, desligado por padrão;
  - aviso do Firewall do Windows (só Redes privadas) e perfil de rede "Rede privada";
  - o que o celular pode e não pode; sem ferramentas não há busca no YouTube; limites por minuto;
  - Gerar novo código, desligar e a mensagem do celular; resumo de segurança; porta 41420–41429.
  - Também: capítulo 12 (Rede local) e FAQ do 13 (celular não abre, Firewall em rede pública, limite).
  - ⏳ Capturas e rótulos reais (botão de ligar/desligar; textos da janela do Firewall) depois da UI em main.
