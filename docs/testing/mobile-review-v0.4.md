# Revisão da página do celular — v0.4.0

T-022-19 (SPEC-022), Agente 5, 2026-12-06, sobre `main @ 45970a2`. Este relatório é a entrada do Agente 3 (T-022-05) para a página do celular, que a [revisão de UX](ux-review-v0.4.md) não cobriu.

A página é `apps/desktop/mobile.html` → `src/mobile/` (`MobileApp.tsx`, `api.ts`), com `src/components/youtube.tsx` (busca, clipe oficial, selos). Ela conversa com o computador por `/api` (fetch), sem Tauri.

O fluxo foi percorrido como um convidado que chega à festa com o celular na mão: abrir pelo QR, digitar o nome, pedir uma música da biblioteca e do YouTube, achar a própria vez e passar pelos erros.

## Método e evidência (Lei 17)

- ✅ **Leitura do código:**
  - `MobileApp.tsx`, `api.ts`, `youtube.tsx` e `ui.tsx` (Dialog);
  - as mensagens e os limites do servidor em `lan.rs`, `queue.rs` e `sessions.rs` (`MAX_ADDS` 20, `MAX_SEARCHES` 10, `MAX_QUEUED` 100, `MAX_NAME` 40).
- ✅ **Roteiro medido no fake:** [`e2e/docs/mobile-v04.docs.ts`](../../apps/desktop/e2e/docs/mobile-v04.docs.ts), com Playwright na porta 1450.
  - **Ambiente:** `/api` simulado com `page.route`, como no `mobile.e2e.ts`; Chromium com `isMobile` e `hasTouch`, em **390×844** e **360×740**.
  - **Resultado:** 4 passed (51 s, última execução). Ele mede e registra; nunca falha por um achado.
  - **Para rodar:** `pnpm --filter desktop exec playwright test -c e2e/docs/playwright.docs.config.ts mobile-v04 --reporter=list`. Com `MOBILE_SHOTS=<pasta>`, ele grava as capturas fora do repositório.

  Saída resumida:
  ```
  [alvos] 390×844 e 360×740, em 5 estados cada (fila, título longo, YouTube, clipe, diálogo): 0 abaixo de 44 px; sobra horizontal 0 px; menor fonte 14 px
  [axe] 12 estados (6 por tela: fila, biblioteca, YouTube, clipe, diálogo, erro): 0 violações em todos
  [dobra] 360×740: o título "Na fila" começa em y=732 (altura da tela 740, página 1474)
  [dobra] 390×844: o título "Na fila" começa em y=672 (altura da tela 844, página 1394)
  [confirmação] 360×740 biblioteca: "Pronto! Bia entrou na fila." 605–629 de 740 (visível)
  [erro] 360×740 limite: "Muitos pedidos em pouco tempo…" 780–828 de 740 (FORA da tela)
  [erro] 360×740 fila cheia / nome inválido / não toca: 780–828 de 740 (FORA da tela)
  [erro] 390×844 os mesmos: 759–807 de 844 (visível, rente à borda)
  [erro] pedido sem resposta, 8 s depois: botão Adicionar DESABILITADO, mensagem: "(nenhuma)"
  [erro] desligado: fila antiga ainda na tela = true; o alerta some sozinho quando o computador volta
  [foco] depois de escolher o karaokê: BODY (nas duas telas)
  [foco] após 2 atualizações da fila: Quem vai cantar (o foco fica no campo)
  [diálogo] 360×740: 322×702, com rolagem interna; depois de um Esc com a busca preenchida, CONTINUA aberto
  [teclado] com ~45% da tela coberto: "Quem vai cantar" e "Buscar na biblioteca" ficam visíveis
  [contraste] menor: 6,39:1 (vermelho "Falhou", 14 px); 6,92:1 (artista, cinza sobre surface-2, 14 px); o resto ≥ 7,7:1
  ```

- ✅ **Leitor de tela (nomes):** a árvore de acessibilidade (`ariaSnapshot`) foi lida na fila e nos resultados do YouTube. Os campos, os rádios, a lista "Na fila (N)", a barra de progresso ("Preparo de …") e os botões "Adicionar …" / "Adicionar: …" / "Usar este clipe: …" têm nome. A exceção está no MOB-07.
- ❓ **O que não foi exercido:**
  - um celular real e um leitor de tela real (TalkBack ou VoiceOver);
  - o servidor real (`lan.rs`);
  - o teclado virtual real. A medida acima simula o teclado reduzindo a altura visível para 55 %.
  - o brilho do sol. O contraste foi calculado; o reflexo da tela não.

## Resumo

O básico está bem feito:

- **toque:** nenhum alvo abaixo de 44 px;
- **largura:** nenhuma rolagem lateral em 360 px;
- **acessibilidade:** axe sem violações em 12 estados;
- **comportamento:** o nome fica lembrado; o código sai da barra de endereço; os erros são anunciados (role=alert); a atualização a cada 2 s não tira o foco do campo; a página se recupera sozinha quando o computador volta.

Os três P1 são do que o convidado mais faz:

