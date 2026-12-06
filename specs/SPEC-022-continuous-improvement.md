# SPEC-022 — Melhoria contínua (pós-v0.4.0)

Pedido do proprietário (2026-12-06), ausente por ~12 h: testes com voz, algoritmo, caça a bugs e melhorias de interface, sempre melhorando o que der. O coordenador decide pelas leis e pelos padrões do projeto, sem esperar resposta.

## Regras do ciclo
- Cada agente trabalha só nos arquivos que possui (contracts §1), numa branch `agent-N/improve-<tema>`. O merge acontece depois da publicação da v0.4.0, com os checks de sempre.
- **Medir antes de mudar.** Toda mudança de comportamento traz um teste ou uma medição que falha (ou piora) sem ela. Nada de refatorar por gosto (Ponytail).
- **Dados de teste:** áudio sintético ou CC, nunca commitado se for de terceiros (Lei 19). Nenhum prompt de UAC ou Firewall, nenhum instalador na máquina do proprietário, e processos encerrados só pelo PID próprio.
- **Sem release nova:** o que entrar forma o candidato v0.4.1, que só é publicado com o OK do proprietário.

## Vocabulário decidido (T-022-12, coordenador, 2026-12-06)
Vale para a UI, as mensagens do Rust e o guia:
- **apresentação** = uma vez cantada (Player, histórico, resultado); **partida** só para Festa, Duelo e Desafio;
- **medidas do treino** (não "métricas de treino" nem "Métricas exploratórias");
- **medição da latência** (não "sonda");
- **atraso das notas** (não "offset"; o IPC e o código não mudam);
- **importe um arquivo (MIDI ou UltraStar)** (não "importe um MIDI");
- o cartão de Ajustes se chama **Pontuação pela letra**, como o Rust e o guia.

