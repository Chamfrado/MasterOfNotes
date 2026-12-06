# SPEC-021 — Tela da TV (segunda janela)

Decisão: [ADR-0008](../docs/adr/ADR-0008-guide-vocal-tv-screen.md). Contrato: [contracts.md §4](../docs/architecture/contracts.md) + `ipc.ts` ("TV screen").

## SPEC
- **R1. Abrir e fechar** (Ajustes → **Tela da TV**, e um atalho na Fila):
  - `open_tv_window()` cria a janela `tv` (`tv.html`) em tela cheia no 1º monitor que não é o principal, com `focused(false)` (o teclado fica no notebook);
  - com um monitor só, erra com `single_monitor`: "Conecte a TV como tela estendida (Windows + P → Estender).";
  - com a TV já aberta, só a traz para a frente;
  - `close_tv_window()`; `tv_window_open()` → bool.
- **R2. Ciclo de vida:**
  - fechar a janela principal fecha a TV;
  - a TV fechada por qualquer motivo: aborta a execução em andamento (nada gravado; se já estava na análise da letra, grava só a afinação, regra do `abort_performance`) e emite `tv://closed`;
  - o notebook volta ao normal e avisa "A tela da TV foi fechada; a música foi interrompida.".
- **R3. Capability `tv`:** só `core:event:default` e `core:window:allow-set-fullscreen` (Lei 09). Os comandos do app são globais (o Tauri só restringe por janela os comandos de plugin).
- **R4. A janela da TV é dona da execução:**
  - o `<video>` + `startVideoSync`, a contagem regressiva e `start/sync/finishPerformance` rodam lá;
  - o Channel dos ticks (33 Hz) chega só nela;
  - a voz guia (SPEC-020) toca na TV.
- **R5. Comandos do notebook** (`tv://command`, `emitTo("tv")`):
  - `play{songId, round}`;
  - `pause`, `resume`;
  - `end` (encerra e pontua já; < 50% tocado = treino, regra atual);
  - `skip` (descarta sem gravar e vai para o próximo da fila);
  - `exit` (descarta e volta ao "entre músicas");
  - `volume{video?, guide?}`, `overlay`;
  - `skipLyricsAnalysis`.
- **R6. Status da TV** (`tv://status`, `emitTo("main")`), a ~4 Hz durante a música e a cada mudança de fase:
  - `{phase, songId, timeMs, durationMs, score, competitive, reason, videoVolume, guideVolume, outcome?}`;
  - fases: `between`, `countdown`, `playing`, `paused`, `analyzing`, `result`.
- **R7. Estados da TV:**
  - **cantando:** o vídeo em tela cheia + faixa de notas (`NoteLane`) + nota ao vivo (`PitchIndicator`) + placar (`ScoreBadge`) + linha da letra (`LyricsLine`). Os controles ficam só no notebook;
  - **analisando:** "Analisando a letra…" com o progresso;
  - **resultado:** o placar da música, só para mostrar (sem botões), mais o placar da noite (`NightScoreboard`, no modo fila). Fica 10 s na tela;
  - **entre músicas:**
    - o próximo da fila ("Próximo: <nome> — <música>");
    - a contagem de 10 s e o início automático (`startQueueItem` → `play` local);
    - o placar da noite;
    - o QR do celular, só com o servidor ligado, que acompanha `lan://changed`;
    - fila vazia → "Adicione músicas pelo notebook ou pelo celular." + QR.
  - A TV sempre usa `data-tv=on` (texto grande) e segue `reducedMotion`, que acompanha `settings://changed`.
- **R8. Notebook:**
  - com a TV aberta, todo "Cantar" (Biblioteca, Música, Resultado, Fila, Sessões) manda `play` para a TV, em vez de abrir o Player local;
  - barra remota fixa no `App` (fora do Player), enquanto a TV não estiver em `between`:
    - música, tempo e placar;
    - Pausar/Continuar, Pular, Encerrar e Sair;
    - volume do vídeo e voz guia (com a confirmação de treino da SPEC-020 R7);
    - "Pular análise da letra";
    - status anunciado numa live region.
  - a navegação continua livre;
  - enquanto a TV canta, ficam desativados, com o motivo na tela: teste de vazamento, teste de latência, captura cantada da referência, "Cantar" fora da TV e "Preparar voz guia". Eles disputariam o microfone ou a CPU.
  - `audio://error` aparece nas duas telas.
- **R9. Faixa de notas e letra no Player, com e sem TV:**
  - `NoteLane`: canvas desenhado por requestAnimationFrame a partir de `video.currentTime`, com as notas da referência e a nota cantada; o `rollLayout` sai do `Reference.tsx` para um módulo comum. Os ticks não re-renderizam a faixa (Lei 08);
  - `LyricsLine`: a linha atual (`startMs ≤ t < endMs`) e a próxima, a partir de `getLyrics`;
  - as duas seguem o modo de sobreposição atual (completo, compacto, oculto).
