# Roteiro de teste com voz: algoritmo v6 (T-022-16)

Roteiro para o proprietário, com cerca de 20 minutos de canto. O algoritmo v6 tem duas mudanças, e as duas só foram medidas com voz sintética e com acapellas CC. Este roteiro transforma a voz real em evidência.

As duas mudanças são:

- a sincronia constante de até ±40 ms deixa de tirar pontos (T-022-02);
- o detector de afinação não lê mais a voz soprosa uma oitava abaixo (T-022-01).

A revisão que este roteiro confere é a `docs/testing/evidence/scoring-review-v6.md`, do Agente 4.

**Músicas (Lei 19).** Use a **Música de teste** do projeto (veja o [fluxo vertical](evidence/vertical-flow.md#música-de-teste-t-003-05)) ou músicas suas. Na tabela e no relatório, chame as suas de "própria 1", "própria 2" etc. Não escreva título, artista nem link de vídeo de terceiros.

**O app não grava a sua voz.** A evidência são os números do Resultado e as suas observações. Por isso, anote tudo na hora.

## Antes de começar (cerca de 5 min, uma vez)

1. **Build com o v6.** Use o build que o coordenador indicar e anote a versão (**Ajustes → Atualizações** mostra a versão instalada) e o commit.
2. **Música de teste.** Gere a música de teste fora do repositório, por exemplo em `C:/Karaoke/teste`. Use-a como biblioteca e importe `mon-test-song.mon-melody.json` nas duas versões, `mon-test-song` (com a melodia-guia) e `mon-test-song-karaoke`. Valide o alinhamento das duas.
   - A música dura 31 s e tem 25 notas, de Dó4 a Dó5. Ela tem uma nota curta de 150 ms, duas notas repetidas ligadas, uma pausa de 3,4 s, um salto de quinta e um final longo de 2,6 s.
   - **Cante sempre a versão karaokê.** A versão com guia serve para ouvir a melodia antes e para o exercício 11.
3. **Microfone.** Na tela **Microfone**, faça o seguinte, com o som saindo por onde vai sair na hora de cantar:
   - escolha o dispositivo;
   - calibre o ruído;
   - meça a latência automaticamente;
   - faça o **teste de vazamento com fones**. Ele precisa dar **Aprovado**.
4. **Dificuldade Normal** (**Ajustes → Jogo**), do começo ao fim.
5. **Mesmo lugar, mesmo microfone.** Não mude a distância do microfone nem o volume entre um exercício e outro.

## Exercícios

Em todos, anote na [tabela](#tabela-para-preencher):

- a **nota**;
- a **afinação**, o **ritmo** e a **sustentação** do Resultado;
- o que você sentiu.

"Base" é a **mediana** das três apresentações do exercício 2.

| # | Exercício | O que fazer | O que esperar | Tempo |
|---|---|---|---|---|
| 1 | **Escala lenta e sustentada** | Na tela **Microfone**, olhando o **Nível ao vivo**, cante Dó-Ré-Mi-Fá-Sol subindo e descendo em "aaa", cerca de 2 s por nota, no seu registro confortável. | Cada nota acende **Voz detectada** e mostra o nome certo, **na oitava certa**, sem pular para uma oitava abaixo nem piscar entre duas notas. Anote qualquer nota lida errada. | 2 min |
| 2 | **A mesma música 3 vezes seguidas** | Cante a música de teste (karaokê) três vezes, sem pausa entre elas, em "lá", do jeito mais igual possível. Nos últimos segundos, olhe também a pontuação parcial no painel. | A diferença entre a maior e a menor nota fica em **até cerca de 1,5 ponto**, que é o que o v6 promete para o sistema. A nota final fica **igual ou acima** da parcial do painel, porque a busca de sincronia só roda no fim. Em geral a diferença é pequena (de 0 a 1,3 ponto na voz real). Pode chegar a alguns pontos quando a sincronia da apresentação estava perto do limite de 40 ms. | 3 min |
| 3 | **Nota longa com vibrato** | Cante a música de novo, com o seu vibrato natural em toda nota de 1 s ou mais, principalmente no final de 2,6 s. Se quiser, repita com um vibrato bem largo, de estilo lírico. | Com o vibrato natural, a nota fica **perto da base** (cerca de 2 pontos). Um vibrato bem largo (mais de meio tom para cada lado) **pode cair bastante**: é o achado J2, que ainda não foi conferido com voz real. Anote as duas notas. | 2 min |
| 4 | **Meio tom acima, de propósito** | Ouça a versão com guia e cante tudo meio tom acima, de forma constante (como de Mi para Fá, ou de Si para Dó). | A nota fica perto de **45 a 50 no Normal**, com cerca de 62 no Fácil e 45 no Difícil (medido pelo Agente 4, T-022-18). Desde o T-022-18, o meio tom constante custa só a afinação: o app mede o ritmo e a sustentação no tom em que você cantou. Por isso, a nota final pode sair acima da parcial do painel. Quanto menos constante o desvio, mais baixa a nota: as notas que fogem do seu tom perdem também ritmo e sustentação. | 1 min |
| 5 | **A melodia uma oitava abaixo** | Cante a música inteira uma oitava abaixo. Se a melodia já fica naturalmente uma oitava abaixo para a sua voz, cante uma oitava **acima** (falsete serve). | A nota fica **perto da base** (cerca de 2 pontos): a oitava vale igual. | 1 min |
| 6 | **Murmúrio (boca fechada)** | Cante a música em "hmm", de boca fechada. Se quiser, repita com a **voz soprosa**, cheia de ar, quase sussurrada, mas ainda com altura. | Não há meta: este é o exercício que mede. O painel deve mostrar a nota certa, e não uma oitava abaixo (é a correção da voz soprosa, T-022-01). O ritmo pode cair, porque o início das notas fica menos claro. Anote a diferença para a base. | 2 min |
| 7 | **A TV (segunda tela)** | Conecte a TV, aperte **Windows + P → Estender** e abra **Ajustes → Tela da TV**. Se o som for sair pela TV (HDMI), **feche a tela da TV e refaça a medição da latência antes**. Cante a música de teste com a TV mostrando o jogo e o notebook como controle. | A nota fica **perto da base** (cerca de 2 pontos). Se o ritmo cair muito e as notas parecerem atrasadas, anote por onde saiu o som e o valor da latência medida. | 4 min |
| 8 | **Voz guia ligada** | Numa música **sua** que tenha voz guia (preparada pelo YouTube ou por **Gerar automaticamente**), clique em **Cantar** e suba o controle **Voz guia (G)**. Na pergunta, escolha **Ligar e virar treino**. | Aparece *"Ligar a voz guia?"*, e com **Ligar e virar treino** a apresentação vira **treino**, com o motivo *"Voz guia ligada: esta vez é treino."*. O Resultado mostra o selo de treino, e a apresentação não entra no ranking. A música de teste não tem voz guia, a não ser que você use **Preparar voz guia** nela (❓ a separação pode não reconhecer a melodia sintética como voz). | 2 min |
| 9 | **Calado, com a música nas caixas** | **Tire os fones** e deixe o som sair pelas caixas, no volume de festa. (a) Na tela **Microfone**, faça o **teste de vazamento** sem cantar. (b) Toque a versão **com guia** (se o player pedir, use **Começar como treino**) e fique calado do começo ao fim. | (a) O teste dá **Reprovado**: *"O microfone está captando a voz ou a melodia da música…"*. (b) O player avisa *"O microfone está captando a música — use fones de ouvido."*, e a apresentação é **treino**. Se a nota sair alta, isso é o vazamento, não um erro de cálculo: é exatamente o que o teste impede de valer ranking. Anote a nota. | 3 min |
| 10 | **Volte ao normal** | Ponha os fones e refaça o teste de vazamento. | **Aprovado** de novo, para as próximas apresentações valerem ranking. | — |

## Tabela para preencher

Copie a tabela para um arquivo ou papel. O modo é "valendo" ou "treino", conforme o Resultado. O total fica perto de 0,65 × afinação + 0,20 × ritmo + 0,15 × sustentação.

| # | Música | Modo | Nota | Afinação / ritmo / sustentação | Observação |
|---|---|---|---|---|---|
| 1 | — | — | — | — | notas lidas errado: |
| 2a | Música de teste (karaokê) | | | | parcial no painel: |
| 2b | Música de teste (karaokê) | | | | parcial no painel: |
| 2c | Música de teste (karaokê) | | | | parcial no painel: |
| 3 | Música de teste (karaokê) | | | | vibrato natural / largo: |
| 4 | Música de teste (karaokê) | | | | |
| 5 | Música de teste (karaokê) | | | | oitava abaixo ou acima: |
| 6 | Música de teste (karaokê) | | | | murmúrio / soprosa: |
| 7 | Música de teste (karaokê) | | | | som pela TV ou pelo notebook; latência: |
| 8 | própria 1 | | | | |
| 9a | — | — | — | — | teste de vazamento: |
| 9b | Música de teste (com guia) | | | | aviso apareceu? |

**Registro:**

- data;
- versão e commit;
- microfone (modelo ou tipo) e fones usados;
- voz (grave, média ou aguda);
- latência medida;
- dificuldade (Normal).

## O que fazer com os resultados

Mande a tabela preenchida e o registro ao **coordenador**. Ele compara cada linha com a revisão do v6:

| Exercício | Onde comparar em `scoring-review-v6.md` | O que conta como problema |
|---|---|---|
| 2 (3 vezes) | P8 e "Voz real": a mesma voz varia de 0 a 1,3 ponto no v6 | Diferença acima de cerca de 3 pontos sem você ter cantado diferente. Pode haver ainda variação da sincronia que o v6 não absorveu. |
| 2 (parcial × final) | "O v6": a final pode passar a parcial | A final **bem abaixo** da parcial. Uma final alguns pontos acima é esperada quando a sincronia da apresentação estava ruim: anote. |
| 3 (vibrato) | J2 e P2: ±100 c dá 99,9, e ±120 c dá 78,3 | O vibrato natural tirando mais que cerca de 2 pontos. Com o lírico, a queda é a evidência que falta para decidir o J2. |
| 4 (meio tom) | "Ritmo e sustentação no tom do cantor (T-022-18)": +100 c constante entre 45 e 55 no Normal (SPEC-006 A4(c) revisada) | Nota **perto da base** (a desafinação não está sendo cobrada), ou bem abaixo de 45 com um desvio que você sentiu constante e com o ritmo da base. |
| 5 (oitava) | P6: de 99,8 a 100 | Queda acima de cerca de 2 pontos |
| 1 e 6 (escala, murmúrio, soprosa) | T-022-01, do Agente 2: a voz soprosa não lê mais uma oitava abaixo | Nota lida uma oitava abaixo, ou o painel perdendo a voz |
| 7 (TV) | J1: a sincronia de ±40 ms | Nota bem abaixo da base com a latência remedida |
| 8 (voz guia) | Guia do usuário, [Voz guia](../user/18-voz-guia.md) | A apresentação valendo ranking com a voz guia ligada |
| 9 (caixas) | Guia do usuário, [Teste de vazamento](../user/04-microfone.md#teste-de-vazamento) | Teste **Aprovado** sem fones e com volume alto, ou a apresentação valendo ranking |

Qualquer resultado fora do esperado vira um achado com o exercício, a linha da tabela e o registro. A decisão de manter o v6 numa release é do coordenador e do proprietário (SPEC-006 e `release-process.md`, passo 5).