## TASKS
| ID | Tarefa | Dono | Status |
|---|---|---|---|
| T-022-01 | **Voz: robustez do detector de afinação.** Banco de vozes sintéticas: vibrato (5–7 Hz, ±50–100 cents), soprosa/ruído, graves masculinos (E2–A2), agudos e infantis (C5–C6), portamento, consoantes e respiração, mais ruído de sala e eco. Medir acerto em cents, erro de oitava e atraso, e corrigir o que errar. Resultado em `docs/testing/performance.md` ou num doc novo do agente. | Agente 2 | done |
| T-022-02 | **Algoritmo: sondas de justiça da pontuação.** Latência residual (±40 ms, a tolerância da âncora), vibrato, notas muito curtas, sustentação, pausas, oitava trocada, desafinação constante (+30 cents). Achar casos em que a nota fica injusta, propor e implementar a correção com teste de regressão. Formato de `scoring-review-v*.md`. | Agente 4 | done |
| T-022-03 | **Lei 09: comandos por janela.** A janela `tv` só alcança os comandos de que precisa (QA v0.4.0 Q16), via manifesto de comandos do Tauri e capabilities por janela, sem quebrar a `main`. Mais caça a bugs no código de infra (jobs, tools, update, lan) com revisão própria. | Agente 1 | done |
| T-022-04 | **Primeira experiência (UX):** percorrer o app como um usuário novo, no fake e nas capturas: instalar, biblioteca, referência, cantar, fila, TV, ajustes. Relatório de atritos (rótulo confuso, passo escondido, mensagem sem saída, contraste, teclado), com prioridade, para virar tarefas do Agente 3. Atualizar o guia no que mudar. | Agente 5 | done |
| T-022-05 | **Polimento de UI** a partir do T-022-04 e do backlog do QA. Inclui: recarregar o `Song` depois de aplicar o offset da referência, para a voz guia tocar com o `guideOffsetMs` novo (consequência do T-022-06). | Agente 3 | done |
| T-022-07 | **Acessibilidade das telas novas da v0.4.0** (TV, barra remota, cartões da voz guia): axe, teclado, foco, live regions, Texto grande. Relatório para o Agente 3. | Agente 5 | done |
| T-022-08 | **Margem do gate (SPEC-004 R4).** Detecção em voz × falsos positivos com ruído, para +4/+6/+8/+10 dB, sem enfraquecer o teste de vazamento. Implementar só se houver uma margem claramente melhor; senão, documentar a curva. | Agente 2 | done |
| T-022-09 | **Evidência com voz real do algoritmo v6** (SPEC-006, release-process passo 5): acapellas CC locais × referência extraída delas, deslocamentos de 0/±20/±40 ms, v5 × v6, viés da busca e um amador sintético. | Agente 4 | done |
| T-022-10 | **Transientes** (teclado, palmas, plosivas, batidas): quantos quadros viram voz e o efeito na nota e no vazamento. Corrigir pela causa só se relevante e sem regressão no banco de vozes. | Agente 2 | done |
| T-022-11 | **Precisão da âncora de sincronização:** medir de onde vem o erro de até 40 ms (chegada do IPC × rVFC) e reduzir (tempo de apresentação do rVFC, filtro de várias amostras), para depois baixar o `SYNC_TOLERANCE_MS`. Meta: p95 ≤ 15 ms. | Agente 4 | done |
| T-022-12 | **Mensagens de erro e aviso:** levantar todas (Rust e UI) e conferir se dizem o que aconteceu, o que fazer e se usam termos consistentes com o guia. Relatório por dono. | Agente 5 | done |
| T-022-13 | **Resiliência:** banco corrompido ou migração no meio, `settings.json` inválido, disco cheio (banco, voz guia, downloads, instalações, log), pasta da biblioteca desconectada, rotação do log. O app abre, explica e nunca perde dados em silêncio. | Agente 1 | done |
| T-022-14 | **Textos das mensagens** (`docs/testing/messages-v0.4.md`, branch do Agente 5): cada dono corrige os seus achados, com o vocabulário decidido acima. Erro técnico cru nunca chega à tela: vai para o log, e a tela mostra o texto do app com a saída. | Agentes 1–4 | done |
| T-022-15 | **README e primeira página do guia** para quem chega pelo GitHub (proposta em `README.proposta.md`; o coordenador integra). | Agente 5 | done |
| T-022-16 | **Roteiro de teste com voz para o proprietário** (~20 min): exercícios com o esperado, tabela a preencher, comparação com `scoring-review-v6.md`. | Agente 5 | done |
| T-022-17 | **Rascunho do CHANGELOG da v0.4.1** (proposta; o coordenador integra), em linguagem de usuário, com o efeito do algoritmo 6 nas notas. | Agente 5 | done |
| T-022-18 | **Componentes acoplados à afinação:** hoje ritmo e sustentação só contam quadros afinados, e meio tom constante cai para ~31 no Normal. Estudar crédito parcial perto do tom, sem a trapaça ganhar (sondas `e1_*`); implementar só se houver um ponto claro. | Agente 4 | done |
| T-022-19 | **Página do celular:** UX e acessibilidade em viewport de celular (QR → nome → buscar/adicionar → fila → erros), alvos de toque, teclado virtual, contraste. Relatório para o Agente 3. | Agente 5 | done |
| T-022-06 | **Q12: offset da voz guia de clipe.** Quando o offset de uma referência que veio de karaokê + clipe é corrigido à mão, `guide_offset_ms` acompanha a mesma diferença. Só nesse caso: na biblioteca e no YouTube com voz, a voz guia já está alinhada ao vídeo. Exceção de dono: `reference.rs::set_offset` (do Agente 1). | Agente 2 | done |
| T-022-20 | **Voz guia e separação com voz real:** acapellas CC + mistura sintética (acompanhamento gerado em código). Medir notas falsas do vazamento de instrumento no "Gerar da voz"/`transcribe` e a deriva do guia AAC em 4 min contra o vídeo (meta ≤ 30 ms). Corrigir pela causa só se errar, sem regressão no banco de robustez. | Agente 2 | done |
| T-022-21 | **Guia × mensagens de erro novas:** para `disk_full`, `db_corrupt` (cópia `bak-vN`), `song_file_missing` e as variantes do `analysis_failed`, o cap. 13 explica o que fazer com o texto exato do Rust; depois, revisar o cap. 13 pela ótica de quem busca o texto da mensagem. | Agente 5 | done |
| T-022-22 | **Duelo, Festa e placar da noite com o v6:** desempates, médias e placar justos e determinísticos (empate exato, treino misturado na rodada, partida que atravessa a atualização com notas v5 + v6). Testar o que faltar; corrigir só se errar. | Agente 4 | done |
| T-022-23 | **Conferência do release por script** (`apps/desktop/src-tauri/scripts/verify-release.mjs`): arquivos, versões, `latest.json`, assinatura minisign real e conteúdo do instalador (7-Zip, sem executar); portão 9 do `release-process.md`. | Agente 1 | done |
| T-022-24 | **Regressão de ponta a ponta do v6:** áudio sintético pelo caminho do microfone (sem cpal) através da `Session` (âncora, latência, busca de sincronia, tom do cantor), comparado com o `Scorer` direto. | Agente 4 | done |
| T-022-25 | **Wake único + teste de fumaça do updater** (pacote assinado por chave de teste gerada na hora, servidor em 127.0.0.1, sem instalar): aceita só a assinatura certa, recusa outra chave, outros bytes e versão trocada. | Agente 1 | done |
| T-022-26 | **Reflow e zoom (WCAG 1.4.10/1.4.4):** telas do notebook em 1280×720, 1024×640, zoom 200% e Texto grande; corrigir cortes e sobreposições, teste e2e de viewport estreito. | Agente 3 | done |
| T-022-27 | **Fila do YouTube com rede ruim:** queda, servidor parado e app fechado no meio do download (yt-dlp real contra servidor local); mensagem certa para conexão caída/lenta, sem parcial em `downloads/`, "Tentar de novo" limpo. | Agente 1 | done |
| T-022-28 | **Pitch com ruído de ventilador/ar-condicionado e eco de sala pequena** (sintético: tonal 50/60 Hz e harmônicos + banda larga): detecção, oitava e falso positivo como no `pitch-robustness.md`; corrigir só se errar. | Agente 2 | done |
| T-022-29 | **Auditoria do instalador sem instalar** (7-Zip): só app + 2 recursos + plugins do NSIS, nenhum `.pdb`, fixture ou chave; dois itens novos no `verify-release.mjs`. | Agente 1 | done |
| T-022-30 | **Apagar notas de um trecho** na revisão da referência (notas falsas da separação): marcar início/fim, confirmar a contagem, desfazer até salvar; `set_reference_notes` (contracts §4). UI: Agente 3; Rust: Agente 1. | Agentes 1 e 3 | done |
| T-022-31 | **Lacuna do driver no `capture.rs`** (diagnóstico): logar, atrás do `MON_ANCHOR_LOG`, a lacuna por pacote a partir do `InputCallbackInfo::timestamp().capture` do cpal; correção só depois do log real. | Agente 2 | done |
| T-022-32 | **Revisão independente de correção** dos lotes 2/3 do A3 e do reflow (bugs reais: estado, efeitos, timers, foco, teclado). | Agente 4 | done |
| T-022-33 | **Revisão independente dos diffs Rust do ciclo** (A1 watcher/yt_error/wake/verify-release; A2 refactors): 3 achados no A1, corrigidos (corrida do rearm × troca de pasta, watcher com erro, WARNING antes do ERROR). | Agente 4 | done |
| T-022-34 | **Extremos de tessitura de ponta a ponta:** baixo/soprano 2–3 oitavas da música, troca de oitava na frase; ≥ 98 no Normal, trapaças sem ganho; teste novo para o `fold_to` da mediana. | Agente 2 | done |
| T-022-35 | **Instância única** (`tauri-plugin-single-instance`): a 2ª instância apagava o `downloads/` e reabria o job da 1ª; agora foca a janela da 1ª e sai. | Agente 1 | done |
| T-022-36 | **Orçamento de CPU** em 1 núcleo e prioridade baixa: análise ao vivo 1,5–3,2% de um núcleo; `finish` 0,27–1,28 s numa música de 5 min com 1000 notas. | Agente 2 | done |
| T-022-37 | **Atualização do banco desde cada versão publicada** (0.1.0 … 0.4.0): sem perda, `bak-vN` idêntico, rankings filtram pela versão. | Agente 1 | done |
| T-022-38 | **Atraso do feedback ao vivo da afinação** (mediana centrada): estudo de uma "nota provisória" para a UI, sem mudar produção. | Agente 2 | done |
| T-022-39 | **Âncora no app real com `MON_ANCHOR_LOG=1`**: build `e2etest`, vídeo sintético de 62 s, 6 execuções via CDP só na janela principal, sem LAN; carga da máquina anotada. Resultado vai ao Agente 4, que decide a tolerância (40 ou 20 ms). | Agente 1 | done |
| T-022-40 | **Passeio de "primeira noite"** contra o fake: da biblioteca vazia à fila pelo celular, em 1280×720, 200% de zoom e só pelo teclado; atrito listado por prioridade, P1 e P2 baratos corrigidos com teste. | Agente 3 | doing |
| T-022-41 | **Histerese de oitava só na tela** (achado do T-022-38): um salto de ~oitava no `sungMidi` do tick volta para a oitava do último ponto mostrado, salvo se o tick seguinte confirmar. Pontuação intacta (golden 33/33); picos de oitava de 6–12/min para 0–2/min nas vozes reais. | Agente 2 | done |
| T-022-42 | **Voz baixa e ruído de notebook**: vozes a1–a4 com ruído sintético de sala/ventilador (SNR 20/10/5 dB) e ganho −20 dB; queda do placar, falsas notas no silêncio, momento do aviso de microfone. Só estudo + propostas com prova; sem mudar a pontuação no v6. | Agente 2 | done |
| T-022-43 | **Pacotes e relógios de drivers reais** no mic-path: tamanhos 441/480/512/1024 e alternados, 44,1/48/96 kHz, entrega em grupos, relógio do dispositivo ±0,1%; e o MON_ANCHOR_LOG sem a linha por pacote. | Agente 4 | done |
| T-022-44 | **Portão robusto e mais curto**: o vitest tolera a máquina carregada (início do worker) e a medição de `isolate: false` (−116 s?) só se os resultados forem os mesmos. | Agente 1 | doing |
| T-022-45 | **Teste de voz depois da calibração** (achado do T-022-42): o aviso de voz baixa nunca aparecia (ninguém chamava `check_voice`) e o `Noisy` absoluto errava para os dois lados. Agora há um teste de ~5 s cantando, com aviso quando a folga p90 da voz − piso fica abaixo de 18 dB; o `Noisy` sai. Feito por: A2 `calibration.rs`; A1 command `check_voice` em `mic.rs`; A4 fake; A3 Mic; A5 guia. | Agentes 1–5 | doing |
| T-022-46 | **Revisão do performance.rs** depois de burst-anchor, mic-drivers e octavehold. Achado corrigido: um 2º sync só confirma o salto se concordar (≤ RESYNC_MS) com o deixado de lado. Antes, uma parada do driver de 250–500 ms reiniciava a âncora no contador parado (~0,5 s pontuado fora do tempo). | Agente 2 | review |
| T-022-47 | **CHANGELOG e README em linguagem simples** (revisão do Agente 5, aplicada pelo coordenador): sem repetição dos 40 ms e do ranking; itens visíveis que faltavam (Festa, YouTube, janela baixa). | Agentes 5 e 0 | done |
| T-022-48 | **Revisão cruzada** do Agente 4 no Reference.tsx/stretch.ts, no single-instance, no set_reference_notes e no OctaveHold. Achados do Reference passados ao Agente 3 (uma regra só de salvar, disabled no salvar, "Desfazer" distintos); o resto sem defeito. | Agente 4 | done |
| T-022-49 | **Varredura de mutações no crate game** (Festa, Duelo, Desafio, placar da noite, retomada): os sobreviventes que são regra real ganham teste, sem mudar comportamento. | Agente 4 | doing |
| T-022-50 | **Guia pelo teclado e pelo leitor de tela** nos caps. 04–06. | Agente 5 | done |
| T-022-51 | **FAQ da v0.4.1**: ranking recomeçou, nota mudou cantando igual, outro tom, falhas de áudio, 2ª abertura. | Agente 5 | done |
| T-022-52 | **Ruído que muda** (conversa/TV com as vozes a1–a4 e fala sintética): voz falsa com o gate +10 e +6, a queda do cantor, o aviso de 18 dB. Evidência para o v7 com o dono. | Agente 2 | doing |

## STATUS
- 2026-12-06 — Criada (coordenador). Agentes 1, 2, 4 e 5 começam em branches. O merge fica para depois da v0.4.0.
- 2026-12-06 — T-022-06 em review (Agente 2, `agent-2/improve-guide-offset` @ 38c1c19).
  - O gancho fica no comando `set_reference_offset`, e não no `set_offset`, que o job também chama: assim a voz guia não se desloca duas vezes.
  - Teste: `the_clip_guide_follows_a_manual_offset_correction`.
  - Aceita pelo coordenador; entra em main depois da v0.4.0.
- 2026-12-06 — T-022-01 em review (Agente 2, agent-2/improve-pitch). Banco sintético de 18 cenários em `crates/audio-engine/tests/robustness.rs`; detalhes em [pitch-robustness.md](../docs/testing/pitch-robustness.md).
  - **Defeito:** voz soprosa lida uma oitava abaixo. O YIN caía no mínimo global da CMND em 2τ ou 3τ.
  - **Correção:** no fallback, vale o 1º vale com CMND ≤ 1,5 × o mínimo global.
  - **Antes → depois:**

    | Medida | Antes | Depois |
    |---|---|---|
    | Erro de oitava, soprosa (HNR 8 dB) | 18,3% | 0% |
    | Erro de oitava, muito soprosa (HNR 3 dB) | 56,7% | 0% |
    | Erro de oitava, ruído SNR 10 dB | 1,0% | 0,5% |
    | Saltos de oitava em 4 acapellas CC locais | 579 | 492 (−15%) |
    Os outros cenários não mudam.
  - **Pontuação:** `ALGORITHM_VERSION` 5 → 6. O golden `e1_trill_100` vai de 26,5 para 27,1; os outros 13 não mudam.
  - **Limite registrado:** com SNR de 10 dB, quem corta é o gate (piso + 10 dB, SPEC-004 R4), não o detector.