- **R10. Nome:** o ajuste atual "Modo TV" (`tvMode`, só texto maior) passa a se chamar "Texto grande" na interface. O campo continua `tvMode`.
- **R11. Desempenho (Lei 08):** tick → UI p95 ≤ 80 ms na janela da TV. A memória com as duas WebViews fica registrada em `docs/testing/performance-desktop.md`.

Critérios:
- **Um monitor:** dado um só monitor, então `open_tv_window` erra com `single_monitor`.
- **TV fechada:** dada a TV fechada no meio, então a execução é abortada, nada é gravado, e o notebook recebe `tv://closed`.
- **Fluxo completo:** dado o fluxo `play` → `pause` → `resume` → `end`, então a TV pontua e grava, e o notebook recebe o `outcome`.
- **Fila:** dada a fila com 2 itens, quando o 1º termina, então a TV mostra o resultado e depois o próximo com a contagem, e começa sozinha.
- **QR:** dado o servidor do celular desligado, então a TV não mostra QR; quando é ligado, o QR aparece sem recarregar.
- **Bloqueios:** dada a TV cantando, então o teste de vazamento no notebook fica desativado com o motivo.

## TASKS
| ID | Tarefa | Dono | Status |
|---|---|---|---|
| T-021-01 | Rust da janela: `open/close_tv_window`, `tv_window_open`, monitor, `on_window_event` (fechar junto; abortar a execução), `capabilities/tv.json`, `settings://changed` | Agente 1 | done |
| T-021-02 | `queue://changed` depois do `finish_performance`; `lan://changed` (start/stop/regenerar) | Agente 4 | done |
| T-021-03 | `NoteLane` + `LyricsLine` no Player (+ `rollLayout` comum) | Agente 4 | done |
| T-021-04 | E2E com 2 janelas no fake (label no `mockTauri`, `emit`/`emit_to` por `BroadcastChannel`) | Agente 4 | done |
| T-021-05 | UI: `tv.html` (Vite) + `TvApp` (4 estados), barra remota, "Cantar" → TV, bloqueios, Ajustes "Tela da TV", "Texto grande", testes + E2E | Agente 3 | done |
| T-021-06 | Guia: "Tela da TV" (Windows + P, latência no HDMI), FAQ, CHANGELOG | Agente 5 | done |

## STATUS
- 2026-12-05 — Criada (coordenador), no plano aprovado da v0.4.0.
- 2026-12-05, Agente 1: T-021-01 em `review` (em main desde 393eb22).
- 2026-12-05, Agente 1: QA v0.4.0 Q13 corrigido em `tv_window.rs` (branch `agent-1/qa-v040`). `open_tv_window` serializado por um `Mutex` (o corpo não tem `await`). Uma falha em `set_position`/`set_fullscreen`/`show` depois do `build` destrói a janela antes de devolver `tv_window_failed`. E2E real (build `e2etest`, DISPLAY5): sem a correção, duas chamadas simultâneas devolviam ok e abriam **duas** janelas `tv.html`, e fechar a principal não encerrava o app. Com a correção: as duas ok, uma janela, na TV e em tela cheia, e fechar a principal encerra (código 0). O caminho de falha depois do `build` não foi provocado (❓, só leitura).
  - **`tv_window.rs`:**
    - `open_tv_window` cria a janela invisível, move para o 1º monitor que não é o principal (em pixels físicos), põe em tela cheia, mostra e devolve o foco ao `main`. O tao sempre ativa uma janela que entra em tela cheia;
    - um monitor só → `single_monitor`;
    - já aberta → volta para a frente, e o foco fica no notebook;
    - `close_tv_window`, `tv_window_open`;
    - a escolha do monitor é uma função pura, com teste.
  - **Ciclo de vida:** `main` destruída → a `tv` também; `tv` destruída → `live::abort_performance` + `tv://closed`.
  - **Capability `tv`:** `core:event:default` + `core:window:allow-set-fullscreen`.
  - **`settings://changed`:** emitido no `settings::write`, por onde passam todas as gravações.
  - **Teste real** (build `e2etest` + CDP, DISPLAY5 em −1920), 14/14:
    - posição e tamanho 1920×1080 na DISPLAY5, tela cheia, `tv.html` carregada;
    - reabrir não duplica a janela;
    - `close_tv_window` → `tv://closed` uma vez;
    - fechar o `main` fecha a TV e encerra o app;
    - a TV não tomou o teclado.
    - Não exercitado: "o `main` com foco continua com foco". O app de teste começa sem foco (trava de foreground do Windows), e precisa de clique humano.
