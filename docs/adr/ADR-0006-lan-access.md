# ADR-0006 — Acesso pelo celular na rede local

- **Status:** **Aceita** · 2026-12-05 · coordenador (Agente 0), por decisão do proprietário.
- **Leis afetadas:** 09 (Secure by Default), 10 (Offline First), 15 (sistema novo).

## Contexto
Durante uma festa, as pessoas querem pôr músicas na fila sem parar a que está tocando e sem ir ao PC. Todo mundo está no mesmo Wi-Fi.

## Decisão
1. **Servidor HTTP embutido no app**, desligado por padrão. O host liga na tela da Fila ou em Ajustes. Roda em threads próprias, fora da thread de UI e do áudio (Lei 08). Servidor mínimo com `std::net::TcpListener` + `httparse`: cabeçalho de até 8 KB, corpo de até 4 KB, prazo de 5 s, um pedido por conexão e até 16 conexões. O `tiny_http` foi descartado na QA da v0.2.0, porque não tinha limite de cabeçalho nem timeout ([qa-v0.2.0.md](../testing/evidence/qa-v0.2.0.md)).
2. **Acesso por QR code** com a URL `http://<ip-da-rede-local>:<porta>/?t=<token>`.
   - O token tem 128 bits aleatórios.
   - Muda a cada vez que o servidor liga e em "Gerar novo código", o que derruba todos os celulares.
   - Nunca é gravado em disco.
3. **O celular só pode** ver a fila e quem está cantando, buscar na biblioteca e no YouTube, adicionar músicas à fila (com o nome de quem vai cantar) e escolher o clipe oficial de um karaokê. **Não pode** remover, reordenar, tocar, mudar ajustes nem ler arquivos.
4. **A página do celular** é uma segunda entrada do frontend (`mobile.html`), servida a partir dos assets já embutidos no app.

## Modelo de ameaça e controles
| Ameaça | Controle |
|---|---|
| Alguém na mesma rede sem o QR | Token obrigatório em toda chamada de `/api/*`, comparado em tempo constante; sem token = 401 sem detalhes |
| Acesso de fora da rede local (port forwarding, IP público) | Só aceita origem de IP privado/loopback (10/8, 172.16/12, 192.168/16, 169.254/16, 127/8, fc00::/7, fe80::/10); o resto = 403 |
| Abuso (spam de músicas, busca sem parar) | Limite por IP; corpo de no máximo 4 KB; nome de quem canta com até 40 caracteres; fila com até 100 itens |
| Injeção em processo/arquivo | URLs só do YouTube e validadas como na SPEC-015; nada do celular vira caminho de arquivo nem argumento livre |
| XSS na página do celular | Texto sempre como texto (React); `Content-Type` correto; `X-Content-Type-Options: nosniff`; CSP restrita na página |
| Token vazado (alguém fotografou o QR) | "Gerar novo código" e desligar o servidor |
| Leitura de arquivos do PC | Só serve `mobile.html` e `/assets/*` do bundle; sem diretório e sem caminho do usuário |

Não há TLS: é tráfego local de uma festa, e um certificado autoassinado assusta o celular sem dar proteção real. O conteúdo trafegado são nomes de pessoas e de músicas; não passa senha nem dado sensível (Lei 13).

## Consequências
- Na primeira vez, o Windows Firewall pergunta se libera o app. O guia orienta a liberar **só em rede privada**.
- Lei 10: o servidor não usa a internet. A busca no YouTube feita pelo celular passa pelo yt-dlp do PC (ADR-0005).