- 2026-12-06 — T-022-06 em review (Agente 2, agent-2/improve-guide-offset @ 38c1c19).

- 2026-12-06 — T-022-02 em review (Agente 4, `agent-4/improve-scoring`; contém `agent-2/improve-pitch` @ c9810d1). Relatório: [scoring-review-v6.md](../docs/testing/evidence/scoring-review-v6.md).
  - **Sondas** (9): latência ±40 ms, vibrato largo, notas curtas, sustentação, respirações, oitava, +30 c, escala por nível e custo do `finish`.
  - **ALTO, corrigido:** o desvio de sincronia da execução (até 40 ms, constante) custava até 27 pontos ao cantor perfeito em notas de 120–200 ms, e era a maior fonte de variação da mesma voz entre execuções. Agora o `finish` usa o melhor deslocamento em bloco de até ±40 ms (`SYNC_TOLERANCE_MS`, ligado ao `RESYNC_MS`). Resultado: perfeito 100 em qualquer desvio, e o profissional na frase varia 1,4 pontos em vez de 7,2.
  - **Notas que mudam** (mesma versão 6 do Agente 2): `delay_200` 73,1 → 79,8; `hold_previous_150` 72,6 → 81,9; `early_400` 68,1 → 70,6; `e1_trill_100` 26,5 → 27,3 (as duas mudanças juntas). Os exploits E1 seguem ≤ 50.
  - **Registrados, sem mudança:** vibrato de ±120–130 c (78/58, conflita com a meta E1), respiração e diminuendo no fim da nota.
  - **Pendente de decisão:** o passo 5 do `release-process.md` pede evidência de voz real para mudar a pontuação.
- 2026-12-06 — T-022-09 em review (Agente 4, mesma branch): evidência com voz real do v6, em [scoring-review-v6.md](../docs/testing/evidence/scoring-review-v6.md), seção "Voz real". Quatro acapellas CC locais, com referência gerada da própria voz (`song_analysis::transcribe`).
  - **Estabilidade:** com desvios de 0, ±20 e ±40 ms, a mesma voz varia 4,4–6,6 pontos no v5 e 0–1,3 no v6. O viés com desvio 0 vai de 0 a +1,3.
  - **Quem canta mal:** quem erra notas ganha 0,0. Quem entra sempre 150 ms atrasado ganha 6–7 pontos: é o custo conhecido, porque 40 ms do atraso viram sincronia.
  - **`pitch` no deslocamento escolhido:** fica abaixo do 0 em 2 de 44 casos (−0,005 e −0,003), trocas pequenas e não empates. Mantida a escolha pelo total.
- 2026-12-06 — T-022-11 em review (Agente 4, `agent-4/improve-anchor`). Relatório: [sync-anchor.md](../docs/testing/evidence/sync-anchor.md).
  - **Medido no Chromium:**
    - o `currentTime` do evento `play`, que hoje vira âncora, fica 58–91 ms à frente do quadro na tela, porque o vídeo começa 65–97 ms depois do evento;
    - o `mediaTime` do rVFC fica sempre +1 quadro à frente, com faixa de 2 ms.
  - **Causa:** a primeira amostra virava âncora e ficava até a música acabar se o erro fosse menor que 40 ms. No modelo (IPC, bloco do microfone, deriva), a âncora errava até 22 ms no p95, e o nível variava até 35 ms entre execuções.
  - **Correção, sem mudar IPC nem JS:**
    - a âncora segue a mediana das últimas 8 sincronias periódicas;
    - a amostra do evento é provisória;
    - um salto acima de 40 ms gera âncora nova na hora.
  - **Resultado no modelo:** p95 de 3,3–5,1 ms e nível entre execuções de 1,5–4,5 ms. Meta de 15 ms atingida.
  - **Próximo passo, para decidir:**
    - separar o `SYNC_TOLERANCE_MS` (15–20 ms) do `RESYNC_MS` (40 ms);
    - confirmar no app real e com as acapellas;
    - isso pede `ALGORITHM_VERSION` 7, então fica fora deste ciclo.
- 2026-12-06 — T-022-14, parte do Agente 4 (`agent-4/improve-messages`): MSG-30, 31 e 32 corrigidas.
  - **MSG-30:** a falha do microfone vai para o log com o texto do driver. A tela mostra o texto do app com a saída: ao abrir, "Conecte-o ou escolha outro na tela Microfone"; no meio da música, "Confira o cabo e se o Windows libera o microfone…".
  - **MSG-31 e MSG-32:** os textos apontam para a tela Microfone, e "(ou use fones)" saiu.
  - **Falta no guia (Agente 5):** `docs/user/06-cantar.md`, `13-problemas-e-faq.md`, `17-pontuacao-pela-letra.md` e `e2e/docs/capture.docs.ts` ainda citam os textos antigos.
- 2026-12-06, Agente 1: T-022-03 em `review` (`agent-1/improve-hardening`).
  - **Comandos por janela (Lei 09, QA Q16):** o `build.rs` lê o `generate_handler!` (a única lista), declara o `AppManifest` e gera o conjunto `main-window` (todos os comandos, gitignored). O `capabilities/tv.json` libera os 15 comandos que o `TvApp` + `Stage` chamam (levantados pelo bundle tree-shaken de `src/tv/main.tsx`). Da TV, o `update_settings` só aceita `videoVolume` e `feedbackOverlay`. E2E real (build `e2etest`, DISPLAY5): 19/19. O fluxo da TV continua funcionando (play, `tv://status`, end, execução gravada); os 8 comandos proibidos são recusados; a `main` mantém tudo. No build sem a mudança, a TV executava `delete_all_guide_vocals` e `rescan_library`. Comando novo que a TV precise: uma linha `allow-<nome>` no `tv.json`.
  - **Caça a bugs (3 revisões só de leitura, cada achado conferido no código):**
    - yt-dlp imprimia o caminho no código de página ANSI: num perfil com acento (`C:\Users\João`), todo download do YouTube falhava no fim. Reproduzido offline com o yt-dlp 2026.10.26 (byte `E3` sem a correção, `C3 A3` com `--encoding utf-8`). Corrigido, com teste.
    - Um job cortado depois de gravar a referência (app fechado durante a letra ou a voz guia) voltava a separar o instrumental da própria música: "Este vídeo é de karaokê" numa música pronta, ou referência e voz guia ruins. Sem clipe para alinhar, a referência ativa agora fica. Teste.
    - "Remover" deixava `tools.new`/`tools.old` (~140 MB) e pastas antigas do modelo de fala (~232 MB). Agora apaga as sobras. Testes.
  - **Segunda rodada (pedido do coordenador):**
    - 26590b3: o `add_to_library` move o vídeo sem a trava do banco. A consulta e a gravação continuam com a trava; a cópia entre volumes e o hash ficam fora dela. Teste determinístico com o mover injetado (`the_database_is_free_while_the_file_moves`): outro thread consegue a trava durante o move. Sem a correção, o teste falha.
    - 80b90bd: "Tentar de novo" numa música do caminho com voz (tem voz guia, a biblioteca guarda o instrumental), sem clipe, não separa mais o instrumental. O job termina `needs_original` com uma mensagem que explica e pede o videoclipe. Se a voz guia foi apagada, volta ao comportamento antigo. Teste: `retry_of_an_instrumental_asks_for_the_clip`.
  - **Baixos, registrados sem ação:**
    - `update_yt_dlp` deixa versão e hash antigos se o `--version` falhar logo depois da troca do exe;
    - uma remoção parcial (arquivo preso) é relatada como "em uso, tente de novo", e tentar de novo resolve;
    - há uma janela de milissegundos em que um clipe escolhido logo que o worker pega o job é ignorado (o job termina `needs_original`, e escolher de novo resolve).