- 2026-12-05 — T-021-02/03/04 (Agente 4), entregues para revisão:
  - **T-021-02:**
    - `queue://changed` depois de todo `finish_performance` gravado;
    - `lan://changed` sai de `lan.rs`: ao ligar (`start_on`) e ao regenerar, com `LanInfo`; ao desligar (`Drop` do servidor), com `null`;
    - teste: `server_changes_emit_lan_changed`.
  - **T-021-03:**
    - `src/player/roll.ts`: `rollLayout`, `rollRange`, `rollY`, `rollX` e as constantes, que saíram do `Reference.tsx`;
    - `NoteLane`: canvas por rAF; os ticks são lidos de uma ref; a nota cantada é um rastro de 2 s;
    - `LyricsLine`: a linha atual e a próxima; só re-renderiza quando a linha muda;
    - sobreposição: `full` mostra as duas, `compact` só a letra, `hidden` nenhuma;
    - o encaixe no Stage (Player e TV) fica com o Agente 3, combinado com ele, porque ele refatora o `Player.tsx`.
  - **T-021-04:**
    - `mockTauri(page, spec, { label })`;
    - `plugin:event|listen/unlisten/emit/emit_to` no mock, com o filtro de alvo do Tauri: um `listen` sem alvo ouve todo `emit_to`;
    - as páginas do mesmo contexto trocam eventos por `BroadcastChannel`;
    - `window.__E2E_EMIT__` = `app.emit` do Rust (o fake usa);
    - teste: `e2e/two-windows.e2e.ts`.
- 2026-12-05, Agente 3: T-021-05 em `review` (`agent-3/work`).
  - **TV** (`tv.html` como entrada do Vite, `src/tv/TvApp.tsx`): sempre com texto grande; `reducedMotion` segue o `settings://changed`.
    - **Entre músicas:** o próximo da fila. Depois de uma música da fila, a contagem de 10 s e o `startQueueItem` na própria TV. Mais o placar da noite e o QR, que só aparece com o servidor ligado e acompanha o `lan://changed`.
    - **Cantando:** o `Stage` do Player reaproveitado, sem controles, começando sozinho.
      - Recebe os comandos por prop e reporta a ~4 Hz (`sendTvStatus`).
      - Não mexe na tela cheia (é do Rust).
      - Um `skipLyricsAnalysis` que chega antes do 1º progresso espera por ele (N7).
    - **Analisando:** igual ao Player.
    - **Resultado:** 10 s, só para mostrar, com o placar da noite no modo fila.
    - `exit` descarta; `skip` descarta e marca o item da fila como pulado.
  - **Player e TV:** `NoteLane` e `LyricsLine` (Agente 4) montados no `Stage`, com a referência e a letra ativa buscadas uma vez. Os ticks chegam à faixa por um ref.
  - **Notebook** (`src/tv/remote.tsx`):
    - `TvProvider`/`useTv`.
    - Todo "Cantar" vira `play` na TV, interceptado no `navigate` do `App` (um só ponto para Biblioteca, Música, Resultado, Fila e Sessões).
    - Barra fixa, fora do `between`: música, fase e tempo, placar, Pausar/Continuar, volume, voz guia (com a confirmação de treino), Painel, Encerrar, Pular, Sair, "Pular análise da letra". O status fica numa live region.
    - Ajustes → "Tela da TV" (abrir/fechar; mostra o `single_monitor`) e "Abrir na TV" na Fila.
    - `tv://closed` → aviso. `audio://error` → aviso também no notebook.
    - Desativados com o motivo enquanto a TV canta: teste de vazamento, teste de latência, captura cantada, "Cantar" da Fila e "Preparar voz guia".
  - **"Modo TV"** agora se chama "Texto grande" na interface.
  - **Testes:**
    - Vitest: `TvApp.test`, `remote.test`, e a faixa e a letra no `Player.test`;
    - `e2e/tv.e2e.ts` com 2 janelas (fluxo completo, bloqueios, TV fechada, fila com início automático, QR, um monitor só), com axe.
