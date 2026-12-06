<!--
Proposta do Agente 5 (T-022-17) para a seção [Unreleased] do CHANGELOG.md. O CHANGELOG é do coordenador.
Entra só o que já foi aceito depois da v0.4.0:
- agent-4/improve-scoring: T-022-02 e T-022-09;
- agent-2/improve-pitch: T-022-01;
- agent-2/improve-guide-offset: T-022-06;
- agent-1/improve-hardening: T-022-03.
A entrar quando forem aceitos:
- UX, acessibilidade e textos do Agente 3 (T-022-05);
- mensagens e erros (agent-1/improve-resilience, T-022-13 e T-022-14);
- precisão da âncora (agent-4/improve-anchor, T-022-11).
O algoritmo 6 ainda depende do OK com voz real (SPEC-006; release-process, passo 5).
-->

## [Unreleased]

### Alterado
- **Pontuação, versão 6 do cálculo.**
  - O app agora perdoa o pequeno atraso entre o vídeo e o microfone que ele mesmo causa: até 40 ms, igual na música inteira. Antes, esse atraso podia tirar pontos de quem cantou no tempo, sobretudo em músicas com notas curtas.
  - **Errar a nota continua custando o mesmo.** Atrasar uma nota e adiantar outra também.
  - A mesma voz varia menos de uma apresentação para outra. Nos testes com vozes reais, a variação causada pela sincronia caiu de 4 a 7 pontos para 0 a 1,3.
  - A **voz soprosa** (com muito ar) não é mais lida uma oitava abaixo, e o painel mostra a nota na oitava certa.
  - A nota final pode sair um pouco acima da pontuação parcial mostrada durante a música, porque essa correção é feita no fim.
  - Quem canta **sempre** um pouco atrasado também ganha um pouco, porque abaixo de 40 ms o app não distingue esse atraso do dele. Quem entra sempre uns 150 ms atrasado sobe uns 6 a 7 pontos.
- **As notas antigas não mudam.**
  - Nenhuma nota é recalculada ou apagada. As notas antigas ficam no histórico da música (**Suas apresentações**) com o selo **Versão anterior**.
  - Elas saem do ranking atual: **o ranking de cada música recomeça** com as notas feitas a partir desta versão, que, para quem acerta as notas, podem sair um pouco maiores, sobretudo em músicas com notas curtas.
  - Uma partida ou noite de fila começada antes de atualizar e continuada depois mistura notas das duas versões no placar. Um Duelo em que cada lado cantou numa versão fica sem vencedor.

### Melhorado
- **Voz guia de clipe:** nas músicas do YouTube de karaokê preparadas com o clipe oficial, ajustar à mão o **atraso das notas** agora leva a voz guia junto. Antes, ela ficava fora do tempo das notas.

### Segurança
- **A janela da TV ficou com menos poderes:**
  - ela só alcança os comandos de que precisa para tocar, mostrar e salvar a apresentação;
  - ela não consegue mais apagar vozes guia, reler a biblioteca nem mudar outros ajustes, além do volume do vídeo e do painel de feedback.

### Corrigido
- **Música do YouTube retomada depois de fechar o app:** quem fechava o app no fim do preparo (enquanto a letra era reconhecida ou a voz guia gravada) podia ter dois problemas ao abrir de novo. O preparo terminava com "Este vídeo é de karaokê (sem voz)" numa música já pronta, ou a referência boa era trocada por uma ruim. Agora a referência é mantida.
- **Biblioteca em outro disco:** adicionar uma música do YouTube travava a fila, a biblioteca e o celular enquanto o vídeo era copiado. Agora a cópia acontece sem travar o app.
- **Tentar de novo** numa música do YouTube cuja voz deu poucas notas terminava com um motivo errado ("Este vídeo é de karaokê (sem voz)"). Agora o app explica o que houve e pede o clipe oficial, sem separar a voz de novo.
- **Remover** as ferramentas do YouTube ou o modelo de fala agora apaga também as sobras de instalações interrompidas. Antes, até cerca de 140 MB (ferramentas) e 230 MB (modelo) ficavam no disco.

### Aviso
- **O ranking de cada música recomeça nesta versão.** A pontuação mudou (versão 6 do cálculo), então as notas antigas saem do ranking atual. Elas continuam no histórico, com o selo **Versão anterior**.