- 2026-12-06, Agente 1: T-022-13 e a parte do Agente 1 na T-022-14 em `review` (`agent-1/improve-resilience`). Cada cenário teve um teste que reproduz; a correção veio só onde faltava.
  - **Banco danificado:** arquivo com lixo ou truncado → `db_corrupt`, com o caminho, "nada foi apagado", como restaurar a cópia `.bak-vN` mais nova (quando existe) e como começar do zero. O arquivo nunca é tocado (`quick_check` na abertura). E2E real (build `e2etest`, banco com lixo): o app abre, a Início mostra a explicação, e o arquivo continua igual.
    - Um `-wal` órfão ou com lixo é ignorado pelo SQLite; ficou um teste de regressão.
    - Uma migração que falha no meio desfaz só a versão que falhou e diz onde está a cópia.
    - Restaurar pelo próprio app (botão) fica como proposta, porque precisa de UI.
  - **Ajuste ilegível:** não há `settings.json`, os ajustes são linhas no SQLite. Uma linha que não é JSON, ou que tem outro tipo (gravada por uma versão nova), fazia todos os ajustes falharem. Agora essa chave volta ao padrão (com log), e a linha fica como está.
  - **Disco cheio:** `io::Error` StorageFull (Windows 112/39), `SQLITE_FULL` e o stderr do yt-dlp/ffmpeg ("No space left on device", "Errno 28", "There is not enough space on the disk") viram `disk_full` "O disco está cheio. Libere espaço e tente de novo."
    - O SQLite desfaz a instrução (teste com `max_page_count`).
    - O download usa um writer injetado (`write_capped`), testado com ENOSPC; quem chama apaga o staging.
    - A voz guia é do Agente 2 (`a_failed_encode_writes_nothing` já existe).
    - O log é do plugin (❓: não testado com disco cheio).
  - **Disco externo desconectado:** o vídeo falha, e o Player (notebook ou TV) mandava `playable = "no"`. A música ganhava "Formato incompatível", com o "Cantar" desligado, mesmo depois de o disco voltar. O `update_song` agora recusa com `song_file_missing` ("conecte o disco e tente de novo"). A mensagem de pasta não encontrada também diz o que fazer.
  - **Log:** não crescia para sempre, mas o padrão do plugin (40 KB, KeepOne) apagava o arquivo inteiro a cada rotação. Agora são 1 MB + 3 arquivos datados.
  - **Mensagens (T-022-14):**
    - MSG-01/03/10: `io::Error` por tipo, sem o texto do Windows; uma função para a pasta de dados (`error::data_dir_err`); os erros internos terminam com o que fazer.
    - MSG-02: microfone por tipo, sem o texto do cpal (vale também para o `performance.rs`, MSG-30).
    - MSG-04 a 11: textos ajustados.
- 2026-12-06 — T-022-04 em review (Agente 5, `agent-5/improve-ux`).
  - Relatório em `docs/testing/ux-review-v0.4.md`: 21 atritos (6 P1, 6 P2, 9 P3), nenhum que bloqueie. Os P1 tratam de preparação, referência, sair sem salvar e instalação do modelo.
  - Os achados viram as tarefas do T-022-05.
  - O guia já ganhou a dica de ordem da preparação. O resto do guia muda depois do T-022-05.
- 2026-12-06 — T-022-07 em review (Agente 5, `agent-5/improve-ux`). Acessibilidade das telas novas da v0.4.0 em `docs/testing/a11y-v0.4.md`: 7 achados (3 P1, 1 P2, 3 P3). Os P1: foco escondido sob a barra da TV (WCAG 2.4.11) e foco perdido quando a barra ou o cartão da voz guia trocam de conteúdo. O roteiro que reproduz é `e2e/docs/a11y-v04.docs.ts`. Falta a linha do T-022-07 na tabela (coordenador).
- 2026-12-06 — T-022-12 em review (Agente 5, `agent-5/improve-ux`). Mensagens de erro e aviso em `docs/testing/messages-v0.4.md`: 288 textos do Rust e 130 da UI lidos, e 38 achados separados por dono (A1 11, A2 7, A4 8, A3 12). Os P1: texto técnico cru (separação, microfone, arquivo, `play()`), dois lugares errados ("teste de vazamento (Ajustes)", "Pontuação pela letra") e o vocabulário apresentação × partida. Só leitura de código.
- 2026-12-06 — T-022-15 em review (Agente 5, `agent-5/improve-ux`). Proposta do README da raiz em `README.proposta.md` (o README é do coordenador): o que o app faz em 3 linhas, requisitos, instalar, primeira música em 5 passos e "O que ele não faz"; tabela de recursos e índice do guia com as páginas 17–19. Primeira página do guia (`docs/user/README.md`) com a mesma abertura, a ordem biblioteca → referência → microfone e "O que o app não faz". Links conferidos (22 arquivos, 0 problemas).
- 2026-12-06 — T-022-16 em review (Agente 5, `agent-5/improve-ux`). Roteiro de teste com voz do v6 em `docs/testing/voice-test-script.md`: 10 exercícios em cerca de 20 min (escala, 3 apresentações seguidas, vibrato, meio tom acima, oitava, murmúrio e voz soprosa, TV, voz guia, vazamento sem fones), cada um com o esperado; tabela a preencher e onde comparar no `scoring-review-v6.md`. Só a Música de teste ou músicas do proprietário, sem nomes (Lei 19).
- 2026-12-06 — T-022-17 em review (Agente 5, `agent-5/improve-ux`). Rascunho do `[Unreleased]` da v0.4.1 em `CHANGELOG.proposta.md` (o CHANGELOG é do coordenador): algoritmo 6 em linguagem de usuário, o que acontece com as notas antigas (conferido no código: o histórico guarda a versão, o ranking filtra por ela e o placar da partida e o da noite não filtram), voz guia de clipe, TV com menos poderes e quatro correções de T-022-03.
- 2026-12-06 — T-022-19 em review (Agente 5, `agent-5/improve-ux`). Revisão da página do celular em `docs/testing/mobile-review-v0.4.md`, medida no fake em 390×844 e 360×740 (`e2e/docs/mobile-v04.docs.ts`, 4 passed): alvos ≥ 44 px e axe sem violações em todos os estados; 13 achados para o Agente 3 (P1: resposta do Adicionar fora da tela, sem "a sua vez", "acesso desligado" para qualquer falha de rede) e 6 pontos para o cap. 16 do guia.
- 2026-12-06 — T-022-05, lote 1 (P1 de UX e de a11y) em review (Agente 3, `agent-3/improve-ux`).
  - UX-01 a UX-06 (`docs/testing/ux-review-v0.4.md`), A11Y-401/402/403 e 407 (`a11y-v0.4.md`), mais o recarregar do `Song` depois de salvar o atraso das notas (T-022-06).
  - Sem mudança de Rust nem de contrato. O valor `experimental` do IPC continua; só o texto mudou ("a conferir").
- 2026-12-06 — T-022-18 em review (Agente 4, `agent-4/improve-coupling`). Relatório: [scoring-review-v6.md](../docs/testing/evidence/scoring-review-v6.md), seção "Ritmo e sustentação no tom do cantor".
  - **Adotada a opção B:**
    - a nota é pontuada de novo no tom do cantor (a mediana do erro);
    - ritmo e sustentação ficam com `max(R, w·R_tom)`, com `w = rampa(|desvio|, T_full, 200 c) · rampa(P_tom, 0,7, 0,4)`;
    - a afinação não muda.
  - **Resultado no Normal:**
    - meio tom constante: sintético 31–33 → 50–51; voz real 29–39 → 37–51;
    - todas as trapaças ficam idênticas ao v6 (E1, sirene, nota fixa, murmúrio, fala ritmada).
  - **Rejeitada a opção A** (rampa larga): os E1 sobem de 6 a 20 pontos.
  - **Golden:** só o `plus_75_cents` muda (51,7 → 66,8), dentro da versão 6.
  - **SPEC-006 A4 (c):** "+90 c ≤ 40" deixa de valer, e os testes passam a pedir +100 c entre 45 e 55. A SPEC-006 e o `scoring-accuracy.md` ficam com o coordenador.
- 2026-12-06 — Agente 0: integrados no candidato da v0.4.1 (main) T-022-01/02/03/06/08/09/10/11/13/18 e as revisões do Agente 5 (04, 07, 12, 15, 16, 17, 19). T-022-05 segue em lotes (lote 1 integrado; lotes 2 e 3: UX P2/P3, A11Y-404..406, MSG-40..51, MOB-01..13). T-022-14 falta a parte da UI (lote 2 do Agente 3). Algoritmo v6 e A4(c) revisada na SPEC-006.
- 2026-12-06 — Agente 0: texto do guia do lote 1 do A3 integrado (Agente 5, 29ca500); README e CHANGELOG [Unreleased] conferidos contra as telas. T-022-21 atribuída ao Agente 5.
- 2026-12-06 — Agente 4 (`agent-4/improve-sync`):
  - **Ajustes pedidos pelo coordenador:**
    - `performance.rs` usa `mic::audio_err`;
    - o fake do UltraStar dá o texto atual do `ref_err`;
    - na tela, "sonda" vira "medição da latência" e "métricas de treino" vira "medidas do treino";
    - textos da MSG-33 e da MSG-34 com saída.
  - **Tolerância de sincronia:** o harness parametrizado está pronto (seção nova no `scoring-review-v6.md`).
    - 1ª medição: com um resíduo de ±10 ms, 20 ms mantém a voz real variando 0,1–0,3 (igual a 40), e o ganho de quem atrasa sempre cai cerca de 30 %.
    - 15 ms é igual a 20 ms, por causa dos passos de 10 ms.
    - A decisão espera o resíduo medido no app real.
  - **M1 (SPEC-006):** o caso aparece na voz real, mas a correção sugerida dá à trapaça aleatória do E1 cerca de 1/3 do ganho do ornamento (54,5 sem margem, acima do limite de 50). Na voz real, o ganho é de 0,1 a 2,4. Sem mudança; curva documentada.
