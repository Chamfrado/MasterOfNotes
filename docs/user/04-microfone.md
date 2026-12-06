# 4. Microfone

[← Biblioteca](03-biblioteca.md) · [Índice](README.md) · [Próximo: Referência melódica →](05-referencia-melodica.md)

A tela **Microfone** prepara o que a pontuação precisa ouvir, em quatro tarefas numeradas, na ordem em que devem ser feitas: o microfone e o nível de entrada, o ruído do ambiente, o teste de vazamento (obrigatório para o ranking) e, só se a nota parecer atrasada, a latência.

![Tela Microfone em quatro cartões numerados: 1. Microfone e nível (Dispositivo de entrada e o medidor Nível ao vivo com o selo Voz detectada e a nota Dó4); 2. Calibração de ruído; 3. Teste de vazamento (obrigatório para o ranking), com o Volume da música; 4. Latência (só se a nota parecer atrasada), com Medir latência e o Ajuste fino da latência.](media/microfone-tela.png)

*Os níveis e a nota da imagem são ilustrativos.*

Na primeira vez, faça as tarefas 1, 2 e 3. A tarefa 4 só é necessária se a nota parecer atrasada ou adiantada.

> **Seu áudio não é gravado.** O app analisa o som do microfone na hora para calcular a nota e descarta o áudio. Veja [Privacidade](12-privacidade.md).

## 1. Microfone e nível

### Dispositivo de entrada

Em **Dispositivo de entrada**, escolha o microfone. **Padrão do sistema** usa o microfone padrão do Windows. O padrão do Windows também aparece na lista com *(padrão)* no nome.

Se aparecer *"Nenhum microfone encontrado. Conecte um e volte a esta tela."*, conecte o microfone e abra a tela de novo.

### Nível ao vivo

