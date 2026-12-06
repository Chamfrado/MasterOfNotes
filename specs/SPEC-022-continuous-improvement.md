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
| T-022-03 | **Lei 09: comandos por janela.** A janela `tv` só alcança os comandos de que precisa (QA v0.4.0 Q16), via manifesto de comandos do Tauri e capabilities por janela, sem quebrar a `main`. Mais caça a bugs no código de infra (jobs, tools, update, lan) com revisão própria. | Agente 1 | todo |
| T-022-04 | **Primeira experiência (UX):** percorrer o app como um usuário novo, no fake e nas capturas: instalar, biblioteca, referência, cantar, fila, TV, ajustes. Relatório de atritos (rótulo confuso, passo escondido, mensagem sem saída, contraste, teclado), com prioridade, para virar tarefas do Agente 3. Atualizar o guia no que mudar. | Agente 5 | todo |
| T-022-05 | **Polimento de UI** a partir do T-022-04 e do backlog do QA. Inclui: recarregar o `Song` depois de aplicar o offset da referência, para a voz guia tocar com o `guideOffsetMs` novo (consequência do T-022-06). | Agente 3 | todo |
| T-022-07 | **Acessibilidade das telas novas da v0.4.0** (TV, barra remota, cartões da voz guia): axe, teclado, foco, live regions, Texto grande. Relatório para o Agente 3. | Agente 5 | todo |
| T-022-08 | **Margem do gate (SPEC-004 R4).** Detecção em voz × falsos positivos com ruído, para +4/+6/+8/+10 dB, sem enfraquecer o teste de vazamento. Implementar só se houver uma margem claramente melhor; senão, documentar a curva. | Agente 2 | todo |
| T-022-09 | **Evidência com voz real do algoritmo v6** (SPEC-006, release-process passo 5): acapellas CC locais × referência extraída delas, deslocamentos de 0/±20/±40 ms, v5 × v6, viés da busca e um amador sintético. | Agente 4 | todo |
| T-022-10 | **Transientes** (teclado, palmas, plosivas, batidas): quantos quadros viram voz e o efeito na nota e no vazamento. Corrigir pela causa só se relevante e sem regressão no banco de vozes. | Agente 2 | todo |
| T-022-06 | **Q12: offset da voz guia de clipe.** Quando o offset de uma referência que veio de karaokê + clipe é corrigido à mão, `guide_offset_ms` acompanha a mesma diferença. Só nesse caso: na biblioteca e no YouTube com voz, a voz guia já está alinhada ao vídeo. Exceção de dono: `reference.rs::set_offset` (do Agente 1). | Agente 2 | todo |

## STATUS
- 2026-12-06 — Criada (coordenador). Agentes 1, 2, 4 e 5 começam em branches. O merge fica para depois da v0.4.0.
- 2026-12-06 — T-022-06 em review (Agente 2, `agent-2/improve-guide-offset` @ 38c1c19).
  - O gancho fica no comando `set_reference_offset`, e não no `set_offset`, que o job também chama: assim a voz guia não se desloca duas vezes.
  - Teste: `the_clip_guide_follows_a_manual_offset_correction`.
  - Aceita pelo coordenador; entra em main depois da v0.4.0.
- 2026-12-06 — T-022-05, lote 1 (P1 de UX e de a11y) em review (Agente 3, `agent-3/improve-ux`).
  - UX-01 a UX-06 (`docs/testing/ux-review-v0.4.md`), A11Y-401/402/403 e 407 (`a11y-v0.4.md`), mais o recarregar do `Song` depois de salvar o atraso das notas (T-022-06).
  - Sem mudança de Rust nem de contrato. O valor `experimental` do IPC continua; só o texto mudou ("a conferir").