- 2026-12-06 — T-022-11, instrumentação (Agente 4, `agent-4/anchor-log`): com `MON_ANCHOR_LOG` no ambiente, o `Session::sync` loga cada sincronia periódica e, no fim da execução, um resumo.
  - **Linha por sincronia:** `video_ms`, `mic_ms`, offset bruto, mediana da janela e offset da âncora em uso, mais as marcas `restart` e `reanchor`.
  - **Resumo:** número de sincronias, mediana, p5, p95 e faixa do offset bruto, reinícios e reancoragens.
  - Sem a variável, nada muda. Teste: `anchor_report_counts_restarts_and_reanchors`.
- 2026-12-06 — Agente 0: integrados o lote 2 do A3 (UX P2/P3, A11Y-404..406, MSG-40..51), o log da âncora do A4 (`MON_ANCHOR_LOG`), os textos do A4 (mic via `audio_err`, "medição da latência", MSG-33/34) e o T-022-21 do A5. Gate anterior (b9b3837): `pnpm check` exit 0 (vitest 333), Playwright 189 passed, 1 skipped.
  - **Âncora no app real** (build release e2etest de 5449f1b, música CC de 60 s, referência sintética, treino; métrica = `video.currentTime·1000 − feedback.tMs` na chegada do tick): mediana por execução, janela principal, 6 execuções, entre 59,8 e 84,8 ms (faixa de 25 ms); TV, 4 execuções, entre 83,5 e 116,4 ms (faixa de 33 ms). ⚠️ CPU em 87% com os builds dos agentes: o nível absoluto não serve para comparar com a v0.4.0 e não separa a âncora da entrega. `SYNC_TOLERANCE_MS` fica em 40. ⏳ Nova rodada com `MON_ANCHOR_LOG=1` em CPU calma.
- 2026-12-06, Agente 1 (`agent-1/improve-watcher`):
  - **Disco externo que volta:** o watcher não se rearmava, nem com a pasta ausente na abertura (a restauração parava no scan que falhou) nem com o disco desconectado durante o uso (o watcher fica preso no volume que sumiu). Agora a thread da restauração confere a cada 5 s se a pasta voltou e, nesse caso, reescaneia e arma um watcher novo. Teste `the_library_rearms_when_its_folder_comes_back`, que falha sem a correção. E2E real (build `e2etest`): pasta ausente na abertura e religada com o app aberto → a música adicionada no meio aparece, e uma música nova é vista pelo watcher novo (7/7).
  - **/ponytail-audit do src-tauri** (3 revisões só de leitura; cada corte conferido nos chamadores): −38 linhas nos meus arquivos, sem mudança de comportamento, testes verdes. O E2E real da TV/ACL foi repetido no mesmo build: 19/19.
    - `lyrics::shift` reusa `offset_lines`;
    - `has_validated_reference` virou `reference_kept(.., true)`;
    - os guardas dos ajustes só de leitura viraram uma tabela;
    - saíram os wrappers `verify` e `MicMonitor::slot`;
    - um limite de offset só, e `prepare` usa `analysis::no_voice`;
    - o `write_setting` ficou mais curto.
  - **Cortes recusados de propósito:**
    - unir `swap_in`/`remove_dir` de tools e speech: os erros são diferentes;
    - fechos no `prepare_job`;
    - unir `SeparationModel` e `InstalledSpeechModel`: o `id` tem sentidos diferentes;
    - a checagem prévia de tamanho no `reference::read_file`: muda um caso de borda.
  - **Achados nos arquivos de outros donos** (relatados ao coordenador): Agente 4 com `Session::new` → `Default`, `queue::wake_jobs` = `jobs::wake` e `running()`; Agente 2 com `model_not_installed` 3×, `remove_file` 2×, `generate_lyrics` copiando `prepare::separate` e `mono` 2×.
- 2026-12-06, Agente 1: T-022-23 em `review` (`agent-1/release-verify`). `apps/desktop/src-tauri/scripts/verify-release.mjs` confere a pasta de um release baixado (`gh release download`) contra o repositório num ref (padrão HEAD) e imprime ✅/❌ por item, com saída ≠ 0 se algo falhar. Usa só Node e o 7-Zip.
  - **O que confere:** os arquivos; o latest.json (versão, URL, assinatura = `.sig`); a assinatura minisign de verdade (keyid da chave do `tauri.conf.json`, Ed25519 sobre o instalador, comentário confiável); o conteúdo do instalador aberto com o 7-Zip (`onnxruntime.dll` com o SHA-256 de `fetch-onnxruntime.mjs`, `THIRD-PARTY-NOTICES.txt` não vazio, o exe do app); e a versão em package.json, tauri.conf.json, Cargo.toml, Cargo.lock e no título do CHANGELOG.
  - **Teste contra a v0.4.0 publicada** (`--ref v0.4.0`): 19/19 ✅, keyid 09C130B69909F3B7.
    - Instalador com um byte trocado → ❌ assinatura (saída 1).
    - latest.json com outra versão → 7 ❌ (saída 1).
    - Os downloads e as extrações temporárias foram apagados; nada foi publicado nem executado.
- 2026-12-06 — T-022-22 em review (Agente 4, `agent-4/game-v6`).
  - **Defeito corrigido** (`game::party_standings`): a Festa somava as notas em f32, e a soma dependia da ordem das rodadas. Por exemplo, 50 + 52,2 + 52,6 = 154,79999, mas 52,6 + 52,2 + 50 = 154,8. Assim, um empate exato era decidido por ruído de arredondamento, e não pelo total e pela ordem de cadastro. Agora soma e média são exatas, em décimos inteiros. Teste: `exact_ties_do_not_depend_on_the_order_of_the_rounds`, que falha no código antigo.
  - **Conferido, sem defeito:**
    - Duelo e placar da noite já comparam em décimos;
    - rodadas da Festa e do Duelo só se completam com uma execução competitiva, e o treino nunca entra nem substitui a nota competitiva da rodada;
    - o Duelo com v5 de um lado e v6 do outro fica sem vencedor (incompatível);
    - a Festa soma as duas versões e o placar da noite mistura as duas, como diz o CHANGELOG.
  - **Testes novos:** `duel_across_algorithm_versions_is_incompatible` e `training_runs_and_games_across_the_update`.
- 2026-12-06 — Agente 0: integrados o watcher que se rearma e o audit do src-tauri (A1, 60042e1), o script de conferência do release (A1, T-022-23, 19/19 na v0.4.0), a Festa com soma exata e média exibida (A4, T-022-22; SPEC-008 atualizada) e a passada de leitura do guia (A5). Gate anterior (fc0c960): `pnpm check` exit 0 (vitest 342), Playwright 189 passed, 1 skipped.
- 2026-12-06 — T-022-05, lotes 2 e 3 em review (Agente 3, `agent-3/improve-ux`).
  - Lote 2: UX-07 a 10 e 12 a 21, A11Y-404/405/406, MSG-40 a 51 com o vocabulário decidido ("apresentação", "medidas do treino", "atraso das notas"), e o `song_file_missing` no erro do vídeo (T-022-14).
  - Lote 3: celular, MOB-01 a 13 (`docs/testing/mobile-review-v0.4.md`). As respostas viram toast; "sua vez" com a posição; texto honesto sem conexão e tempo-limite de 10 s; foco no passo do karaokê; AAA no celular; o diálogo ganha "Fechar" no topo.
  - Sem mudança de Rust nem de contrato. Fica de fora o UX-11 (backlog).
- 2026-12-06, Agente 1: T-022-25 em `review` (`agent-1/improve-updater`).
  - **Wake único:** o `queue::wake_jobs` duplicava o `jobs::wake`. Agora o `jobs::wake` é genérico e vira no-op onde não há worker; `queue.rs` e `lan.rs` usam ele.
  - **Teste de fumaça do updater** (`updater_accepts_only_a_package_signed_by_the_app_key`): o `tauri-plugin-updater` de verdade faz check → download → verificação de assinatura contra um `latest.json` servido em 127.0.0.1. A chave minisign é gerada no teste (Ed25519 pelo provedor `ring` do rustls, sem dependência nova) e descartada com ele. O `download()` só devolve os bytes depois da assinatura; o `install()` nunca é chamado.
    - Assinado pela chave do app → aceito.
    - A chave certa sobre outros bytes → `InvalidSignature`.
    - Outra chave → `UnexpectedKeyId`.
    - Um pacote de 98.0.0 anunciado como 99.0.0 → `SignedVersionMismatch`.
    - Limite: o teste assina no formato minisign antigo "Ed" (o plugin aceita os dois); o release usa o pré-hasheado "ED", conferido pelo `verify-release.mjs`.
