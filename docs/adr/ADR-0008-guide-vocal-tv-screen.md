# ADR-0008 — Voz guia guardada em disco e tela da TV numa segunda janela

- **Status:** **Aceita** · 2026-12-05 · coordenador (Agente 0), por decisão do proprietário.
- **Leis afetadas:** 08 (desempenho ao vivo), 09 (menor privilégio), 14 (dados do usuário: o áudio do microfone não é gravado), 16 (acessibilidade), 19 (direitos autorais).

## Contexto
O proprietário pediu duas coisas para a v0.4.0.

**Voz guia.** Poder ouvir a voz original da música, com volume ajustável:
- no ajuste da referência melódica, para ver onde o cantor entra;
- ao cantar, para quem se perder no tom.

A voz separada já existe em memória sempre que a separação roda (SPEC-012/016), mas é descartada ao fim.

**Tela da TV.** O notebook vai ligado a uma TV como tela estendida:
- a TV mostra o jogo (vídeo, notas, letra, fila, placar);
- o notebook continua livre para navegar e controlar.

## Decisão
1. **A voz separada da música é guardada**, por decisão do proprietário (~3 MB por música).
   - **Onde:** `app_data/guides/<song_id>.m4a`, AAC mono a 96 kbps, codificado pelo ffmpeg das ferramentas do YouTube (ADR-0005).
   - **Sincronia:** `songs.guide_offset_ms` (migração 006) diz onde cai a amostra 0 no tempo do vídeo.
   - **O que muda e o que não muda:** a regra "o Rust nunca grava áudio" (contracts §2.5) passa a ter uma exceção: **só a voz da música**, derivada de um arquivo que o usuário já tem. **O áudio do microfone continua nunca gravado** (Lei 14 intacta).
   - **Direitos autorais (Lei 19):** a voz é derivada de um arquivo do próprio usuário e fica só no PC dele, como a referência e a letra. Nada vai para o repositório.
2. **Tocar a voz guia:**
   - um `<audio>` oculto, preso ao `<video>` (que segue sendo o relógio), com a correção de deriva;
   - o arquivo chega por um comando que devolve os bytes. O escopo do protocolo de assets continua só na pasta da biblioteca (Lei 09).
3. **Voz guia ao cantar = treino.** Ouvir o cantor original enquanto canta não é uma execução justa:
   - a 1ª vez que ela soa (volume > 0) tira a competição, como a busca no vídeo;
   - a análise da letra é pulada, porque ouviria a voz guia pelas caixas.
4. **Tela da TV = segunda janela (`tv`) do mesmo app**, aberta pelo Rust em tela cheia no monitor que não é o principal.
   - **A janela da TV é dona da execução:** vídeo, sincronia e ticks ao vivo. A âncora do `sync_performance` é o instante de chegada, e o `Channel` só chega à WebView que o criou.
   - **O notebook é controle remoto,** por eventos `tv://command` → TV e `tv://status` → notebook (~4 Hz, Lei 08).
   - **Capability `tv` mínima** (Lei 09): só eventos. Nada de diálogos, opener ou updater.
   - **Ciclo de vida:** fechar a janela principal fecha a TV. A TV fechada no meio de uma música aborta a execução, e nada é gravado.

## Consequências
- **Disco:** ~3 MB por música com voz guia. Ajustes mostra o total e permite apagar tudo.
- **Músicas antigas** precisam de "Preparar voz guia":
  - **biblioteca:** o áudio vem da WebView, como no "Gerar automaticamente";
  - **YouTube:** o app baixa de novo, e isso falha se o vídeo saiu do ar.
- **Música da biblioteca sem as ferramentas do YouTube:** a voz guia pede para instalar o ffmpeg (com aceite). Fica um só formato e um só caminho.
- **Latência:** o som sai pela saída padrão do Windows (HDMI, quando é a padrão), que tem outra latência. O guia orienta a refazer o teste de latência.
- **Uma WebView a mais em memória.** A medição fica em `docs/testing/performance-desktop.md`.
- O ajuste atual **"Modo TV"**, que só aumenta o texto, passa a se chamar **"Texto grande"**, para não confundir com a tela da TV.

## Alternativas rejeitadas
- **Tocar a voz guia em tempo real sem guardar** (separar ao abrir a música): leva ~10–20 s por música e disputa a CPU com a fila.
- **WAV sem codificador:** ~21 MB por música.
- **Um codificador Opus/Vorbis em Rust:** dependência nova só para isto, e o ffmpeg já existe.
- **Dois `<video>`, um em cada janela:** dois relógios de áudio e deriva entre eles.
- **Repassar os ticks do notebook para a TV por evento:** quebra a regra de fluxos rápidos por `Channel` e soma latência ao orçamento de 80 ms.
- **Espelhar a tela do notebook na TV:** o notebook ficaria preso ao jogo, e o pedido era o contrário.
