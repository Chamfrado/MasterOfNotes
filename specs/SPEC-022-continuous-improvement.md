# SPEC-022 — Melhoria contínua (pós-v0.4.0)

Pedido do proprietário (2026-12-06), ausente por ~12 h: testes com voz, algoritmo, caça a bugs e melhorias de interface, sempre melhorando o que der. O coordenador decide pelas leis e pelos padrões do projeto, sem esperar resposta.

## Regras do ciclo
- Cada agente trabalha só nos arquivos que possui (contracts §1), numa branch `agent-N/improve-<tema>`. O merge acontece depois da publicação da v0.4.0, com os checks de sempre.
- **Medir antes de mudar.** Toda mudança de comportamento traz um teste ou uma medição que falha (ou piora) sem ela. Nada de refatorar por gosto (Ponytail).
- **Dados de teste:** áudio sintético ou CC, nunca commitado se for de terceiros (Lei 19). Nenhum prompt de UAC ou Firewall, nenhum instalador na máquina do proprietário, e processos encerrados só pelo PID próprio.
- **Sem release nova:** o que entrar forma o candidato v0.4.1, que só é publicado com o OK do proprietário.

## TASKS
| ID | Tarefa | Dono | Status |
|---|---|---|---|
| T-022-01 | **Voz: robustez do detector de afinação.** Banco de vozes sintéticas: vibrato (5–7 Hz, ±50–100 cents), soprosa/ruído, graves masculinos (E2–A2), agudos e infantis (C5–C6), portamento, consoantes e respiração, mais ruído de sala e eco. Medir acerto em cents, erro de oitava e atraso, e corrigir o que errar. Resultado em `docs/testing/performance.md` ou num doc novo do agente. | Agente 2 | todo |
| T-022-02 | **Algoritmo: sondas de justiça da pontuação.** Latência residual (±40 ms, a tolerância da âncora), vibrato, notas muito curtas, sustentação, pausas, oitava trocada, desafinação constante (+30 cents). Achar casos em que a nota fica injusta, propor e implementar a correção com teste de regressão. Formato de `scoring-review-v*.md`. | Agente 4 | todo |
| T-022-03 | **Lei 09: comandos por janela.** A janela `tv` só alcança os comandos de que precisa (QA v0.4.0 Q16), via manifesto de comandos do Tauri e capabilities por janela, sem quebrar a `main`. Mais caça a bugs no código de infra (jobs, tools, update, lan) com revisão própria. | Agente 1 | review |
| T-022-04 | **Primeira experiência (UX):** percorrer o app como um usuário novo, no fake e nas capturas: instalar, biblioteca, referência, cantar, fila, TV, ajustes. Relatório de atritos (rótulo confuso, passo escondido, mensagem sem saída, contraste, teclado), com prioridade, para virar tarefas do Agente 3. Atualizar o guia no que mudar. | Agente 5 | todo |
| T-022-05 | **Polimento de UI** a partir do T-022-04 e do backlog do QA. Inclui: recarregar o `Song` depois de aplicar o offset da referência, para a voz guia tocar com o `guideOffsetMs` novo (consequência do T-022-06). | Agente 3 | todo |
| T-022-06 | **Q12: offset da voz guia de clipe.** Quando o offset de uma referência que veio de karaokê + clipe é corrigido à mão, `guide_offset_ms` acompanha a mesma diferença. Só nesse caso: na biblioteca e no YouTube com voz, a voz guia já está alinhada ao vídeo. Exceção de dono: `reference.rs::set_offset` (do Agente 1). | Agente 2 | todo |

## STATUS
- 2026-12-06 — Criada (coordenador). Agentes 1, 2, 4 e 5 começam em branches. O merge fica para depois da v0.4.0.
- 2026-12-06 — T-022-06 em review (Agente 2, `agent-2/improve-guide-offset` @ 38c1c19).
  - O gancho fica no comando `set_reference_offset`, e não no `set_offset`, que o job também chama: assim a voz guia não se desloca duas vezes.
  - Teste: `the_clip_guide_follows_a_manual_offset_correction`.
  - Aceita pelo coordenador; entra em main depois da v0.4.0.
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