- 2026-12-06 — Agente 0: integrados o lote 3 do A3 (celular MOB-01..13; T-022-05 done), o wake único e o teste de fumaça do updater (A1, T-022-25) e a regra de empate da Festa no guia (A5). Gate anterior (8defaba): `pnpm check` exit 0 (vitest 342), Playwright 189 passed, 1 skipped. T-022-14 done (textos da UI no lote 2). A5 começa as recapturas e o cap. 16.
- 2026-12-06, Agente 1: T-022-27 em `review` (`agent-1/improve-ytnet`). Rede ruim na fila do YouTube, medida com o yt-dlp 2026.10.26 de verdade contra um servidor local em 127.0.0.1 (bytes sintéticos, sem o YouTube) e os mesmos argumentos do `fetch`.
  - **Conexão que cai uma vez:** o yt-dlp retoma com `Range`, e o download termina inteiro. Não é falha.
  - **Conexão que morre:** "Got error: ('Connection aborted.', RemoteDisconnected …). Giving up after 10 retries" em 4 s.
  - **Servidor que para de mandar dados:** "Read timed out.. Giving up after 10 retries" em 225 s, deixando um `.part`.
  - **Bug corrigido:** os dois casos apareciam como "O YouTube recusou o pedido … Atualizar yt-dlp". Agora: "A conexão com o YouTube caiu ou ficou lenta demais durante o download. Verifique a internet e tente de novo." Um 403 que desiste continua apontando a atualização. Teste com as saídas reais.
  - **Sobras e "Tentar de novo":** o job apaga `downloads/<job>` (com o `.part`) ao terminar, com falha ou não. "Tentar de novo" baixa de novo numa pasta limpa.
  - **App fechado no meio:** o Job Object (`KILL_ON_JOB_CLOSE`) mata o yt-dlp com o app, e o `resume` volta o job para waiting e apaga `downloads/` na abertura (teste `resume_puts_interrupted_jobs_back_and_clears_temporaries`). Não há E2E real desse caso, porque ele precisaria do YouTube.
  - **Mantido:** as 10 tentativas padrão do yt-dlp (resistem a rede instável; o usuário pode cancelar durante os ~4 min de espera).
- 2026-12-06 — Agente 0: integrados T-022-20 (A2: separação com voz real; notas falsas de instrumento com vibrato são dos pesos do modelo, filtro pela letra medido e recusado; voz guia 0,00 ms) + audit do A2 (−18 linhas), T-022-24 (A4: teste de ponta a ponta do caminho do microfone, com mutações; achado: a âncora por mediana fica atrás com perda de amostras de 2–5%, decisão espera o `MON_ANCHOR_LOG`) e T-022-27 (A1). Gate anterior (8f4bcd6): `pnpm check` exit 0 (vitest 347), Playwright 188 passed, 1 flaky (`lyrics.e2e.ts:173`, passou na repetição), 1 skipped.
- 2026-12-06 — T-022-26 em review (Agente 3, `agent-3/reflow`).
  - Varredura de todas as telas do notebook pelo fake (a lista do a11y.e2e + Fila, Detalhes, Ajustes e o Stage cantando), em 1280×720, 1024×640, 640×360 (zoom de 200%) e com Texto grande. Procurei rolagem lateral, controle cortado ou sobreposto, texto vazando de botão e diálogo fora da tela.
  - Dois achados, corrigidos:
    - Stage com até 480 px de altura: a letra (`bottom-36`) cobria a faixa de notas e, com Texto grande, também o painel de afinação e o placar. A variante `short` (max-height 480px) sobe a faixa e põe a letra embaixo, só com a linha atual.
    - Início em 1024×640 com Texto grande: os botões dos passos encolhiam abaixo do rótulo. Agora mantêm o tamanho e quebram para baixo do texto.
  - Teste: `e2e/reflow.e2e.ts` (Player, Início, Referência cheia e vazia, Resultado e Ajustes). Os dois testes falham sem as correções.
- 2026-12-06, Agente 2: T-022-28 em `review` (`agent-2/improve-room`). Ruído de ventilador, ar-condicionado 50/60 Hz e fonte (2,2/8 kHz) sintéticos, com e sem sala pequena + mic. de notebook, em 100 cenários (`room_noise_study`, ignorado). Detalhes em `docs/testing/pitch-robustness.md`.
  - **Falso positivo:** 0% em todos. Com SNR 20 dB, detecção de 99,5–100%. Com SNR 10 dB, o limite é o gate, como já se sabia.
  - **Erro real:** oitava abaixo em soprosa + sala pequena (4–7%), vibrato + chiado de fonte 2,2 kHz com SNR 10 (19,7%) e aguda + sala + ventilador com SNR 10 (13,7%).
  - **Correção recusada:** a regra de meio período corrige o sintético, mas sobe 37 quadros de oitava nas a cappellas reais e aumenta os outliers (a1 de 143 para 154). As faixas de CMND dos dois casos se sobrepõem.
  - **Por que não custa pontos:** a pontuação dobra a oitava. Detector inalterado, golden igual, `ALGORITHM_VERSION` 6.
  - **Banco:** passou a ter 3 cenários novos com SNR 20 dB (ar-condicionado, fonte, e sala pequena + notebook + ventilador).
- 2026-12-06, Agente 1: T-022-29 em `review` (`agent-1/improve-installer`). Também: o `jobs.rs` usa o `prepare::mono` do Agente 2.
  - **Instalador NSIS da v0.4.0 publicada, aberto com o 7-Zip (sem executar):** o `master-of-notes.exe` (ícones, versão e manifest nos recursos; só o nome `master_of_notes.pdb`, sem caminho), o `onnxruntime.dll`, o `THIRD-PARTY-NOTICES.txt` e os plugins do próprio NSIS.
    - O `NSISdl` é o que baixa o bootstrapper do WebView2; o padrão `downloadBootstrapper` não embute nada.
    - Licença: o app é proprietário e não tem `licenseFile`, então o instalador não mostra página de licença; os avisos de terceiros vão no `THIRD-PARTY-NOTICES.txt`.
    - Nenhum `.pdb`, teste, fixture, arquivo da scratchpad ou chave.
    - O `dist` embutido tem só as três entradas (main, mobile, tv), fontes e chunks, com 799 KB, e nenhum código de teste ou mock.
    - Nada a cortar na config do bundle.
  - **Guarda no `verify-release.mjs`:**
    - lista do que o instalador pode conter (app + 2 recursos + `$PLUGINSDIR`); arquivo novo no bundle precisa entrar nela;
    - busca de chave privada (bloco PEM, chave secreta minisign/rsign em texto ou base64). Os rótulos PEM soltos do rustls não contam.
  - **Testes:** v0.4.0 dá 21/21 ✅. Um instalador falso com `.pdb` e uma fixture PEM falha nos dois itens.
- 2026-12-06 — Agente 0: integrados T-022-26 (A3, reflow/zoom: Stage em janela baixa e Início com Texto grande), T-022-28 (A2: ruído de sala/ventilador; regra de meio período recusada por piorar a voz real), T-022-29 (A1) e o a11y.e2e em paralelo + flake do lyrics:173 (A4). Contrato novo `set_reference_notes` (T-022-30). Gate anterior (1685f97~): `pnpm check` exit 0 (vitest 347), Playwright 189 passed, 1 skipped.
- 2026-12-06, Agente 1: T-022-30 (lado Rust) em `review` (`agent-1/reference-notes`).
  - **Comando:** `set_reference_notes(referenceId, notes: RefNote[]) -> MelodyReference` (`reference::set_notes`), com as regras do `set_offset`: revision + 1 e status experimental; as mesmas notas → nada muda; offset, source e voice level intactos; não mexe na letra nem no `guide_offset_ms`.
  - **Validação:**
    - pelo menos 3 notas ("A referência precisa de pelo menos 3 notas.");
    - em ordem e sem sobreposição ("As notas precisam estar em ordem e sem se sobrepor (notas nº i e j)."). O import normaliza sobreposições (skyline); uma edição é gravada como foi enviada, então é recusada em vez de alterada em silêncio;
    - depois, as checagens do import: duração > 0 e MIDI 24–108 ("A referência editada não é válida: …").
  - **Erros:** `not_found` e `invalid_reference`.
  - **ACL:** registrado no `generate_handler!`; entra no conjunto `main-window`, não no `tv.json`.
  - **Teste** `edited_notes_follow_the_offset_rules`: ida e volta (com letra numa nota), revisão, status, offset/source/voice level, letra e guia intactos, no-op, cada erro (sem mudar a referência) e `not_found`.
- 2026-12-06, Agente 1: correções da revisão do Agente 4 (T-022-33) em `review` (`agent-1/fix-rearm`), cada uma com um teste que falha sem ela.
  1. **Pasta antiga escaneada depois da troca:** um watcher atrasado (ou o rearm) da pasta Y escaneava Y depois que o usuário escolheu X. Reproduzido: o arquivo de Y entrou no catálogo da X. O `scan_configured` relê a configuração sob o `scan_lock` e pula uma pasta que não é mais a biblioteca. O `set_library_folder` escaneia, grava e arma o watcher sob o mesmo lock.
  2. **Watcher ausente ou com erro:** o rearm também age quando não há watcher ou quando ele relatou erro (`watcher_failed`).
     - Limite: depende de o notify relatar o erro quando o volume some. Um disco que sai e volta dentro de um mesmo tick sem erro continua sem detecção.
  3. **WARNING acima do ERROR:** um "nsig extraction failed" acima de um ERROR de conexão virava "atualize o yt-dlp". Agora decide a última linha `ERROR:`, e o tail inteiro é o reserva.
  - O E2E real do rearm foi repetido (build `e2etest`): 7/7.
