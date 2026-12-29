# Práticas de desenvolvimento em teste

Aprovadas pelo Abel em 26/12/2026, para os próximos 3 PRs que mexem no
funcionamento do app. Vieram da
[Fábrica](https://github.com/DeskLabs-OpenSource/Fabrica) (licença MIT). Só
ficam se mostrarem ganho: veja [Resultado](#resultado).

## 1. Ver o teste falhar

- Um teste novo só vale depois de ser visto falhando. Desfaça o conserto, ou
  estrague a regra que ele guarda, veja o vermelho e restaure.
- Diga antes quais testes devem falhar. Se nenhum falhar, o teste é fraco.
- Vale também para avaliadores, como os de `scripts/fork-*-bench`: dê a eles uma
  resposta errada de propósito (decisão invertida, prazo trocado).
- Faça isso numa cópia descartável, nunca num commit. Depois, confira com
  `git diff` que o código certo voltou.
- Em módulos de regras puras, como `due.rs` e `names.rs`, o
  [cargo-mutants](https://crates.io/crates/cargo-mutants) faz isso sozinho. Copie o módulo para um
  projeto pequeno fora do repositório: assim ele não compila o app inteiro.

## 2. Revisão fria nos PRs de risco

- **Quando:** a mudança toca em gravação, sincronia ou backup, no
  `dashboard.db`, em envio para a nuvem, em contas ou chaves, ou em atualização e
  instaladores. Texto, cores e documentação não precisam.
- **Quem:** um agente que não participou da construção. Ele recebe o PR, os
  arquivos e a pergunta "o que quebra se isto for para o Mac do Abel hoje?". Não
  recebe as conclusões de quem escreveu nem a lista do que parece frágil.
- **O que entrega:** o que bloqueia, o que é importante e o que é suspeita, cada
  achado com arquivo, linha e o que acontece por causa dele. Preferência de estilo
  não é achado. Ele não conserta nada.
- **Uma rodada só.** Quem escreveu corrige o que bloqueia e confere a correção.
  Se a mesma peça tiver um segundo defeito, pare de remendar e repense o desenho.
- O resumo da revisão vai na seção Testing do PR. Falha de segurança ainda aberta
  não vai: o repositório é público. Conte ao Abel na conversa.

## 3. Dizer o que não foi medido

- A seção Testing termina com **Não medido:** e o que ninguém rodou. "Nada" só
  vale se for verdade.
- O que depende de um Mac entra também em "Ainda não conferido num Mac de
  verdade", em [APRENDIZADOS.md](APRENDIZADOS.md).
- "Funciona" e "passou" só depois de rodar e ler a saída.

## 4. Usar antes de crescer

- A cada versão, o Abel recebe de 3 a 5 itens daquela lista para conferir no Mac,
  os de maior risco primeiro, cada um em um passo curto.
- O que ele confere sai da lista. O que falha vem antes de recurso novo grande.

## Resultado

Cada PR do teste acrescenta uma linha. Os tokens são os que o agente de revisão
informou; sem esse número, escreva "não medido".

| PR  | Defeitos achados pela sabotagem                                                | Defeitos achados pela revisão          | Tokens da revisão |
| --- | ------------------------------------------------------------------------------ | -------------------------------------- | ----------------- |
| 33  | 0 no app; 1 teste fraco (apagar uma chamada não conferia a faixa do microfone) | 5                                      | 175 mil           |
| 35  | 0                                                                              | 4                                      | 105 mil           |
| 34  | 0 (o teste novo falhou como previsto com o padrão invertido)                   | não houve: não muda gravação nem dados | não medido        |

Depois do terceiro, o Abel decide se as práticas ficam e se vale um fork da
Fábrica. O critério: pelo menos um defeito real que os testes automáticos
deixaram passar, por um custo que ele aceite.
