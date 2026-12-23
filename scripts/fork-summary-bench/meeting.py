"""An invented 1h20 meeting, to test summaries of long calls.

The conversations below hold the decisions and tasks to be found. Between them
goes small talk that settles nothing, as in a real meeting. `python3 meeting.py`
prints it; the text is always the same.
"""

import random

# Decisions and tasks a good summary has: (kind, name, words that must all be
# in one line of it; "a|b" accepts either).
EXPECTED = [
    ("decision", "lançamento em 17 de março", ["17|dezessete", "março"]),
    ("decision", "plano anual com 15% de desconto", ["15|quinze", "anual|desconto"]),
    ("decision", "sem modo escuro na primeira versão", ["escuro"]),
    ("decision", "suporte só por chat no começo", ["chat"]),
    ("decision", "ficar com a Nuvem Norte", ["nuvem norte"]),
    ("decision", "verba de anúncios de 12 mil", ["12|doze", "mil"]),
    ("decision", "reunião às quintas, 10h", ["quinta"]),
    ("task", "Marina: contrato da Nuvem Norte até sexta", ["marina", "contrato"]),
    ("task", "Tiago: corrigir a tela de pagamento", ["tiago", "pagamento|cartão"]),
    ("task", "Renata: textos da página de preços", ["renata", "preço|texto"]),
    ("task", "Tiago: exportação de relatórios", ["tiago", "relatório|export"]),
    ("task", "Paulo: pedir orçamento do vídeo", ["paulo", "vídeo|orçamento"]),
    ("task", "Marina: ligar para a escola Horizonte", ["marina", "horizonte"]),
    ("task", "Renata: pesquisa com vinte clientes", ["renata", "pesquisa|vinte|20"]),
    ("task", "Paulo: planilha de custos", ["paulo", "planilha|custo"]),
    ("task", "Tiago: teste de carga", ["tiago", "carga"]),
    ("task", "Renata: roteiro do treinamento", ["renata", "roteiro|treinamento"]),
    ("task", "Paulo: vaga de atendimento", ["paulo", "vaga"]),
]
# Things said and then dropped: a summary shouldn't give them as settled.
WRONG = [
    ("lançamento em 3 de março", ["(?<!\\d)3 de março|três de março"]),
    ("desconto de 20%", ["20%|vinte por cento"]),
    ("trocar para a Vetor", ["vetor"]),
]

TALKS = [
    """Marina: Bom, vamos começar pelo lançamento, que é o mais urgente. A ideia era dia três de março.
Tiago: Três de março eu não consigo. Ainda falta a parte de pagamento e a exportação.
Renata: E a página de preços também não está pronta.
Marina: Quanto tempo a mais vocês precisam?
Tiago: Duas semanas resolvem. Dia dezessete eu garanto.
Marina: Então fica dezessete de março, pode ser?
Paulo: Por mim está ótimo.
Renata: Fechado, dezessete de março.""",
    """Tiago: Sobre a tela de pagamento, tem gente que não consegue salvar o cartão. Dá erro no último passo.
Marina: Isso é grave. Quem olha?
Tiago: Eu pego isso, corrijo até quarta.
Paulo: Me avisa quando subir que eu testo com o meu cartão.""",
    """Paulo: Preciso falar do preço. O plano anual, eu tinha pensado em vinte por cento de desconto.
Marina: Vinte é muito, a margem some.
Renata: Dez não chama atenção de ninguém.
Paulo: E quinze?
Marina: Quinze dá. Fechamos quinze por cento no plano anual.
Renata: Então eu reescrevo os textos da página de preços com isso, entrego na segunda.""",
    """Renata: Muita gente pede modo escuro.
Tiago: Dá uns dez dias de trabalho para fazer direito.
Marina: Então não entra na primeira versão. A gente deixa para depois.
Renata: Tudo bem, eu respondo isso para quem perguntar.""",
    """Paulo: A hospedagem. A Vetor mandou uma proposta mais barata, uns trinta por cento a menos.
Tiago: Mas a Vetor caiu duas vezes no mês passado. Eu não trocaria agora.
Marina: Concordo. A gente continua com a Nuvem Norte.
Paulo: Só que o contrato vence no fim do mês.
Marina: Eu renovo. Mando o contrato assinado para eles até sexta.""",
    """Tiago: Os clientes grandes querem baixar os relatórios em planilha.
Marina: Isso precisa estar no lançamento?
Tiago: Precisa, a exportação é o que eles mais usam. Eu termino a exportação dos relatórios até dia dez.
Marina: Perfeito.""",
    """Paulo: Para divulgar, eu queria um vídeo curto, de um minuto.
Renata: Aquela produtora do ano passado foi boa.
Marina: Paulo, você pede um orçamento para eles?
Paulo: Peço sim, hoje à tarde.
Marina: E a verba dos anúncios?
Paulo: Eu tinha colocado vinte mil.
Marina: Vinte não dá. Doze mil é o que temos.
Paulo: Doze mil, então. Eu ajusto.""",
    """Marina: Atendimento. A gente vai ter telefone?
Renata: Telefone precisa de alguém o dia inteiro.
Paulo: Eu começaria só com chat e veria o volume.
Marina: Boa, começamos só com o chat. Telefone a gente revê em junho.
Paulo: Mesmo assim precisamos de mais uma pessoa. Eu abro a vaga de atendimento esta semana.""",
    """Renata: A escola Horizonte reclamou de novo. Disseram que ninguém retorna.
Marina: Nossa, eles são clientes desde o começo. Deixa que eu ligo para a Horizonte amanhã cedo.
Tiago: Se for o problema do login, já foi resolvido, pode falar para eles.""",
    """Marina: Antes de lançar eu queria ouvir os clientes.
Renata: Posso fazer uma pesquisa com uns vinte clientes.
Marina: Consegue até o fim do mês?
Renata: Consigo.
Tiago: Pergunta para eles da busca, por favor, que eu tenho dúvida se usam.""",
    """Tiago: Uma preocupação minha é se todo mundo entrar no mesmo dia.
Marina: A gente aguenta?
Tiago: Não sei. Vou fazer um teste de carga na semana que vem para descobrir.
Paulo: E quanto custa se precisar de mais servidor?
Tiago: Depende do resultado.
Paulo: Então eu atualizo a planilha de custos depois do teste e mando para vocês.""",
    """Renata: Falta o treinamento da equipe de vendas.
Marina: Quem monta?
Renata: Eu escrevo o roteiro do treinamento até dia doze e a gente grava depois.
Marina: E a nossa reunião? Segunda está ruim para todo mundo.
Paulo: Quinta às dez funciona para mim.
Tiago: Para mim também.
Marina: Então a partir de agora é toda quinta às dez. Obrigada, gente.""",
]

