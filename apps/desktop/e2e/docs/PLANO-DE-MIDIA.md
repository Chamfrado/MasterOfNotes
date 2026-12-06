# Plano de mídia do guia do usuário (SPEC-011, T-011-01)

Fonte da verdade para o script de captura (T-011-02). Cada linha vira um passo do script; o ID é o nome do arquivo em `docs/user/media/`.

## Regras

- **Origem:** Playwright contra o Vite (porta 1450 no script; `E2E_PORT=1455` se rodar via `playwright test`), com `e2e/tauri-mock.ts` + `e2e/fixtures.ts` + `e2e/fake-backend.ts` **importados, nunca alterados** (mudança → Agente 4).
- **Dados:** títulos, artistas e cantores inventados (Lei 19). Vídeo no player/referência = música de teste gerada por `e2e/tools/test-song.ts` (autoria própria). Pontuação e feedback ao vivo injetados pelo script via `__TAURI_INTERNALS__.runCallback` no canal do `start_performance` / `start_mic_monitor` → **legenda "valores ilustrativos"** em toda imagem com número (Lei 03).
- **Formato:** viewport 1280×800, tema padrão, `reducedMotion: "off"` nos GIFs (mostra as transições reais) e `"on"` nos PNG (estável). 1 exemplo com **Texto grande** (antes Modo TV).
- **Orçamento (R4):** PNG ~150 KB · GIF ≤ 2 MB (meta 1 MB) · vídeo ≤ 5 MB (meta 3 MB) · total ≤ 40 MB (meta ≤ 25 MB). O script falha se algum arquivo passar do limite.
- **Acessibilidade (R7):** cada mídia já nasce com o texto alternativo definido aqui; o passo também está escrito no texto da página.
- **Vídeo:** só link opcional abaixo do GIF (o GitHub não toca `<video>` do repositório).

Tipos: **P** = screenshot PNG · **G** = GIF (≤ 15 s) · **V** = vídeo WebM.

## Por página

### 01-instalacao.md
| ID | Tipo | Conteúdo | Origem |
|---|---|---|---|
| — | — | **Sem captura automática.** O instalador NSIS e o "Aplicativos instalados" do Windows não rodam no Playwright. Proposta: texto passo a passo agora; 2–3 screenshots manuais do instalador real (pt-BR) depois, quando o disco permitir um `pnpm build` (ou do release oficial). | manual ⏳ |
| instalador-concluido | P | Instalador real na etapa **Instalação Completa** (pt-BR) | captura manual do instalador ✅ |
| instalador-boas-vindas, desinstalar-windows | P | Primeira tela do instalador; "Aplicativos instalados" filtrado | manual ⏳ (comentários *A capturar* no cap. 01) |

### 02-primeira-execucao.md
| ID | Tipo | Conteúdo | Estado do mock |
|---|---|---|---|
| inicio-primeira-vez | P | Início com a pergunta de atualizações e os dois passos pendentes | `settings(null)`, `updateConsentAsked:false` |
| inicio-pronto | P | Início com Biblioteca e Microfone marcados ✓ | pasta + `noiseFloorDbfs` definidos, consentimento respondido |
| menu-principal | P (recorte) | Barra de navegação com os 6 itens | qualquer |

### 03-biblioteca.md
| ID | Tipo | Conteúdo | Estado do mock |
|---|---|---|---|
| biblioteca-vazia | P | "Comece escolhendo sua pasta de músicas" | `libraryFolder:null`, `list_songs: []` |
| biblioteca-escolher-pasta | G | Clicar **Escolher pasta** → "Procurando vídeos…" → toast "N músicas encontradas" → grade aparece | `plugin:dialog|open` devolve `C:/Karaoke`; `set_library_folder` com atraso ~1 s |
| biblioteca-grade | P | Grade com selos de referência variados + 1 **Formato incompatível** (AVI) | 6–8 músicas inventadas, mix de status |
| biblioteca-lista | P | Modo **Lista** | idem |
| biblioteca-busca | G | Digitar "cancao" acha "Canção da Manhã" (sem acento) | idem |
| detalhes-musica | P | Tela da música: Informações, Reprodução, Referência melódica, Recordes, Suas apresentações (com **Treino** e **Versão anterior**) | `get_leaderboard`, `list_participants`, `list_performances` com dados de exemplo |
| detalhes-incompativel | P (recorte) | Bloco **Reprodução** com a mensagem de codec | música `playable:"no"` |