Cante uma nota. A barra deve subir, o selo **Voz detectada** deve acender e a nota que você cantou aparece ao lado (por exemplo, *Nota Dó4 · 262 Hz*). O número depois do nome é a oitava: Dó4 é o Dó do meio do piano. Veja o [glossário](14-glossario.md#nome-das-notas).

![Animação: medidor Nível ao vivo.](media/microfone-voz-detectada.gif)

*Na animação: o medidor de nível sobe e desce enquanto alguém canta; o selo Voz detectada acende e mostra a nota Dó4. Níveis ilustrativos.*

- A barra fica **verde** quando há voz (e o selo **Voz detectada** acende), **vermelha** quando o sinal satura (aparece o aviso **Saturando — afaste o microfone**).
- Depois de calibrar, uma linha fina na barra marca o nível do ruído do ambiente. Sua voz precisa passar dessa linha para ser ouvida.
- Com leitor de tela, o medidor se chama **Nível do microfone** e diz o nível em dBFS: o número sobe quando você canta, e perto de 0 o sinal satura. Os selos **Voz detectada** e **Saturando** ficam logo depois dele. O resultado da calibração é lido assim que aparece.

<a id="3-calibração-de-ruído"></a>

## 2. Calibração de ruído

Mede o barulho do ambiente para separar a sua voz do fundo.

1. Fique em silêncio.
2. Clique em **Calibrar** (ou **Calibrar de novo**).
3. Espere 3 segundos sem falar. O botão mostra *"Medindo… silêncio, por favor"*.

![Animação: calibração de ruído.](media/microfone-calibrar.gif)

*Na animação: clique em Calibrar, o botão mostra "Medindo… silêncio, por favor" e depois aparece "Ambiente bom para cantar."*

Resultados possíveis:

| Mensagem | O que fazer |
|---|---|
| *Ambiente bom para cantar.* | Nada. |
| *Ambiente barulhento: a pontuação pode ignorar trechos baixos.* | Feche janelas, desligue ventiladores ou cante mais perto do microfone. |
| *Sinal muito baixo: aproxime o microfone ou aumente o ganho.* | Aproxime o microfone ou aumente o volume de entrada nas configurações de som do Windows. |
| *O microfone está saturando: diminua o ganho de entrada.* | Afaste o microfone ou diminua o volume de entrada no Windows. |

![Resultado da calibração com dois avisos: ambiente barulhento e microfone saturando.](media/microfone-calibrar-problemas.png)

Calibre de novo se trocar de microfone ou de ambiente.

<a id="teste-de-vazamento"></a>

## 3. Teste de vazamento (obrigatório para o ranking)

**Volume da música**, no alto deste cartão, é o volume do vídeo no player (também dá para mudar durante a música). Ele importa para o teste: o teste aprova um volume, e subir acima dele exige testar de novo.

Para uma apresentação **valer ranking**, o microfone **não pode captar a música** que sai das caixas de som. Se captar, o app poderia dar pontos para a voz-guia do vídeo em vez de para você. O teste confere isso.

1. Use fones de ouvido, se tiver.
2. Clique em **Fazer teste** (ou **Testar de novo**).
3. O app toca **10 segundos** de uma música da sua biblioteca, no volume atual. **Fique em silêncio.**

O teste usa uma música que tenha referência melódica (de preferência validada). Se faltar, o app diz o quê e leva até lá:

- biblioteca vazia: *"O teste toca uma música da biblioteca: adicione músicas primeiro."* e o botão **Abrir biblioteca**;
- nenhuma música com referência: *"O teste toca uma música com referência melódica: prepare a referência de uma música primeiro."* e o botão **Preparar referência**, que abre a Biblioteca para você escolher a música. Veja [Referência melódica](05-referencia-melodica.md).

| Selo | Significa |
|---|---|
| **Não feito** | O teste ainda não foi feito. |
| **Aprovado** | Apresentações com este microfone valem ranking até este volume. |
| **Reprovado** | O microfone captou a música. |
| **Refazer (microfone ou volume mudou)** | Você trocou de microfone ou subiu o volume da música acima do volume testado. Baixar o volume não exige refazer. |

![Teste de vazamento aprovado: "Aprovado: as apresentações com este microfone valem ranking até este volume."](media/microfone-vazamento-aprovado.png)

![Teste de vazamento reprovado, com a mensagem "O microfone está captando a voz ou a melodia da música. Use fones de ouvido ou abaixe o volume."](media/microfone-vazamento-reprovado.png)

Se o teste não chegar ao fim, aparece o motivo:

| Mensagem | O que fazer |
|---|---|
| *A música do teste (…) está com a referência vazia. Prepare a referência de novo e repita o teste.* | A mensagem diz qual música o teste usou. Prepare a referência dela de novo (veja [Referência melódica](05-referencia-melodica.md)). |
| *Não foi possível abrir o vídeo da música do teste.* | O vídeo não abriu (formato incompatível ou disco externo desconectado). Veja [O vídeo não toca](13-problemas-e-faq.md#o-vídeo-não-toca--aparece-formato-incompatível). |
| *O teste terminou sem resultado. Tente de novo.* | Faça o teste de novo. |

Se reprovar: **use fones de ouvido** ou **baixe o volume da música** e teste de novo. Enquanto o teste não estiver aprovado, você ainda pode cantar, mas como **treino** (fora do ranking).

<a id="5-latência-atraso"></a>

## 4. Latência (só se a nota parecer atrasada)

Entre você cantar e o app ouvir, e entre o vídeo tocar e o som sair, existe um pequeno atraso: a **latência**. Se ela não for compensada, o app compara sua voz com a nota errada e a pontuação de ritmo cai.

### Medir automaticamente (recomendado)

1. Deixe o volume num nível em que você ouça bem.
2. Clique em **Medir latência**.
3. Vão tocar **8 cliques**. **Bata uma palma junto com cada clique**, perto do microfone.
4. Ao final, o app mostra o atraso medido e salva o ajuste sozinho.

A medição toca os cliques junto com uma música da biblioteca (qualquer uma). Com a biblioteca vazia, o botão fica desativado e aparece *"A medição precisa de uma música na biblioteca (qualquer uma): adicione músicas primeiro."*, com o botão **Abrir biblioteca**.

![Resultado da medição: Latência medida: 142 ms (variação ±9 ms, 8 de 8 palmas). Ajuste salvo.](media/microfone-latencia-auto.png)

*Valores ilustrativos.*

Se a **variação** passar de 10 ms, a medida foi salva, mas é pouco precisa, e o app recomenda medir de novo: *"A variação passou de 10 ms, então a medida é pouco precisa. Recomendamos medir de novo, com palmas secas e o ambiente em silêncio."* Bata palmas curtas e secas, sempre no tempo do clique, num ambiente quieto.

Se não der certo, o ajuste anterior é mantido e aparece o motivo, seguido de *"O ajuste atual foi mantido."*:

| Mensagem | O que fazer |
|---|---|
| *Não detectamos os cliques ou as palmas. Aumente o volume ou bata palmas mais forte.* | Suba o volume, bata palmas mais forte e mais perto do microfone. |
| *A latência medida ficou fora da faixa de −500 a +500 ms. Repita a medição.* | Repita, batendo as palmas no tempo dos cliques. |
| *Não foi possível tocar os cliques.* | O som dos cliques não tocou. Tente de novo; se continuar, feche e abra o app. |
| *A medição terminou sem resultado. Tente de novo.* | Repita a medição. |
| *Medição curta demais: deixe todos os cliques tocarem.* | Repita sem sair da tela. |
| *A medição foi interrompida: deixe os cliques tocarem sem avançar ou voltar.* | Repita sem mexer na música até os cliques acabarem. |
| *Não deu para medir. Bata palmas secas junto com os cliques e tente de novo.* | Repita, com palmas curtas e secas no tempo dos cliques. |
| *A medição da latência não deu resultado. Tente de novo, com palmas secas junto com os cliques.* | Repita, com palmas curtas e secas no tempo dos cliques. |

> **Trocou a saída de som?** A latência depende de por onde o som sai. Se você passar a tocar o som pela TV (HDMI), por uma caixa Bluetooth ou de volta pelo notebook, meça de novo. Veja [O som na TV](19-tela-da-tv.md#o-som-na-tv-refaça-a-medição-da-latência).

### Ajuste fino da latência

Use o controle **Ajuste fino da latência** (de −500 a +500 ms). A regra: *se a pontuação parece atrasada em relação ao que você canta, aumente; se parece adiantada, diminua.*

---

[← Biblioteca](03-biblioteca.md) · [Índice](README.md) · [Próximo: Referência melódica →](05-referencia-melodica.md)
