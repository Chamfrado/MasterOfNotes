# ADR-0007 — Pontuação pela letra: letras da internet, reconhecimento de fala no aparelho e voz em memória

- **Status:** **Aceita** · 2026-12-05 · coordenador (Agente 0), por decisão do proprietário.
- **Leis afetadas:** 10 (Offline First), 12 (pontuação determinística), 14 (dados do usuário: o áudio do microfone não é gravado), 15 (sistema novo), 19 (direitos autorais).

## Contexto
A nota só olha a afinação: cantar "aaa" na nota certa ganha os pontos. O proprietário pediu um modo **opcional** que confira se a pessoa cantou **as palavras certas**. Ele também pediu que o app "identifique a música e pegue a letra sozinho".

## Decisão
1. **Letra esperada por música** (tabela `song_lyrics`, só no banco local). As fontes, em ordem de prioridade para a letra ativa:
   - **manual** (colada ou editada);
   - **UltraStar**;
   - **LRCLIB**;
   - **legendas do YouTube**;
   - **auto**: reconhecimento de fala na voz separada da própria música.

   O usuário pode trocar a fonte ativa e **validar** a letra. Uma letra que não é manual nasce `experimental`.
2. **LRCLIB (https://lrclib.net), a fonte automática pela internet:** banco aberto e gratuito, sem chave, com letras sincronizadas (LRC).
   - **Identificação:** pelos metadados que o app já tem (título/artista do YouTube ou da biblioteca, que o usuário pode corrigir) + duração. A identificação pelo som (AcoustID) fica fora desta versão.
   - **Consentimento:** só busca com **"Buscar letras na internet"** ligado em Ajustes (aceite).
   - **O que sai do PC:** só título, artista e duração, por HTTPS, com User-Agent genérico do app.
   - **Ajuste de tempo:** a sincronia do LRC é a da gravação original. O app estima o deslocamento até o vídeo e registra a confiança.
3. **Reconhecimento de fala offline:** Whisper multilíngue em ONNX, rodando no `ort`/ONNX Runtime que o app já tem.
   - **Instalação:** os pesos são MIT; o **app baixa o modelo** com aceite, de URL fixa e com **SHA-256 fixado**, no mesmo padrão das ferramentas do YouTube (ADR-0005). O modelo exato sai da medição T-019-01 (SPEC-019).
   - **Sem viés:** a letra esperada **nunca** é usada como prompt do reconhecedor, para não favorecer quem não cantou.
4. **Voz do cantor no modo letra:**
   - com o modo ligado, a voz do microfone, já reduzida a 16 kHz, fica **só na memória** durante a música (no máximo 20 min);
   - é analisada **no fim** e então **descartada**;
   - **nunca vai para o disco**, e nenhum arquivo de áudio é criado.

   O que é gravado: a nota, o texto reconhecido por linha e as palavras acertadas.
5. **Determinismo (Lei 12):**
   - a nota da letra é uma função pura (`scoring-engine::lyrics`, `LYRICS_ALGORITHM_VERSION`) do texto reconhecido, que fica salvo em `metrics_json` junto com o id do modelo;
   - com isso, a nota pode ser recalculada sem o modelo;
   - os rankings com letra ficam **separados** por modo, revisão da letra e versão do algoritmo.

## Alternativas descartadas
- **Serviços pagos ou com chave** (Musixmatch, Genius API) e **identificação por áudio na nuvem** (Shazam/ACRCloud): exigem conta ou chave, mandam áudio para fora, ou ambos.
- **Reconhecer a letra ao vivo:** pesado demais para a CPU durante a captura, depois do que foi medido na T-016-03.
- **Gravar a voz em disco** para analisar depois: quebra a promessa da Lei 14.

## Consequências
- **Lei 10:** a rede passa a ter mais dois usos, sempre com aceite: a busca de letra no LRCLIB e o download do modelo de fala.
- **Lei 14:** a página de Privacidade passa a dizer que, no modo letra, a voz fica na memória até o fim da música. "Não é gravado" continua verdadeiro.
- **Lei 19:** as letras são conteúdo de terceiros. Ficam só no banco local do usuário, nunca no repositório nem nos testes (fixtures sintéticas), e o uso é responsabilidade do usuário, como no ADR-0005.
- **Disponibilidade:** o LRCLIB é comunitário e sem garantia. Sem ele, valem as outras fontes.