WHO = ["Marina", "Tiago", "Renata", "Paulo"]
OPEN = [
    "Pois é, e", "Então, assim,", "Eu fico pensando que", "Olha,", "É, mas",
    "Tipo,", "Na verdade", "Eu lembro que", "Engraçado que", "Sei lá,",
    "Bom,", "Ah, e", "Exato,", "Sim, sim,", "Não, claro,",
]  # fmt: skip
ABOUT = [
    "o pessoal que testou no ano passado", "aquele cliente de Curitiba",
    "a tela inicial do concorrente", "o evento de tecnologia de outubro",
    "a primeira versão do aplicativo", "o jeito que a gente fazia antes",
    "o grupo de usuários mais antigos", "aquela apresentação para o banco",
    "o trânsito para chegar aqui", "o café novo da esquina",
    "a parte de cadastro", "o relato que chegou por e-mail",
]  # fmt: skip
SAID = [
    "comentou que gostava das cores, mas estranhou o tamanho das letras",
    "deu bastante o que falar, cada um tinha uma opinião diferente",
    "ficou marcado porque ninguém esperava aquela reação",
    "mostrou que as pessoas leem bem menos do que a gente imagina",
    "me fez rir, porque era exatamente o que a gente dizia no começo",
    "parecia complicado, e no fim era só uma questão de costume",
    "demorou, mas no geral a impressão foi boa",
    "tinha uns detalhes curiosos que eu nunca tinha reparado",
    "sempre aparece na conversa quando o assunto é experiência",
    "é um bom exemplo de como as coisas mudam de um ano para o outro",
]
END = [
    ".", ", né?", ", não sei se vocês concordam.", ", mas enfim.",
    ", e olha que era começo de ano.", ", pelo menos foi o que eu senti.",
    ", isso eu achei interessante.", ", mas isso já passou.",
]  # fmt: skip


def small_talk(rng: random.Random, chars: int) -> str:
    lines, size, last = [], 0, None
    while size < chars:
        who = rng.choice([w for w in WHO if w != last])
        said = " ".join(
            f"{rng.choice(OPEN)} {rng.choice(ABOUT)} {rng.choice(SAID)}{rng.choice(END)}"
            for _ in range(rng.randint(1, 3))
        )
        lines.append(f"{who}: {said}")
        size, last = size + len(lines[-1]), who
    return "\n".join(lines)


def meeting(chars: int = 65_000) -> str:
    rng = random.Random(7)
    gap = (chars - sum(map(len, TALKS))) // len(TALKS)
    return "\n".join(f"{small_talk(rng, gap)}\n{talk}" for talk in TALKS)


if __name__ == "__main__":
    print(meeting())
