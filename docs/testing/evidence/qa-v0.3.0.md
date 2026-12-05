# QA independente — v0.3.0 (pontuação pela letra)

Revisor independente (subagente sem o contexto das decisões), sobre `v0.2.0..main @ b1e0e2c`, em 2026-12-05. ✅ = confirmado com sonda executada (sondas temporárias, removidas) · ❓ = só leitura.

| # | Sev. | Achado | Conf. | Destino |
|---|---|---|---|---|
| 1 | ALTO | `parse_lrc` clona o texto por tag de tempo: LRC hostil de 512 KB → ~13,7 GB (OOM; release aborta). Alcançável pela busca automática do job. `find` quadrático | ✅ | Agente 1 |
| 2 | ALTO | Fração vozeada medida na linha inteira; linha LRC antes de pausa instrumental (até 10 s) fica < 0,3 mesmo cantada → 0 palavras e, no gate, zera a afinação | ✅ | Agente 4 |
| 3 | ALTO | Palavras extras sem custo e palavra reconhecida reutilizada entre linhas: "spam" de palavras funcionais → 56%; letra inteira em ordem inversa num segmento → 100% | ✅ | Agente 4 |
| 4 | ALTO | Letra do LRCLIB/UltraStar sem idioma → detecção na 1ª janela (introdução) entre ~99 idiomas; erro zera a letra | ❓ | Agentes 1 e 2 |
| 5 | MÉDIO | Letra do UltraStar não acompanha o offset da referência | ✅ | Agente 1 |
| 6 | MÉDIO | Etapa da letra do job antes do status final: a próxima música da fila fica "preparando" enquanto alguém canta no modo letra | ✅ | Agente 1 |
| 7 | MÉDIO | `metrics_json.transcript` guarda tudo o que foi ouvido (conversa nas partes instrumentais); o texto de Ajustes promete só o texto por linha | ✅ | Agente 4 |
| 8 | MÉDIO | Voz-guia fraca abaixo do gate de pitch pode ser transcrita enquanto a pessoa cantarola | ❓ | Agente 4 (mitigação: zerar blocos abaixo do noise gate no buffer de 16 kHz) |
| 9 | MÉDIO | Festa/Desafio comparam execuções de modos diferentes | ❓ | Aceito: mesma regra do placar da noite (SPEC-018 R9); documentado no guia |
| 10 | BAIXO | Música > 20 min: linhas depois do fim do buffer zeram | ✅ | Agente 4 |
| 11 | BAIXO | Gancho repetitivo ("na na na") descartado como alucinação → 0 | ❓ | Aceito como limite: tratar como "não pontuado" abriria trapaça |
| 12 | BAIXO | "2" ≠ "dois" (Whisper escreve dígitos) | ✅ | Agente 4 |
| 13 | BAIXO | `[offset:]` extremo → overflow | ✅ | Agente 1 |
| 14 | BAIXO | Cue VTT acima do limite dá a volta no `as u32` | ✅ | Agente 1 |
| 15 | BAIXO | "Analisando a letra…" sem cancelar; decodificação patológica avança 10 ms por janela | ❓ | Agentes 3 e 2 |
| 16 | BAIXO | Falha ao gravar a letra do UltraStar devolve erro com a referência já salva | ✅ | Agente 1 |
| 17 | BAIXO | Id do modelo de fala fora da chave de ranking | ✅ | Regra de contrato: trocar o modelo = subir `LYRICS_ALGORITHM_VERSION` |
| 18 | BAIXO | Textos de Ajustes: "só quando você pede" (o LRCLIB roda sozinho no job com o aceite) e "site oficial" (é a conversão da onnx-community) | ✅ | Agente 3 |

Áreas conferidas sem defeito: migração 005, separação dos rankings, regras de competição, privacidade do áudio (só memória, descarte em todos os caminhos), determinismo, instalação do modelo, LRCLIB (aceite, parâmetros, limites), legendas via yt-dlp, concorrência (ordem dos locks, preempção, vigia), matemática do gate, normalização.

`LYRICS_ALGORITHM_VERSION` continua 1 depois das correções: a v1 nunca foi publicada.

## Re-revisão
Revisor independente (novo subagente), sobre `9518185..main @ b79b25c`, em 2026-12-05.

**Rodado:** `cargo test -p scoring-engine -p audio-engine`, `-p speech --lib` (17/17), `-p master-of-notes --lib` com os filtros lyrics/reference/live/jobs/performance (94 ok, 10 ignorados) e `pnpm --filter desktop test` (279/279). Sondas temporárias, removidas depois.

**Resultado:**
- \#1–#8, #10, #12–#16 e #18 corrigidos ✅. No #4, a restrição aos idiomas do pacote não foi exercida sem o modelo ❓.
- \#9, #11 e #17 aceitos. A regra do #17 está em contracts.md §2.10.

Achados novos:

| # | Sev. | Achado | Conf. | Destino |
|---|---|---|---|---|
| N1 | MÉDIO | A LCS global não tem limite. Uma LRC hostil (~300 mil palavras) leva 481 MB e 8,3 s com 400 palavras ouvidas, e chega a GB numa música longa. "Pular" não interrompe essa fase | ✅ | Agente 4 |
| N2 | MÉDIO | Uma palavra trocada conta como falta e também como extra (1 certa + 3 trocadas → 0). Um comentário até 1 s depois de uma linha certa derruba a linha de 3/3 para 0/3 | ✅ | Agente 4: extras − faltas + tempo estimado da palavra dentro do segmento |
| N3 | BAIXO | Extras numa linha com 0 acertos não custam nada. Numa linha não vozeada, o cartão diz "tiram pontos" sem ter tirado | ❓ | Agente 3 (texto); o custo marginal é aceito |
| N4 | MÉDIO | A letra do UltraStar é deslocada de forma destrutiva. Offset −10 s e volta a 0 perde as linhas; uma falha do `shift` só vai para o log | ✅ | Agente 1 |
| N5 | BAIXO | O guia promete que a conversa nas partes instrumentais não é guardada, mas um segmento que encosta na janela é guardado inteiro | ❓ | Agente 5, depois do N2 |
| N6 | BAIXO | `lyrics_busy()` fica falso entre `running.take()` e o preempt, durante `perf.finish()` | ❓ | Agente 4 |
| N7 | BAIXO | "Pular" pode chegar ao Rust antes do `finish_performance`, e aí a apresentação inteira se perde | ❓ | Agente 3 |

Conferido sem defeito:
- privacidade: o buffer só existe em memória;
- ordem dos locks e o vigia;
- overflow em `first_voiced_frame`, `NoiseGate`, `parse_lrc` e `ultrastar_language`;
- limite do `extraWords` igual no Rust e no TS;
- `acapella.rs` lê de uma pasta externa, como manda a Lei 19.
