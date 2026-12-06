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
| T-022-03 | **Lei 09: comandos por janela.** A janela `tv` só alcança os comandos de que precisa (QA v0.4.0 Q16), via manifesto de comandos do Tauri e capabilities por janela, sem quebrar a `main`. Mais caça a bugs no código de infra (jobs, tools, update, lan) com revisão própria. | Agente 1 | todo |
| T-022-04 | **Primeira experiência (UX):** percorrer o app como um usuário novo, no fake e nas capturas: instalar, biblioteca, referência, cantar, fila, TV, ajustes. Relatório de atritos (rótulo confuso, passo escondido, mensagem sem saída, contraste, teclado), com prioridade, para virar tarefas do Agente 3. Atualizar o guia no que mudar. | Agente 5 | review |
| T-022-05 | **Polimento de UI** a partir do T-022-04 e do backlog do QA. Inclui: recarregar o `Song` depois de aplicar o offset da referência, para a voz guia tocar com o `guideOffsetMs` novo (consequência do T-022-06). | Agente 3 | todo |
| T-022-07 | **Acessibilidade das telas novas da v0.4.0** (TV, barra remota, cartões da voz guia): axe, teclado, foco, live regions, Texto grande. Relatório para o Agente 3. | Agente 5 | todo |
| T-022-08 | **Margem do gate (SPEC-004 R4).** Detecção em voz × falsos positivos com ruído, para +4/+6/+8/+10 dB, sem enfraquecer o teste de vazamento. Implementar só se houver uma margem claramente melhor; senão, documentar a curva. | Agente 2 | todo |
| T-022-09 | **Evidência com voz real do algoritmo v6** (SPEC-006, release-process passo 5): acapellas CC locais × referência extraída delas, deslocamentos de 0/±20/±40 ms, v5 × v6, viés da busca e um amador sintético. | Agente 4 | todo |
| T-022-10 | **Transientes** (teclado, palmas, plosivas, batidas): quantos quadros viram voz e o efeito na nota e no vazamento. Corrigir pela causa só se relevante e sem regressão no banco de vozes. | Agente 2 | todo |
| T-022-11 | **Precisão da âncora de sincronização:** medir de onde vem o erro de até 40 ms (chegada do IPC × rVFC) e reduzir (tempo de apresentação do rVFC, filtro de várias amostras), para depois baixar o `SYNC_TOLERANCE_MS`. Meta: p95 ≤ 15 ms. | Agente 4 | todo |
| T-022-12 | **Mensagens de erro e aviso:** levantar todas (Rust e UI) e conferir se dizem o que aconteceu, o que fazer e se usam termos consistentes com o guia. Relatório por dono. | Agente 5 | review |
| T-022-13 | **Resiliência:** banco corrompido ou migração no meio, `settings.json` inválido, disco cheio (banco, voz guia, downloads, instalações, log), pasta da biblioteca desconectada, rotação do log. O app abre, explica e nunca perde dados em silêncio. | Agente 1 | todo |
| T-022-14 | **Textos das mensagens** (`docs/testing/messages-v0.4.md`, branch do Agente 5): cada dono corrige os seus achados, com o vocabulário decidido acima. Erro técnico cru nunca chega à tela: vai para o log, e a tela mostra o texto do app com a saída. | Agentes 1–4 | todo |
| T-022-06 | **Q12: offset da voz guia de clipe.** Quando o offset de uma referência que veio de karaokê + clipe é corrigido à mão, `guide_offset_ms` acompanha a mesma diferença. Só nesse caso: na biblioteca e no YouTube com voz, a voz guia já está alinhada ao vídeo. Exceção de dono: `reference.rs::set_offset` (do Agente 1). | Agente 2 | todo |

## STATUS
- 2026-12-06 — Criada (coordenador). Agentes 1, 2, 4 e 5 começam em branches. O merge fica para depois da v0.4.0.
- 2026-12-06 — T-022-06 em review (Agente 2, `agent-2/improve-guide-offset` @ 38c1c19).
  - O gancho fica no comando `set_reference_offset`, e não no `set_offset`, que o job também chama: assim a voz guia não se desloca duas vezes.
  - Teste: `the_clip_guide_follows_a_manual_offset_correction`.
  - Aceita pelo coordenador; entra em main depois da v0.4.0.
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