1. **MOB-01:** pede uma música e não vê a resposta.
2. **MOB-02:** procura a própria vez e não acha.
3. **MOB-03:** perde a conexão e lê que o acesso "foi desligado".

## Achados

### P1

| # | Achado | Evidência | Sugestão |
|---|---|---|---|
| MOB-01 | **A resposta aparece longe do botão e pode ficar fora da tela.** O sucesso e o erro de "Adicionar" saem no pé do cartão **Adicionar música**, abaixo da lista de resultados. Em 360×740, os quatro erros (limite, fila cheia, nome inválido, "não toca neste computador") ficaram em y=780–828, fora da tela. Quem toca e não vê nada tende a tocar de novo: gera pedidos repetidos ou estoura o limite de 20 por minuto. | `[erro] 360×740 … FORA da tela`; `MobileApp.tsx`, os `role=status`/`role=alert` no fim do `AddSong` | Mostrar a resposta junto ao item tocado, ou num aviso fixo no topo ou no pé da tela (mantendo `role=status`/`alert`), ou rolar até ela. |
| MOB-02 | **Não há "a sua vez".** O celular lembra o nome (`mon-singer`), mas não o usa na fila: os pedidos da pessoa não se destacam e não há "faltam N músicas". A confirmação diz só *"Pronto! Bia entrou na fila."*, sem a posição. A fila fica depois do formulário: em 360×740 o título "Na fila" começa em y=732, no pé da primeira tela. Para saber a vez, é preciso rolar e ler nome por nome. | `[dobra]`; captura 360×740 da fila; `MobileApp.tsx`, `lineup` | Na confirmação: *"Bia é a 8ª da fila."*. Marcar os pedidos com o nome lembrado ("você") e mostrar no topo *"Sua próxima: 3ª, faltam 2 músicas"* ou um atalho "Ver a fila". |
| MOB-03 | **"O acesso pelo celular foi desligado no computador." aparece para qualquer falha de rede.** O `api.ts` usa essa frase sempre que o fetch falha (status 0): Wi-Fi do celular caiu, computador dormiu, app fechado, firewall. O convidado vai pedir para "ligar" algo que está ligado. Além disso, a fila antiga continua na tela sob o alerta, sem aviso de que está velha, e o formulário segue ativo. | `api.ts`, `OFF_MESSAGE` no `catch`; `[erro] desligado: fila antiga ainda na tela = true` | Separar os casos. Sem resposta: *"Não foi possível falar com o computador. Confira se o celular está no mesmo Wi-Fi e se o app está aberto."* A frase "desligado" fica só quando o servidor disser que o acesso foi desligado, se houver como saber. Esmaecer a fila com *"Atualizada há N s"*. |

### P2

| # | Achado | Evidência | Sugestão |
|---|---|---|---|
| MOB-04 | **Um pedido sem resposta trava a página.** O fetch não tem tempo-limite. Se o computador dorme no meio de um "Adicionar", os botões "Adicionar" ficam desabilitados, sem mensagem, até a conexão cair. | `[erro] pedido sem resposta, 8 s depois: … DESABILITADO, mensagem: "(nenhuma)"` | Usar `AbortSignal.timeout` (por exemplo, 10 s) no `call()`, com uma mensagem como a do MOB-03. |
| MOB-05 | **O foco se perde ao escolher um karaokê.** Ao tocar em "Adicionar: <karaokê>", a lista dá lugar ao passo do clipe oficial e o foco vai para o `body`. Com leitor de tela, a pessoa volta ao topo da página sem saber que surgiu um passo novo. | `[foco] depois de escolher o karaokê: BODY`, nas duas telas | Levar o foco ao texto do `ClipChooser` ("… parece ser um karaokê…") ou ao campo de busca do clipe. |
| MOB-06 | **Fechar a aba exige escanear de novo, sem explicação.** O código fica no `sessionStorage` da aba (SPEC-017 R3, por segurança). Fechar a aba, ou o celular descartá-la em segundo plano, apaga o código. Ao voltar, a página diz só *"Escaneie o QR code da tela Fila do computador para entrar."*. O QR também está na TV, entre as músicas (cap. 19), e o texto não diz isso. | `api.ts`, `takeToken`; `MobileApp.tsx`, o texto sem código | Manter a regra e trocar o texto: *"Escaneie o QR code na tela Fila do computador ou na TV, entre as músicas. Se você fechou esta página, é só escanear de novo."* |

### P3