- 2026-12-05 — Agente 5 (T-021-06, `agent-5/v040-docs`): rascunho do guia pela spec, com o cap. 19 "Tela da TV" (Windows + P → Estender, latência e vazamento ao trocar a saída de som), FAQ, glossário, "Modo TV" → "Texto grande" (o arquivo `10-ajustes-e-modo-tv.md` mantém o nome, para não quebrar links) e CHANGELOG. Faltam as capturas e a conferência dos rótulos com a UI do Agente 3.
- 2026-12-05, Agente 5: T-021-06 em `review` (`agent-5/v040-docs`).
  - Rótulos conferidos com a UI em main (dfe4d0b): **Abrir na TV** (Ajustes e Fila), **Fechar a tela da TV** (só em Ajustes), barra **Controle da TV** (Painel; Sair some durante a análise; Pular fora da fila = Sair), *Aguardando o notebook para começar.*, aviso do **Cantar** com a TV ocupada, *Começa em N s*, ordem dos cartões em Ajustes.
  - Capturas novas (duas páginas, notebook + `tv.html`): `tv-entre-musicas`, `tv-cantando`, `tv-barra`, `ajustes-tela-da-tv`; `configuracoes` refeita com **Texto grande**.
  - Achado: a `NoteLane` sai com ~350 px de largura (canvas com `inset-x-8` e largura automática fica na proporção 2:1). Avisado ao coordenador; corrigido em main (4d23728). Os grupos 06, 18 e 19 foram capturados de novo depois da correção, e a faixa ocupa a largura toda.
- 2026-12-05 — Coordenador: E2E real na DISPLAY5 ([e2e-v0.4.0.md](../docs/testing/evidence/e2e-v0.4.0.md)).
  - Abrir na 2ª tela, Cantar → TV, barra remota, Encerrar e TV fechada no meio: todos ✅.
  - **R11 atendida em release:** tick → UI na TV com p95 de 32–73 ms (meta 80). A memória das duas WebViews está em `performance-desktop.md`.
  - Integrados: a correção do flaky do `tv.e2e` (o `get_queue` do fake só lê) e a faixa na largura toda (af8fb0e); depois, o `tv_window_open` no `fullSpec` (5a6c10c).
  - Achado E2 (nome da nota por cima da faixa) vai para o QA.
- 2026-12-05 — Agente 4, correções do QA v0.4.0 (`docs/testing/evidence/qa-v0.4.0.md`), em `review` (`agent-4/qa-v040`):
  - **Q1 (ALTO):** a execução tem dono. `Running.owner` guarda o label da WebView que chamou `start_performance`. Se a vaga tem uma execução de outra janela, o `start` responde `busy` ("A outra tela está usando o microfone.") e não mexe nela nem no `MicMonitor`. Uma execução da mesma janela continua sendo substituída. `sync`, `finish` e `abort` vindos de outra janela respondem `no_performance` e não mudam nada. O `abort` só cancela a análise da letra se ela é da janela que pediu. O fake (`e2e/fake-backend.ts`) segue a mesma regra pelo label da página.
  - **Q2 (MÉDIO):** fechar a TV chama `live::abort_owned_by(app, "tv")`, que só aborta uma execução da TV. Assim, um teste do notebook sobrevive ao fechamento da TV.
  - **Q17b (INFO):** `NoteLane` e `LyricsLine` agora usam `memo`, porque as props vindas do `Stage` são refs e estado.
- 2026-12-05, Agente 3: correções de UI do QA v0.4.0 (`docs/testing/evidence/qa-v0.4.0.md`) em `review` (`agent-3/qa-v040`).
  - **Q1:** o notebook fica ocupado sempre que a TV não está "entre músicas sem nada para começar": no resultado e na contagem até o próximo da fila (`TvStatus.countdownS`, contrato 351bdb4).
    - Na contagem, a barra diz "a próxima música da fila vai começar sozinha", e "Sair" cancela a contagem.
    - O `busy` do Rust aparece onde cai: na TV, via Q9; no notebook, os testes de microfone já mostram a mensagem.
  - **Q4:** a live region da barra tem só música, fase e motivo de treino; o relógio fica ao lado, fora dela.
  - **Q5:** os sliders da barra guardam o valor arrastado até o status alcançar (ou até o foco sair).
  - **Q8:** a faixa de notas fica a pelo menos 8,5rem do topo, com fundo `bg-bg/80`. Medido sem sobreposição com o painel de cima: TV 2560×1080 (faixa em 292 px, painel até 189 px) e notebook 1280×720 com Texto grande (188 px e 122 px).
  - **Q9:** a TV que falha ao começar (agora também no `start_performance`: o `Stage` remoto falha em vez de só avisar na TV) volta ao "entre músicas", e o notebook mostra o motivo uma vez.
  - **Q10:** "Preparar voz guia", "Gerar automaticamente" e "Gerar da voz" ficam desativados com a TV ocupada; um que estiver rodando é cancelado (`cancelGenerateReference`), com o motivo.
  - **Q13:** o "Abrir na TV" da Fila fica desativado durante a chamada.
  - **Q17a:** o status de ~4 Hz tem um contexto próprio (`useTvStatus`); só a barra remota re-renderiza com ele.
- 2026-12-06 — Coordenador: integrado e **publicado na v0.4.0** (tag 45970a2). Todas as tarefas `done`.