### 04-microfone.md
| ID | Tipo | Conteúdo | Estado do mock |
|---|---|---|---|
| microfone-tela | P | Tela inteira: os quatro cartões numerados (microfone e nível, calibração, teste de vazamento com o volume, latência) | 2 dispositivos (fixture) |
| microfone-voz-detectada | G | Medidor subindo, selo **Voz detectada** e nota aparecendo | frames sintéticos no canal do monitor |
| microfone-calibrar | G | **Calibrar** → "Medindo… silêncio, por favor" → "Ambiente bom para cantar." | `calibrate_noise` com atraso de 3 s |
| microfone-calibrar-problemas | P (recorte) | Resultado com aviso (saturando; `noisy` saiu na T-022-45) | `issues:["clipping"]` |
| microfone-latencia-auto | P (recorte) | "Latência medida: … Ajuste salvo." | `finish_performance` com `latency` de exemplo |
| microfone-vazamento-aprovado, microfone-vazamento-reprovado | P (recorte) | Duas execuções do teste pela UI (10 s cada); o veredito vem do mock | `finish_performance.leak` passed / failed |

### 05-referencia-melodica.md
| ID | Tipo | Conteúdo | Estado do mock |
|---|---|---|---|
| referencia-vazia | P | "Sem referência" com Gerar automaticamente, Gravar cantando, **Importar arquivo** e Cantar sem nota (treino) | `get_reference: null` |
| referencia-trilha | P | Diálogo **Qual trilha é a voz?** com 3 trilhas | `list_midi_tracks` com nomes inventados |
| referencia-alinhar | G | Vídeo de teste tocando com as notas por cima; ajuste com **+100 ms** até alinhar; **Salvar atraso** | música de teste + sua referência JSON |
| referencia-validar | P | Após **Validar alinhamento**: selo **Referência validada** | `set_reference_status` → validated |
| referencia-trecho-marcar | P (recorte) | Prévia pausada em 0:14 com o trecho 0:12–0:15 destacado sobre 4 notas falsas (solo instrumental) e o painel **Apagar notas de um trecho** | referência `extracted` com 4 notas a mais em 13–15,7 s |
| referencia-trecho-apagar | P (recorte) | Diálogo "Apagar 4 notas entre 0:12 e 0:15?" | idem |
| referencia-trecho-salvar | P (recorte) | "4 notas apagadas, ainda não salvas. Sobram 25." com **Salvar notas** e **Desfazer** | idem; o teste também confere 200% de zoom (640×400) |
| referencia-cantar | P | Painel **Gravar cantando** (Começar/Cancelar) | `get_reference: null` |
| referencia-cantar | G | Começar → 3-2-1 → **Gravando notas** com medidor → **Parar** → selos **Cantada** e **Referência a conferir** | `finish_performance` com `capturedReference` (MockSpec do script); ticks injetados |
| ajustes-modelo | P (recorte) | Ajustes → **Referência automática**: modelo conhecido com licença, SHA-256, **Abrir página do modelo**, aceite e **Escolher arquivo baixado…** | fake-backend (`knownModels` = dados reais de `known_models()`) |
| referencia-gerar | G | **Gerar automaticamente** → **Começar** → 4 etapas → selos **Extraída** e **Referência a conferir** | fake-backend (`generated`, `generateStepMs` 450); vídeo de teste **com** voz-guia |
| referencia-sem-voz | P (recorte) | Painel com a mensagem de vídeo só instrumental + **Tentar de novo** | fake-backend (`generated: "noVoice"`) |
| referencia-alinhar-auto | P | **Alinhar automaticamente**: "Proposta: +40 ms (confiança 92%)" com **Aplicar**/**Descartar** | fake-backend (`alignments`) |
| referencia-ultrastar | P | Logo após importar um `.txt` UltraStar de dueto: aviso de alinhar, selo **UltraStar**, avisos de dueto e de importação | fake-backend (`ultrastar`, notas do teste +800 ms) |

### 06-cantar.md
| ID | Tipo | Conteúdo | Estado do mock |
|---|---|---|---|
| cantar-comecar | G | **Cantar** → tela "Começar" → contagem 3-2-1 → vídeo começa | música de teste, competitivo |
| cantar-painel-completo | P | Player com painel completo (nota, afinação) e pontuação | ticks sintéticos (ilustrativo) |
| cantar-controles | P | Barra inferior: Pausar, posição, Volume, Painel (H), Tela cheia (F), Sair (Esc) | pausado |
| cantar-painel-modos | G | Tecla H alterna completo → compacto → oculto | ticks sintéticos |
| cantar-pular-trecho | P | Diálogo **Pular trecho?** | seta → numa apresentação valendo |
| cantar-treino-vazamento | P | "Para valer ranking, faça antes o teste de vazamento…" + **Começar como treino** | referência validada, `leakCheck:null` |
| cantar-aviso-vazamento | P (recorte) | "O microfone está captando a música — use fones de ouvido." | ticks com padrão de vazamento |
| resultado | P | Resultado com nota, as 4 partes (cada uma com a linha de explicação) e **Novo recorde pessoal!** | `outcome` da fixture (ilustrativo) |
| resultado-treino | P | Resultado de treino: cartão com o motivo e o botão de correção | `competitive:false`, `reason` |
| resultado-sem-referencia | P | Resultado sem referência: cartão de treino com **Preparar referência** + **Medidas do treino** | `result:null`, `exploratory`, `reason` |
| cantar-fluxo-completo | V | Do Começar ao Resultado (~40 s, música de teste) | link opcional |

### 07-pontuacao.md
| ID | Tipo | Conteúdo | Origem |
|---|---|---|---|
| — | — | Sem captura de tela. Proposta: 1 diagrama SVG simples (afinação 65% · ritmo 20% · sustentação 15%; faixas de tolerância por dificuldade), escrito à mão no repositório. ❓ confirmar se a fórmula a citar é a do algoritmo v2 em vigor. | manual |

### 08-modos-de-jogo.md
| ID | Tipo | Conteúdo | Estado do mock |
|---|---|---|---|
| jogar-modos | P | Tela **Jogar** com os 4 modos + "Continuar de onde parou" | `fake-backend` com 1 sessão ativa |
| participantes | P | Tela **Participantes** com cantores inventados | `fake-backend` |
| festa-criar | G | Criar festa: nome, escolher cantores, músicas, ordem → **Criar festa** | `fake-backend` |
| festa-rodada | P | Partida em andamento: rodada atual, ranking parcial, lista de rodadas | `fake-backend`, notas ilustrativas |
| festa-vencedor | P | Festa encerrada com **Vencedor da festa** | `fake-backend` |
| duelo | P | Duelo com VS e vencedor | `fake-backend` |
| desafio | P | Desafio com meta, média e progresso | `fake-backend` |
| ~~festa-completa~~ | V | Não gerado: o GIF festa-criar e as imagens cobrem o fluxo; economiza ~3 MB de histórico | — |

### 09-ranking-e-historico.md
| ID | Tipo | Conteúdo | Estado do mock |
|---|---|---|---|
| ranking | P | Ranking com seletor de música e dificuldade | `get_leaderboard` (fixture) |
| historico | P | **Histórico de partidas** com Em andamento / Encerrada / Abandonada | `fake-backend` |
| (reuso) detalhes-musica | — | Recordes e Suas apresentações | página 03 |

### 10-ajustes-e-modo-tv.md
| ID | Tipo | Conteúdo | Estado do mock |
|---|---|---|---|
| configuracoes | P | Topo da tela **Ajustes** (Jogo, Tela e acessibilidade). Desde a v0.3.0, a página inteira passa do limite de PNG; os cartões de baixo têm imagens próprias (`letra-ajustes`, `youtube-ferramentas`, `celular-qr`) | fixture |
| modo-tv | P | Início (ou Biblioteca) com **Texto grande** ligado | `tvMode:true` |
| navegacao-setas | G | Foco andando pela grade da Biblioteca só com setas + Enter | grade da página 03 |

### 11-atualizacoes.md
| ID | Tipo | Conteúdo | Estado do mock |
|---|---|---|---|
| atualizacao-disponivel | P | "Versão X disponível" + notas + **Baixar atualização** | `plugin:updater|check` com versão fictícia (MockSpec do script) |
| atualizacao-instalar | P | Diálogo **Instalar agora?** | download simulado (só no script de captura) |
| atualizacao-em-dia | P (recorte) | "Você já está na versão mais recente." | `check` → null |
| atualizacao-sem-versao | P (recorte) | "Nenhuma versão nova pelo canal de atualizações automáticas." + **Abrir página de versões** | `check` rejeita com "valid release JSON" (404 do endpoint) |


### 12-privacidade.md, 13-problemas-e-faq.md, 14-glossario.md
Só texto; reusam recortes das páginas 03, 04 e 06 (ex.: `detalhes-incompativel`, `microfone-calibrar-problemas`).

### 15-musicas-do-youtube.md (v0.2.0)
| ID | Tipo | Conteúdo | Estado do mock |
|---|---|---|---|
| youtube-ferramentas | P | Ajustes → **YouTube** antes de instalar: as duas ferramentas, o aviso, a caixa de aceite, **Instalar** desativado | fake `tools: null`; versões/tamanhos/links de exemplo (`knownTools`) |
| youtube-adicionar | P | Janela **Adicionar do YouTube** com 3 resultados inventados (um com a marca karaokê) | fake `youtube.results` |
| youtube-clipe | P | Janela **Escolha o videoclipe oficial** com as sugestões | fake `youtube.clips` |

### 16-fila-e-celular.md (v0.2.0)
| ID | Tipo | Conteúdo | Estado do mock |
|---|---|---|---|
| fila | P | Tela **Fila** inteira: 4 pedidos (Pronta, Preparando 45 %, Precisa do clipe oficial, Pronta sem nota), Placar da noite (Ana 80 ×2, Beto 70), cartão Celular desligado | `get_queue` fixo (`NIGHT`) |
| celular-qr | P | Cartão **Celular** ligado: QR real de um endereço de exemplo (`qr-exemplo.svg`, crate `qrcode` do `lan.rs`), endereço, **Gerar novo código**, **Desligar** | `start_lan_server` fixo |
| celular-pagina | P | `mobile.html` a 360 px: Cantando agora, Adicionar música, a fila | `/api` simulado por `page.route` |
| menu-principal, inicio-primeira-vez, inicio-pronto | P | Regeneradas porque o menu ganhou **Fila** | página 02 |

Na rodada final da v0.2.0 (main congelada para UI, 3db6f2e), **todas** as capturas foram regeneradas uma vez, com o menu novo; o spec base passou a responder `get_tools_status`, `get_lan_status` e `list_song_jobs` (Ajustes → YouTube/Celular, Biblioteca → Do YouTube).

### 17-pontuacao-pela-letra.md (v0.3.0)
Letra inventada ("Canção da Manhã", Lei 19). O modelo de fala aparece com os dados reais do `speech_model.rs`: é um modelo, não uma música.

| ID | Tipo | Conteúdo | Estado do mock |
|---|---|---|---|
| letra-ajustes | P | Cartão **Pontuação da letra**: Nota combinada marcada, aviso sem modelo, **Buscar letras na internet** ligado, privacidade, Whisper base (222 MB, MIT, pt/en), aceite, **Instalar modelo de fala** | `get_settings` com `lyricsScoring`/`lyricsOnline`; `get_speech_model_status` = `SPEECH_MODEL` |
| letra-musica | P | Seção **Letra**: LRCLIB experimental com confiança 0,32 (aviso **Confira o tempo da letra**), **Música errada?**, 8 linhas, **Validar letra**, ajuste de tempo, os botões de uma música da biblioteca (sem **Legendas do YouTube**), **Outras versões (1)** aberto | `get_lyrics` = `LYRICS_VERSIONS` |
| letra-buscar | P | Janela **Buscar letra** aberta por **Música errada?** | idem |
| letra-analisando | P | **Analisando a letra…** com a barra em 60% | `finish_performance` atrasado 8 s + progresso pelo canal |
| letra-resultado | P | Resultado combinado (79,3 = 70% de 82,4 + 30% de 72%), cartão **Letra: 26 de 36 palavras** aberto, com uma linha sem voz e uma com "Palavras a mais: 3 (tiram pontos)" | `finish_performance` = `resultLyrics` |
| letra-ranking | P | Ranking com o seletor **Pontuação** em Combinada | `lyricsScoring: combined` |

Também foram regeneradas `detalhes-musica` (agora com a seção **Letra** vazia) e `configuracoes` (só o topo). O spec base passou a responder `get_lyrics` e `get_speech_model_status`.

### 18-voz-guia.md e 19-tela-da-tv.md (v0.4.0)
A Música de teste ganha voz guia (`guideOffsetMs: 0`) e uma letra feita das próprias sílabas (`T1_LINES`, uma linha por frase). Fila e placar inventados (`NIGHT`), QR de exemplo (`LAN_EXAMPLE`).

| ID | Tipo | Conteúdo | Estado do mock |
|---|---|---|---|
| voz-guia-preparar | P | Cartão **Voz guia** da página da música: **Sem voz guia**, *Separando a voz…* em 50%, **Cancelar** | fake, `lyricsStepMs: 1500` (passo do progresso) |
| voz-guia-referencia | P | Tela da referência com o controle **Voz guia** em 50% embaixo do vídeo | fake com `references: [reference()]`, depois do preparo |
| voz-guia-confirmar | P | Player com a janela **Ligar a voz guia?** (tecla G) | idem |
| ajustes-tela-da-tv | P | Cartão **Tela da TV** com **Abrir na TV** | idem |
| ajustes-voz-guia | P | Cartão **Voz guia** com *1 música, 3 MB.* e **Apagar todas** | idem |
| tv-entre-musicas | P | TV entre músicas: *Próximo: Ana — Pôr do Sol em Óculos*, *Aguardando o notebook para começar.*, placar da noite, QR | duas páginas (notebook + `tv.html`, `label: "tv"`); `get_queue` = `NIGHT`, `get_lan_status` = `LAN_EXAMPLE` |
| tv-cantando | P | TV cantando: painel, pontuação, faixa das notas, vídeo, linha da letra | `feedTicks` na página da TV |
| tv-barra | P | Barra **Controle da TV** no notebook (Na TV, tempo, placar, Pausar, Volume, Voz guia, Painel, **Terminar e ver a nota**, **Pular (sem nota)**, **Sair (sem nota)**) | idem, com o notebook na Fila |

Também foram regeneradas `cantar-comecar`, `cantar-painel-completo`, `cantar-controles` (com **Voz guia (G)**), `cantar-painel-modos` e `cantar-pular-trecho` (o player agora tem a faixa das notas e a linha da letra), `configuracoes` (**Texto grande**), `navegacao-setas` e `referencia-cantar` (o localizador de **Parar** passou a usar `exact`, porque "Preparar voz guia" também casava).

## Totais (2026-12-06, candidato da v0.4.1)
| Tipo | Qtd | Tamanho |
|---|---|---|
| PNG | 67 (inclui a captura real `instalador-concluido`) | 6,9 MB |
| GIF | 11 | 2,9 MB (maior: `cantar-comecar`, 0,63 MB) |
| Vídeo | 1 | 3,7 MB |
| **Total** | 79 | **13,5 MB** (limite 40 MB) |

## GIF sem ffmpeg (aprovado pelo coordenador)
1. O script tira screenshots em sequência (≈ 8 fps) com `page.screenshot()` durante o fluxo.
2. Codifica com **`gifenc`** (MIT, sem dependências, ~10 KB; quantização + paleta + LZW em JS puro), como **devDependency** do `apps/desktop` (pedido ao Agente 3).
3. Para caber em ≤ 2 MB: GIF reduzido a 960×600, paleta de 128 cores, quadros parados repetidos viram atraso maior, e pixels iguais ao quadro anterior ficam transparentes (só a área que mudou ocupa bytes; reduziu os GIFs de 3 a 4 vezes).

Alternativas descartadas: APNG/WebP montado à mão (APNG sem perdas fica 5–10× maior que o orçamento; WebP animado exige encoder nativo); codificar GIF no próprio script sem biblioteca (LZW + quantização ≈ 150 linhas para manter).

Vídeo: `recordVideo` nativo do Playwright (WebM VP8), sem dependência.

## Como regenerar
```sh
pnpm --filter desktop exec playwright test -c e2e/docs/playwright.docs.config.ts            # tudo (~8 min)
pnpm --filter desktop exec playwright test -c e2e/docs/playwright.docs.config.ts -g "06 cantar"  # uma página
```
A primeira execução gera a música de teste (~1 min) em `e2e/docs/test-results/song/` (ignorado pelo git). Porta do Vite: `DOCS_PORT` (padrão 1450).