| # | Achado | Evidência | Sugestão |
|---|---|---|---|
| MOB-07 | **Botões repetidos sem nome distinto.** Cada pedido que precisa de clipe tem um botão "Escolher clipe oficial". Na lista de botões do leitor de tela, eles são idênticos. | `ariaSnapshot` da fila | `aria-label={`Escolher clipe oficial: ${item.title}`}`, como já é feito no "Adicionar …". |
| MOB-08 | **Textos e vocabulário.** | `youtube.tsx`, `jobLabel`; `api.ts` | |
| | – "Na fila de preparo", dentro da lista "Na fila", soa como a mesma fila. | | *"Esperando o preparo"* |
| | – "Falhou", com o motivo (ex.: *"O vídeo não está mais disponível no YouTube."*), não diz o que o convidado pode fazer: o celular não remove nem tenta de novo. | | No celular, acrescentar *"Peça a quem está no computador."* |
| | – Quando o erro não tem texto próprio, o fallback é *"O computador respondeu com erro N."*: não diz o que fazer. | | *"… Tente de novo em instantes."* |
| | – O vocabulário confere com o decidido: "Pronta, sem nota (treino)", "Cantando agora". | | — |
| MOB-09 | **Contraste ao sol.** Tudo passa AA. Para uma tela que fica na sala, e às vezes no quintal, vale mirar AAA (7:1) no texto pequeno. Dois tons ficam abaixo disso: o vermelho `danger` a 6,39:1 (selo "Falhou" e mensagens de erro, 14–16 px) e o cinza `muted` sobre `surface-2` a 6,92:1 (artista na lista da biblioteca, 14 px). A página é só escura (`color-scheme: dark`). ❓ O reflexo do sol sobre fundo escuro não foi medido. | `[contraste]` | Clarear `danger` e `muted` só na página do celular, ou subir esses textos para 16 px. Tema claro só se o proprietário pedir. |
| MOB-10 | **A confirmação antiga fica na tela.** *"Pronto! Bia entrou na fila."* continua visível enquanto a pessoa já busca outra música ou escolhe um clipe. Parece a resposta do pedido novo. | captura 360×740 do passo do clipe | Limpar o aviso ao trocar de origem ou buscar de novo. |
| MOB-11 | **O diálogo do clipe no celular estreito.** | `[diálogo]`; `ui.tsx`, `Dialog` | Botão de fechar no topo; `p-5` em telas estreitas; o Esc fechando também com a busca preenchida. |
| | – Em 360 px, o diálogo tem 322×702 com rolagem interna, e a única saída, "Agora não", fica no fim. Não há botão de fechar no topo. | | |
| | – O `p-8` come 64 px da largura. | | |
| | – No computador, um Esc com o campo de busca preenchido não fecha o diálogo. É o mesmo componente da tela Fila. | | |
| MOB-12 | **Resultados sob o teclado (❓).** Com o teclado aberto, os campos ficam visíveis (medida aproximada). Mas os resultados da busca aparecem abaixo do campo e, se o teclado continuar aberto depois do "Buscar", ficam embaixo dele. | `[teclado]`, aproximação | Tirar o foco do campo (`blur()`) ao enviar a busca. Conferir num celular real. |
| MOB-13 | **Espaço vazio no fim do cartão.** As áreas vazias de `role=status`/`role=alert`, somadas ao `gap-4`, deixam um vão sob "Buscar". | capturas 360×740 e 390×844 | Juntar as duas áreas numa só, ou tirar o `gap` delas quando vazias. |

## O que o guia (cap. 16) precisa explicar

Fica para depois das correções do Agente 3. Onde o texto da tela mudar, o guia cita o novo.

1. **"O acesso pelo celular foi desligado"** também aparece quando o celular perde a conexão (Wi-Fi, computador dormindo, app fechado). Até o MOB-03, o guia deve dizer isso e apontar para [O celular não abre a página da fila](../user/13-problemas-e-faq.md#o-celular-não-abre-a-página-da-fila).
2. **Achar a sua vez.** Hoje, rolar até **Na fila** e procurar o nome em negrito, pela posição. Muda com o MOB-02.
3. **Fechar a página exige escanear de novo**, e o QR também aparece na TV entre as músicas ([Tela da TV](../user/19-tela-da-tv.md)).
4. **Os selos no celular são os do computador:** apontar para [O que cada situação significa](../user/16-fila-e-celular.md#o-que-cada-situação-significa). Um pedido que **Falhou** só pode ser resolvido no computador.
5. **Limites:**
   - "nome de até 40 letras" vira **até 40 caracteres**, e o nome com símbolos estranhos é recusado (*"O nome tem caracteres não permitidos."*);
   - **Escolher clipe oficial** conta como pedido;
   - as sugestões de clipe contam como busca no YouTube (`lan.rs`, `MAX_ADDS` e `MAX_SEARCHES`).
6. **A resposta de "Adicionar"** aparece no fim do cartão (até o MOB-01). Se nada parecer acontecer, role um pouco para baixo antes de tocar de novo.

## Não é achado

- **Atualização a cada 2 s:** o foco fica no campo (medido). As chaves da lista são os ids dos pedidos, então ela não é recriada (lido no código).
- **Rede e limite:** `GET /api/state` não conta no limite de pedidos (`lan.rs`), então a atualização não estoura o limite. Um erro na atualização, que não seja falta de rede nem código inválido, é ignorado de propósito.
- **Erro 404 durante o teste:** o *"O computador respondeu com erro 404."* que apareceu numa captura foi artefato do teste. O pedido pendurado do MOB-04 escapou para o Vite quando a rota simulada foi trocada. O servidor real responde com JSON.