- 2026-12-06, Agente 2: T-022-31 passo 1 (só diagnóstico) em `review` (`agent-2/improve-anchor`, sobre `agent-2/improve-room`).
  - **O que mudou:** com `MON_ANCHOR_LOG`, o `capture.rs` passa a usar o `InputCallbackInfo::timestamp().capture` do cpal (QPC da 1ª amostra do pacote), que antes ignorava.
  - **Log por pacote:** a lacuna = (capture − capture₀) × taxa − amostras contadas, em amostras e ms, mais o salto em relação ao pacote anterior.
  - **Resumo ao parar:** pacotes, duração, lacuna total, maior salto e nº de saltos > 1 ms.
  - **Caminho em tempo real:** o callback só empurra um registro de 24 bytes numa fila SPSC pré-alocada (1024 pacotes). Fila cheia perde o registro, nunca o áudio. As contas e o log ficam na thread de análise.
  - **Sem a variável:** nada muda (sem fila, sem log).
  - **Medido:** teste `#[ignore]` `default_microphone_gap`, microfone padrão do notebook, 5 s, máquina carregada.
    - Uma rodada limpa: lacuna −0,01 ms, jitter ≤ 0,1 ms.
    - Outra com saltos de +25,3, +4,1 e +1,8 ms: o driver perdeu 31 ms que o contador nunca viu.
  - **Correção:** não feita. Fica para depois do log real do coordenador.
- 2026-12-06, Agente 2: T-022-31 passo 2 (correção) em `review` (`agent-2/improve-gapfill`, sobre `agent-2/improve-anchor`). Sempre ligado; o log por pacote continua atrás do `MON_ANCHOR_LOG`.
  - **O que corrige:** quando o carimbo de captura de um pacote fica mais de 1 ms à frente das amostras contadas, por dois pacotes seguidos, o callback faz três coisas:
    - soma as amostras que faltam ao `captured_samples`, para a âncora seguir o tempo real;
    - soma as mesmas ao `dropped_samples`, para que contem como áudio faltando no `missing_ratio`;
    - põe marcas de "sem áudio" (NaN) no anel, na posição exata.
  - **A espera de dois pacotes:** um carimbo atrasado sozinho é jitter e não abre buraco.
  - **A thread de análise:** pula as marcas, e a numeração avança sobre elas. O `Analyzer::resume_at` descarta a janela parcial, então nenhum quadro cobre a lacuna. O Scorer deixa quadros ausentes de fora; não conta como cantor calado, porque zeros virariam quadros sem voz.
  - **Consumidores do bloco bruto** (sonda de latência, voz da letra): já tratavam salto na numeração; a sonda preenche com silêncio e a letra abre nova marca.
  - **Lacuna negativa** (relógio do dispositivo adiantado): não remove amostras. Abaixo de −1 ms, a medida recomeça daquele pacote, para que o crédito não esconda uma perda depois.
  - **Lacuna acima de 500 ms** (reinício do dispositivo): nada é preenchido, a medida recomeça e o RESYNC age.
  - **Testes que falham sem a correção:**
    - `capture.rs`: 5 testes, com pacotes sintéticos de perda, jitter, relógio adiantado e reinício, mais o `deliver`;
    - `lib.rs`: `no_frame_spans_a_gap_and_numbering_continues_after_it`;
    - 6 mutações, todas pegas.
  - **Microfone real** (`#[ignore]`): sob carga, preencheu 5,2 / 1,7 / 10,4 ms, e a lacuna voltou a ~0 depois. Sem carga, 4 rodadas sem preenchimento. Marcas no anel = amostras preenchidas = `dropped`.
- 2026-12-06, Agente 2: T-022-34 em `review` (`agent-2/improve-range`, sobre `agent-2/improve-noalloc`). Extremos de tessitura de ponta a ponta (análise → Scorer Normal), detalhes em `docs/testing/scoring-accuracy.md`.
  - **Canto perfeito em qualquer oitava:** ≥ 98 em todos os casos. Baixo E2–A2 contra música 2 e 3 oitavas acima: 99,8. Soprano C5–C6 contra música 2 e 3 oitavas abaixo: 100. Troca de registro na frase ou no meio da nota, e falsete: 99,3–100.
  - **Alternar de oitava a cada 150 ms:** 96,7–99,1, meta ≥ 95 (é gesto, não canto numa oitava).
  - **Trapaça:** a sirene de 3 oitavas tira ≤ 2,1, e a nota fixa pulando oitavas fica ≤ 22, o mesmo teto da nota fixa do A5.
  - **Sem correção:** nada errou, `ALGORITHM_VERSION` 6.
  - **Teste de unidade novo:** prende a dobra de oitava da mediana, que o teste de ponta a ponta não pegava (mutação).
- 2026-12-06, Agente 2: T-022-31 `analyze_packets` em `review` (`agent-2/improve-packets`, sobre `agent-2/improve-range`). Pedido do A4 para o T-022-24, OK do coordenador.
  - **A função:** `audio_engine::analyze_packets(packets: (carimbo s, amostras mono), taxa, cfg) -> (quadros, (captured, dropped) por pacote)`.
  - **Sem cópia:** o corpo do callback virou `Intake::packet` (`GapClock` + marcas NaN + contadores), usado pelo callback do cpal e pela `analyze_packets`. O lado da análise também é um só: `drain` → `deliver` → `analysis` (`resume_at` + `push`), usado por `start`, `start_tapped` e `analyze_packets`.
  - **Tempo real:** caminho inalterado. `live_analysis_does_not_allocate_per_frame` passa, e o `#[ignore]` com o microfone real também.
  - **Testes:**
    - `packets_without_loss_analyse_like_the_buffer`: igual ao `analyze_buffer`.
    - `lost_packets_keep_frames_on_real_time`: com 5% de perda num chirp de 2400 c/s, os quadros ficam no tempo real (viés igual ao da rodada sem perda, ±2 c), `captured` = tempo real e `dropped` = 30 × 480.
    - Mutações: sem o preenchimento ou sem o `resume_at`, os quadros saem 275 c fora.
- 2026-12-06, Agente 2: T-022-36 em `review` (`agent-2/improve-cpu`). Orçamento de CPU num computador fraco, música de 5 min com 1000 notas, release, 1 núcleo com prioridade baixa, com os outros agentes compilando.
  - **Análise ao vivo** (gap fill + YIN + gate + `push`): 1,5–3,2% de um núcleo (meta < 10%).
  - **`finish`:** 0,27–0,56 s com o cantor afinado, 0,76–1,28 s com o cantor 150 c fora, o pior caso por causa da nota transposta em cada alinhamento (meta < 2 s).
  - **Sem correção.** A margem do `finish` numa CPU ~3× mais lenta está registrada em `scoring-accuracy.md` (Custo de CPU). O teste é o `cpu_budget.rs`, ignorado.
- 2026-12-06, Agente 2: T-022-36 (margem preventiva, pedida pelo coordenador) em `review` (`agent-2/improve-finish`, sobre `agent-2/improve-cpu`).
  - **Mudança:** os 8 deslocamentos do `Scorer::finish` rodam em `std::thread::scope`, na mesma ordem e com a mesma regra de empate. São 9 linhas líquidas.
  - **Resultado bit a bit igual:** golden 33/33, e `parallel_sync_search_equals_the_serial_one` (10 execuções × 3 dificuldades) contra a busca serial.
  - **Tempo:** o `finish` no pior caso cai de 0,55 para 0,22 s sem limite. Em 2 núcleos fica em 0,38–0,54 s; em 1 núcleo não muda.
- 2026-12-06, Agente 2: T-022-38 (estudo, sem mudar produção) em `review` (`agent-2/improve-livelag`, sobre `agent-2/improve-finish`). Detalhes em `scoring-accuracy.md` ("Atraso do feedback ao vivo na tela").
- 2026-12-06, Agente 2: T-022-42 (estudo, sem mudar produção) em `review` (`agent-2/improve-roomnoise`). Zero nota falsa no silêncio; a queda segue a folga da voz sobre o piso (≥ 20 dB: 2–13; ≤ 14 dB: 38–77); `Noisy` absoluto erra para os dois lados e `TooQuiet` nunca é chamado. Proposta de aviso pela folga (< 18 dB) para o A3. Detalhes em `scoring-accuracy.md` ("Ruído de sala, voz baixa e microfone de notebook").
  - **Hoje:** a troca de nota leva 80 ms (p90 90) até a tela, e a cabeça do rastro fica 49 ms atrás do quadro.
  - **Nota provisória bruta:** ganha 20 ms, mas quase dobra os picos > 100 c nas vozes reais (a3: 16 → 37,6 por minuto). Recusada.
  - **Proposta:**
    - histerese de oitava só na tela: picos de oitava de 5,9–11,6 para 0–2 por minuto, sem atraso de melodia;
    - opcional, `TICK_EVERY` 1: −10 ms em média, ao custo de IPC.
