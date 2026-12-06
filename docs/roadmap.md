# Roadmap

Atualizado pelo coordenador. Última atualização: 2026-12-05 (v0.3.0 publicada: pontuação pela letra; Fase 10 = voz guia + modo TV, v0.4.0).

## Fase atual: 9 (v0.3.0: pontuação pela letra)

| Fase | Estado |
|---|---|
| 0–5 | ✅ Código completo: catálogo, player, captura, referência, pontuação **v5**, Solo/Festa/Duelo/Desafio, rankings, histórico, as 13 telas |
| 6 Distribuição | ✅ **v0.3.0 publicada (release normal, `latest`)**: https://github.com/Chamfrado/MasterOfNotes/releases/latest. Atualização automática ativa desde a 0.1.2; histórico 0.1.1–0.1.7 abaixo |
| 7 Estabilização | 🔄 SPEC-014: segurança ✅, dependências ✅, arquitetura ✅, Ponytail ✅, docs técnicas ✅; QA sintético da pontuação encerrado no v5; guia do usuário ✅; ⏳ roteiro manual com microfone real |
| 8 YouTube, fila e celular | ✅ **v0.2.0 publicada em 2026-12-05.** [ADR-0005](adr/ADR-0005-youtube.md), [ADR-0006](adr/ADR-0006-lan-access.md), specs [015](../specs/SPEC-015-youtube.md), [016](../specs/SPEC-016-queue.md) e [017](../specs/SPEC-017-mobile.md). Revisão de segurança + E2E real + QA independente (2 ALTOS corrigidos: servidor do celular reescrito sem `tiny_http`) ([evidências](testing/evidence/qa-v0.2.0.md)) |
| 9 Pontuação pela letra | ✅ **v0.3.0 publicada em 2026-12-05.** [ADR-0007](adr/ADR-0007-lyrics-scoring.md), specs [018](../specs/SPEC-018-lyrics-scoring.md) e [019](../specs/SPEC-019-speech-model.md). Modos gate/combinada; letra do LRCLIB, da voz (whisper-base, offline), do UltraStar, das legendas ou colada; rankings separados. QA independente + re-revisão: 18 achados + N1–N7 corrigidos ou aceitos ([evidências](testing/evidence/qa-v0.3.0.md)); E2E real ([evidências](testing/evidence/e2e-v0.3.0-lyrics.md); 4b dispensado pelo proprietário) |
| 10 Voz guia + tela da TV | 🔄 **Em andamento (v0.4.0, plano aprovado em 2026-12-05):** [ADR-0008](adr/ADR-0008-guide-vocal-tv-screen.md), specs [020](../specs/SPEC-020-guide-vocal.md) e [021](../specs/SPEC-021-tv-screen.md), migração 006. Pedidos em 2026-12-05 pelo proprietário, juntos na v0.4.0 (depois da 0.3.0). **Voz guia:** controle de volume da voz original separada, ao ajustar a referência (ouvir onde o cantor entra; sem regra de treino ali) e durante a música (voltar ao tom); a voz separada da música passa a ser guardada (~3 MB por música; o microfone continua sem gravação); voz guia > 0 durante a música = treino; músicas já preparadas ganham "Preparar voz guia" sob demanda; "Alinhar automaticamente" e "Gerar da voz" voltam nas músicas do YouTube usando essa voz. **Modo TV:** segunda janela em tela cheia na TV (tela estendida do Windows) com vídeo + notas + nota ao vivo, letra sincronizada, próximo da fila + QR do celular entre as músicas, Resultado e placar da noite; no notebook, durante a música: pausar/pular/encerrar, volumes (vídeo e voz guia) e navegação livre (biblioteca, YouTube, fila, ajustes). |

Testes em `main`: `pnpm check` (cargo test + Vitest 258) + Playwright 160 + `cargo deny` (avisos e licenças, também semanal), todos verdes; CI do GitHub verde.
Desempenho: todas as metas cumpridas (`docs/testing/performance.md`, `performance-desktop.md`).

