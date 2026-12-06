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
| T-022-01 | **Voz: robustez do detector de afinação.** Banco de vozes sintéticas: vibrato (5–7 Hz, ±50–100 cents), soprosa/ruído, graves masculinos (E2–A2), agudos e infantis (C5–C6), portamento, consoantes e respiração, mais ruído de sala e eco. Medir acerto em cents, erro de oitava e atraso, e corrigir o que errar. Resultado em `docs/testing/performance.md` ou num doc novo do agente. | Agente 2 | todo |
| T-022-02 | **Algoritmo: sondas de justiça da pontuação.** Latência residual (±40 ms, a tolerância da âncora), vibrato, notas muito curtas, sustentação, pausas, oitava trocada, desafinação constante (+30 cents). Achar casos em que a nota fica injusta, propor e implementar a correção com teste de regressão. Formato de `scoring-review-v*.md`. | Agente 4 | todo |
| T-022-03 | **Lei 09: comandos por janela.** A janela `tv` só alcança os comandos de que precisa (QA v0.4.0 Q16), via manifesto de comandos do Tauri e capabilities por janela, sem quebrar a `main`. Mais caça a bugs no código de infra (jobs, tools, update, lan) com revisão própria. | Agente 1 | review |
| T-022-04 | **Primeira experiência (UX):** percorrer o app como um usuário novo, no fake e nas capturas: instalar, biblioteca, referência, cantar, fila, TV, ajustes. Relatório de atritos (rótulo confuso, passo escondido, mensagem sem saída, contraste, teclado), com prioridade, para virar tarefas do Agente 3. Atualizar o guia no que mudar. | Agente 5 | todo |
| T-022-05 | **Polimento de UI** a partir do T-022-04 e do backlog do QA. Inclui: recarregar o `Song` depois de aplicar o offset da referência, para a voz guia tocar com o `guideOffsetMs` novo (consequência do T-022-06). | Agente 3 | todo |
| T-022-07 | **Acessibilidade das telas novas da v0.4.0** (TV, barra remota, cartões da voz guia): axe, teclado, foco, live regions, Texto grande. Relatório para o Agente 3. | Agente 5 | todo |
| T-022-08 | **Margem do gate (SPEC-004 R4).** Detecção em voz × falsos positivos com ruído, para +4/+6/+8/+10 dB, sem enfraquecer o teste de vazamento. Implementar só se houver uma margem claramente melhor; senão, documentar a curva. | Agente 2 | todo |
| T-022-09 | **Evidência com voz real do algoritmo v6** (SPEC-006, release-process passo 5): acapellas CC locais × referência extraída delas, deslocamentos de 0/±20/±40 ms, v5 × v6, viés da busca e um amador sintético. | Agente 4 | todo |
| T-022-10 | **Transientes** (teclado, palmas, plosivas, batidas): quantos quadros viram voz e o efeito na nota e no vazamento. Corrigir pela causa só se relevante e sem regressão no banco de vozes. | Agente 2 | todo |
| T-022-11 | **Precisão da âncora de sincronização:** medir de onde vem o erro de até 40 ms (chegada do IPC × rVFC) e reduzir (tempo de apresentação do rVFC, filtro de várias amostras), para depois baixar o `SYNC_TOLERANCE_MS`. Meta: p95 ≤ 15 ms. | Agente 4 | todo |
| T-022-12 | **Mensagens de erro e aviso:** levantar todas (Rust e UI) e conferir se dizem o que aconteceu, o que fazer e se usam termos consistentes com o guia. Relatório por dono. | Agente 5 | todo |
| T-022-13 | **Resiliência:** banco corrompido ou migração no meio, `settings.json` inválido, disco cheio (banco, voz guia, downloads, instalações, log), pasta da biblioteca desconectada, rotação do log. O app abre, explica e nunca perde dados em silêncio. | Agente 1 | review |
| T-022-14 | **Textos das mensagens** (`docs/testing/messages-v0.4.md`, branch do Agente 5): cada dono corrige os seus achados, com o vocabulário decidido acima. Erro técnico cru nunca chega à tela: vai para o log, e a tela mostra o texto do app com a saída. | Agentes 1–4 | todo |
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