- 2026-12-06, Agente 2: T-022-41 em `review` (`agent-2/improve-octavehold`, sobre `agent-2/improve-livelag`). Histerese de oitava só na tela.
  - **O que faz:** `scoring_engine::OctaveHold` muda o `sungMidi` do `LiveTick` em `Session::on_frame`. Um salto de ~oitava (≥ 10 st, a até 2 st de oitavas inteiras) volta para a oitava do último valor mostrado, a não ser que o valor seguinte confirme.
  - **Vozes reais a1–a4:** picos de oitava caem de 5,9–11,6 para 0–2 por minuto, e os picos > 100 c caem em a1, a2 e a4. O atraso não muda (80 ms da troca de nota até a tela).
  - **Pontuação e resultado iguais:** golden 33/33, e o teste confere que só o `sungMidi` do tick muda.

- 2026-12-06, Agente 1: T-022-35 em `review` (`agent-1/single-instance`).
  - **Experimento com duas cópias do build `e2etest`:** a instância A "baixando" um job sintético (linha `downloading` + `.part` em `downloads/<id>`); depois a B abre.
  - **Dano real:**
    - o `resume` da B voltou o job da A para waiting e apagou o `downloads/` da A;
    - o worker da B rodou o job de novo (falhou só por não haver ferramentas na instalação de teste);
    - as duas ficaram abertas.
  - **Sem dano:** servidor da rede local (a 2ª pegaria a próxima porta de 41420–41429; não foi ligado no teste) e microfone (modo compartilhado). O watcher também não faz estrago: os dois escaneariam o mesmo banco, com upsert por id. Mesmo assim, só uma instância evita a confusão.
  - **Correção:** o plugin oficial `tauri-plugin-single-instance`, registrado como primeiro plugin. A 2ª execução foca a janela principal da 1ª e sai antes do setup.
    - Mesmo experimento depois: a B sai com código 0, o job continua `downloading` e o temporário continua lá.
    - No Cargo.lock entrou só o crate do plugin.
    - A trava vale por identifier: o build `e2etest` e o app instalado do proprietário não se enxergam.
- 2026-12-06, Agente 1: T-022-37 em `review` (`agent-1/db-upgrade-paths`). Caminho de atualização do banco desde cada versão publicada.
  - **Um teste por origem:** v1 (0.1.0–0.1.3), v2 (0.1.4–0.1.6), v3 (0.1.7), v4 (0.2.0), v5 (0.3.0) e v6 (0.4.0, aberta como está). Os esquemas por versão foram lidos das tags.
  - **Dados de cada versão, cumulativos:** histórico de referências; performances com `algorithmVersion` antigo (1 e 5); festa com rodadas; import UltraStar; voice level; job do YouTube e fila da noite; letra validada com uma apresentação pontuada pela letra; offset da voz guia.
  - **Conferido com o código atual:**
    - versão do esquema;
    - cópia `bak-vN` igual ao banco de antes (nenhuma para 0.4.0);
    - nenhuma linha perdida (ids por tabela);
    - leituras do próprio app: biblioteca (a música sem arquivo fica fora da lista, sem sumir), referência ativa com a letra da nota, voice level, ajustes, jobs, fila, letra;
    - o histórico mantém todas as apresentações antigas como "versão anterior", nenhuma entra no ranking, e uma apresentação do algoritmo atual entra sozinha.
  - **Nenhuma perda encontrada**; nada a corrigir.
  - O `gen-notices` local inclui o `tauri-plugin-single-instance 2.5.5 (Apache-2.0 OR MIT)` (T-022-35).
- 2026-12-06 — Agente 0: integrados a perda do driver (T-022-31: log + preenchimento pelo carimbo QPC, `analyze_packets`; o teste de ponta a ponta com 4% de perda fica a Δ ≤ 0,1 do `Scorer` e falha sem o preenchimento), as correções da revisão do A4 (T-022-32 no A3, T-022-33 no A1), os timers do toast, a instância única (T-022-35), os caminhos de atualização do banco (T-022-37), o orçamento de CPU (T-022-36) e os extremos de tessitura (T-022-34). Gate anterior (115ed89): `pnpm check` exit 0 (vitest 350), Playwright 193 passed, 1 skipped.
- 2026-12-06, coordenador: merges single-instance, db-upgrade-paths, improve-cpu e game-v6 verdes (pnpm check + Playwright 193 passed, 1 skipped). A 1ª rodada do pnpm check falhou só por "Timeout waiting for worker to respond" do vitest-pool com a máquina carregada (infra; 341/341 passaram); a 2ª rodada passou inteira. T-022-39 (A1), T-022-40 (A3) e T-022-41 (A2) atribuídas.
- 2026-12-06 — T-022-30, parte da UI em review (Agente 3, `agent-3/reflow`).
  - Na prévia de alinhamento: "Marcar início" e "Marcar fim" no instante atual do vídeo (botões, pelo teclado), o trecho sombreado na faixa e "Apagar notas deste trecho". Saem as notas cujo meio cai no trecho, em tempo de vídeo, pelo atraso mostrado. Antes, "Apagar N notas entre m:ss e m:ss?".
  - A edição fica pendente com "Desfazer" até "Salvar notas" (`setReferenceNotes`, contracts §4 v0.4.1). Com menos de 3 notas, não deixa salvar nem validar, e diz o motivo. "Validar" salva antes as notas pendentes; se falhar no meio, recarrega a referência.
  - O atraso, a letra e a voz guia não mudam.
  - O handler do fake fica alinhado ao Rust pelo Agente 4 (revisão do T-022-30).
- 2026-12-06 — Correções do Agente 3 a partir da revisão do T-022-32: timeout sem `AbortSignal.timeout`, índice de Ajustes, blur só com toque, um polling por vez, letra no modo `short` com a barra visível. Também o ToastProvider limpando os timers (o `pnpm check` saía com exit 1), uma regra de plural para toda contagem e o cartão 3 do Microfone com o título primeiro.
- 2026-12-06, Agente 4: T-022-24, perda em rajada, em `review` (`agent-4/burst-anchor`). Pedido do coordenador, que já aceitou a correção.
  - **Medição:** rajadas de 3, 5 e 10 pacotes a cada 230, e de 10 a cada 150, 100 e 80, pelo `analyze_packets`. O corte de 5% de áudio faltando está certo.
  - **Defeito:** uma sincronia no meio de uma rajada (o `captured_samples` atrás até o preenchimento) reancorava num offset até 100 ms errado. Com 10 a cada 230 (4,1%, competitiva), isso tirava até 1,0 a mais que o áudio faltante.
  - **Correção:** uma sincronia fora do `RESYNC_MS` fica de lado até a seguinte confirmar o salto. Revisa o T-022-11: um salto real é seguido 250 ms depois.
  - **Diagnóstico:** `set_aside` no `MON_ANCHOR_LOG` (linha por sincronia e total no resumo).
  - **Teste:** `bursts_of_lost_packets_keep_the_anchor` (falha sem a correção). Evidência em `docs/testing/evidence/sync-anchor.md` §7.
- 2026-12-06, coordenador: T-022-39 feita pelo Agente 1, build release de fdccfc2, ainda sem a correção das rajadas. Não houve CPU ociosa. Com carga moderada: p95−p5 do offset bruto ~23 ms (máx 27,8), restarts 1. Com carga pesada: 35–54 ms, restarts 7–20 e lacunas preenchidas de até 7 s por apresentação. A tolerância 40 × 20 fica com o Agente 4, e a leitura do coordenador é manter 40. O log por pacote com MON_ANCHOR_LOG estoura a rotação, e só os saltos > 1 ms ficam (T-022-43).
- 2026-12-06, Agente 4: T-022-43 em `review` (`agent-4/mic-drivers`, sobre `agent-4/burst-anchor`).
  - **O que mudou:** o harness do T-022-24 ganhou um `MicRig` (pacotes de 441, 512, 1024 e 480/512; 44,1, 48 e 96 kHz; chegada em grupos de 2–4; cristal ±0,1% em 4 min; atraso das sincronias).
  - **Resultado:** em todos os casos a rodada é competitiva, com restarts = 2 (início + retomada), `set_aside` = 0 e Δ ≤ 0,1 para os cantores dentro da tolerância.
  - **T-022-39 (40 × 20):** fica 40. Com sincronias até 45 ms atrasadas (p95−p5 ≈ 40 ms, como o lote pesado do A1), 40 dá 2 restarts e 0 postas de lado; 20 dá 8 e 18. Dados do A1 e harness no `sync-anchor.md` §8.
  - **Log:** o `MON_ANCHOR_LOG` do `capture.rs` só grava os saltos acima de 1 ms e o resumo.
  - **Achado, não corrigido:** um cristal lento faz o `GapClock` preencher ~1 ms por segundo, descartando ~4% dos quadros a −0,1% (§9).