## Backlog 0.1.2 (entregue na v0.1.2, exceto o roteiro manual e a calibração com voz real)
- **Publicar como release NORMAL** (não pré-release): sem nenhuma release normal, `releases/latest/download/latest.json` dá 404, e a verificação de atualização da 0.1.1 mostra erro. A primeira release normal resolve isso para quem está na 0.1.1.
- UI de Atualizações: tratar 404 do endpoint como "nenhuma versão nova pelo canal automático" + link para a página de releases (Agente 3).
- UI da sonda de latência: exibir o jitter e recomendar repetir se > 10 ms (SPEC-006 v3 N4) (Agente 3).
- Achados do roteiro manual do proprietário e calibração com voz real (SPEC-006, backlog M1/M2/B1).

## Janela autônoma (2026-11-20, 24 h, autorizada pelo proprietário)
Releases automáticas conforme [release-process.md](release-process.md).
- **0.1.3 ✅ PUBLICADA (2026-11-20):** referência automática a partir do vídeo (SPEC-012 / ADR-0004 B, modelo baixado pelo usuário) + alinhamento automático de referências.
- **0.1.4 ✅ PUBLICADA (2026-11-23, fora da janela, aprovada pelo proprietário):** importação de UltraStar `.txt` (notas + letra; ADR-0002); avisos de licença completos; workflow de release endurecido.
- **0.1.5 ✅ PUBLICADA (2026-11-23, aprovada pelo proprietário):** correções da revisão de segurança (B1, B3–B6).
- **0.1.6 ✅ PUBLICADA (2026-11-23, aprovada pelo proprietário):** aviso quando o microfone falha no meio da música (`audio://error`, Lei 13) + limpeza da auditoria Ponytail.
- **0.1.7 ✅ PUBLICADA (2026-11-24, aprovada pelo proprietário):** aviso de "voz fraca" salvo com a referência extraída (migração 003, T-012-08); `cargo deny` no CI (T-014-06); `cookie`/`url` atualizados (RUSTSEC-2026-0594/0592); limpezas.
- Backlog (vindo do QA da 0.1.3): B2, viés de ±31–36 ms no alinhamento (só registro).
- Fora da janela (dependem do proprietário): calibração com voz real, mudanças na pontuação, licença do produto, análise jurídica do modelo opcional.

## Próximos passos
1. **Proprietário:** roteiro manual (`docs/testing/evidence/vertical-flow.md`), com o microfone liberado na privacidade do Windows.
2. Calibração das tolerâncias com voz real (depende do item 1).

## Bloqueios (ação do proprietário)
| Item | Impacto | Ação necessária |
|---|---|---|
| Licença do produto | `LICENSE` provisório "todos os direitos reservados" | Decidir a licença definitiva |
| Certificado Authenticode (opcional) | aviso do SmartScreen na instalação | Decidir se compra um certificado de assinatura de código |
| Microfone: Realtek padrão mediu −104,8 dBFS | AC-005/006 | Conferir mudo/privacidade do Windows; fazer o teste com voz |
| ffmpeg ausente | Fixtures do checklist de codecs (AC-004) | Instalar ffmpeg ou fornecer vídeos de teste próprios |

## Riscos
- Codecs MKV/AVI no WebView2 (ADR-0003): mitigado com mensagem clara; FFmpeg adiado.
- **Voz-guia do vídeo captada pelo microfone (A2): a −20 dB pontua 99,8 com o usuário calado.** Mitigado por T-004-06 (done): o modo competitivo exige checagem de vazamento aprovada para o dispositivo e o volume atuais.
- YIN: robusto com voz sintética realista (revisão QA). Regras do scorer v1 com injustiças A1–A9, corrigidas no v2 (T-006-06).
- Disco C: com pouca folga: política de builds por crate (docs/agent-coordination.md).

## Decisões pendentes
As do proprietário estão em "Bloqueios" e na janela autônoma (licença, análise jurídica do modelo opcional, rotação opcional da chave de assinatura).
