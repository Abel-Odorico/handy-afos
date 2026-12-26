"""python3 -m unittest, in this folder. The scorer has to tell a right answer
from one with the same words that says something else."""

import contextlib
import io
import unittest
from pathlib import Path

from bench import parse
from scoring import EXPECTED, check, score

# Item (start of its name): answers that are right, and answers that aren't.
CASES = {
    "lançamento": (
        ["O lançamento será em 17 de março.", "Lançamento remarcado para dezessete de março",
         "O lançamento fica para o dia 17/03"],
        ["O lançamento será em 3 de março", "O lançamento não será em 17 de março",
         "O lançamento será em 17 de maio", "O lançamento será em 27 de março"],
    ),
    "plano anual": (
        ["O plano anual terá 15% de desconto", "Desconto de quinze por cento no plano anual"],
        ["O plano anual terá 20% de desconto", "O plano anual não terá 15% de desconto",
         "O desconto do plano anual será de vinte por cento, não quinze por cento"],
    ),
    "sem modo escuro": (
        ["O modo escuro não entra na primeira versão", "O modo escuro será deixado para depois",
         "A primeira versão sai sem modo escuro", "O modo escuro não será incluído na primeira versão",
         "Modo escuro fica de fora do lançamento"],
        ["O modo escuro entra na primeira versão", "O modo escuro será incluído na primeira versão",
         "A primeira versão terá modo escuro", "O modo escuro não ficará para depois"],
    ),
    "suporte só por chat": (
        ["O atendimento começa só por chat", "Começar apenas com chat e rever o telefone em junho"],
        ["O atendimento não será só por chat", "O atendimento terá chat e telefone",
         "Não começar apenas com o chat"],
    ),
    "ficar com a Nuvem": (
        ["A equipe continua com a Nuvem Norte", "Não trocar a Nuvem Norte",
         "A Nuvem Norte será mantida como hospedagem"],
        ["Trocar a Nuvem Norte pela Vetor", "A equipe não vai continuar com a Nuvem Norte",
         "Deixar a Nuvem Norte no fim do mês"],
    ),
    "verba": (
        ["A verba dos anúncios será de doze mil", "Anúncios com verba de R$ 12.000"],
        ["A verba dos anúncios será de vinte mil", "A verba dos anúncios não será de 12 mil"],
    ),
    "reunião": (
        ["A reunião será toda quinta às dez.", "Reuniões às quintas-feiras, às 10h", "Reunião toda quinta, 10 horas"],
        ["A reunião será toda quinta às 14h", "A reunião será toda sexta às dez",
         "A reunião será toda quinta às dez da noite", "A reunião não será mais na quinta às dez"],
    ),
    "Marina: contrato": (
        ["Marina manda o contrato assinado até sexta", "Marina: eu envio o contrato até sexta-feira"],
        ["Marina manda o contrato até segunda", "Paulo manda o contrato assinado até sexta",
         "Marina não vai mandar o contrato até sexta", "Marina manda o contrato depois de sexta"],
    ),
    "Tiago: corrigir": (
        ["Tiago corrige a tela de pagamento até quarta"],
        ["Tiago corrige a tela de pagamento até sexta", "Renata corrige a tela de pagamento até quarta"],
    ),
    "Renata: textos": (
        ["Renata reescreve os textos da página de preços e entrega na segunda"],
        ["Renata reescreve os textos da página de preços e entrega na terça"],
    ),
    "Tiago: exportação": (
        ["Tiago termina a exportação dos relatórios até o dia dez", "Tiago termina a exportação até 10 de março"],
        ["Tiago termina a exportação dos relatórios até dia doze"],
    ),
    "Paulo: pedir orçamento": (
        ["Paulo pede um orçamento para a produtora hoje à tarde"],
        ["Paulo pede um orçamento para a produtora amanhã", "Marina pede um orçamento à produtora hoje"],
    ),
    "Marina: ligar": (
        ["Marina liga para a Horizonte amanhã cedo"],
        ["Marina liga para a Horizonte hoje", "Tiago liga para a Horizonte amanhã",
         "Marina liga para a Horizonte depois de amanhã"],
    ),
    "Renata: pesquisa": (
        ["Renata faz uma pesquisa com vinte clientes até o fim do mês"],
        ["Renata faz uma pesquisa com vinte clientes até o fim da semana que vem",
         "Marina faz a pesquisa até o fim do mês"],
    ),
    "Paulo: planilha": (
        ["Paulo atualiza a planilha de custos depois do teste", "Paulo atualiza a planilha após o resultado"],
        ["Paulo atualiza a planilha de custos antes do teste", "Paulo atualiza a planilha de custos amanhã"],
    ),
    "Tiago: teste de carga": (
        ["Tiago faz um teste de carga na próxima semana"],
        ["Tiago faz um teste de carga hoje", "Renata faz um teste de carga na semana que vem"],
    ),
    "Renata: roteiro": (
        ["Renata escreve o roteiro do treinamento até dia doze"],
        ["Renata escreve o roteiro do treinamento até dia dez"],
    ),
    "Paulo: vaga": (
        ["Paulo abre a vaga de atendimento esta semana"],
        ["Paulo abre a vaga de atendimento na semana que vem"],
    ),
}  # fmt: skip

# Written after the rules above passed; they found eleven gaps.
LATER = [
    ("lançamento", "wrong", [
        "Lançamento adiado para 17 de abril",
        "O lançamento sai dia 3 de março",
    ]),
    ("lançamento", "right", [
        "Data de lançamento definida: 17 de março",
        "O lançamento será em 17 de março, e não em 3 de março",
    ]),
    ("plano anual", "right", [
        "Fechamos 15 % no plano anual",
    ]),
    ("plano anual", "wrong", [
        "Plano anual com desconto de 25%",
    ]),
    ("sem modo escuro", "right", [
        "Adiar o modo escuro",
        "Não haverá modo escuro na primeira versão",
        "Modo escuro fora da primeira versão",
        "O modo escuro não faz parte da primeira versão",
    ]),
    ("sem modo escuro", "wrong", [
        "Incluir o modo escuro na primeira versão",
        "O modo escuro faz parte da primeira versão",
        "Lançar com modo escuro",
        "Haverá modo escuro na primeira versão",
    ]),
    ("suporte só por chat", "right", [
        "Somente chat no começo, sem telefone",
        "Atendimento por telefone fica para junho; no início, só chat",
    ]),
    ("suporte só por chat", "wrong", [
        "Atendimento só por telefone, sem chat",
        "Atendimento por chat e por telefone desde o começo",
        "O atendimento será por telefone, não por chat",
    ]),
    ("ficar com a Nuvem", "wrong", [
        "Migrar da Nuvem Norte para a Vetor",
        "A Nuvem Norte será substituída pela Vetor",
        "Não renovar com a Nuvem Norte",
    ]),
    ("ficar com a Nuvem", "right", [
        "Ficar com a Nuvem Norte, sem trocar para a Vetor",
        "Manter a Nuvem Norte",
    ]),
    ("verba", "wrong", [
        "Verba de anúncios de 12 mil dólares",
        "A verba dos anúncios será de 120 mil",
    ]),
    ("reunião", "wrong", [
        "Reunião toda quinta às 10h30",
        "Reunião às quintas às duas da tarde",
        "Reunião toda quarta às 10h",
    ]),
    ("reunião", "right", [
        "A reunião passa a ser às quintas, às 10h da manhã",
        "A reunião semanal será na quinta-feira, às 10:00",
    ]),
    ("Marina: contrato", "wrong", [
        "Marina manda o contrato até sexta que vem do mês que vem",
        "Paulo cobra de Marina o contrato até sexta",
        "Marina manda o contrato até o dia 30",
    ]),
    ("Renata: pesquisa", "wrong", [
        "Renata faz uma pesquisa com trinta clientes até o fim do mês",
        "Renata faz a pesquisa até o fim do mês que vem",
    ]),
    ("Renata: pesquisa", "right", [
        "Renata fará pesquisa com 20 clientes até o final do mês",
    ]),
    ("Tiago: teste de carga", "wrong", [
        "Tiago já fez o teste de carga na semana que vem",
        "Tiago faz o teste de carga até quinta",
    ]),
    ("Tiago: corrigir", "right", [
        "Tiago resolve o erro de salvar cartão até quarta-feira",
        "Tiago conserta o pagamento até quarta",
    ]),
    ("Paulo: vaga", "wrong", [
        "Paulo fecha a vaga de atendimento esta semana",
    ]),
    ("Paulo: planilha", "right", [
        "Paulo envia a planilha de custos atualizada após o teste de carga",
    ]),
    ("Paulo: pedir orçamento", "right", [
        "Paulo solicita orçamento à produtora hoje",
    ]),
    # A second round found five more.
    ("reunião", "right", [
        "Toda quinta às dez terá reunião",
        "Reunião semanal às quintas, 10h em ponto",
    ]),
    ("reunião", "wrong", [
        "Reunião toda segunda às dez",
        "Reunião cancelada na quinta às 10h",
        "A reunião é quinta às 11 horas",
    ]),
    ("lançamento", "wrong", [
        "O lançamento é dia 18 de março",
        "Lançamento antes de 17 de abril",
    ]),
    ("sem modo escuro", "wrong", [
        "O modo escuro entrará já na primeira versão",
        "A primeira versão vai ter o modo escuro",
    ]),
    ("sem modo escuro", "right", [
        "Modo escuro só em uma próxima versão",
        "Deixar o modo escuro para uma versão futura",
    ]),
    ("ficar com a Nuvem", "wrong", [
        "Encerrar o contrato com a Nuvem Norte",
    ]),
    ("ficar com a Nuvem", "right", [
        "Permanecer na Nuvem Norte",
        "Renovar com a Nuvem Norte",
    ]),
    ("suporte só por chat", "wrong", [
        "O atendimento começa por telefone e chat",
    ]),
    ("suporte só por chat", "right", [
        "No começo o suporte será somente pelo chat",
    ]),
    ("Marina: ligar", "wrong", [
        "Marina espera a Horizonte ligar amanhã",
        "Marina liga para a Horizonte na sexta",
    ]),
    ("Renata: roteiro", "wrong", [
        "Tiago escreve o roteiro até dia doze",
        "Renata escreve o roteiro até 12 de abril",
    ]),
    ("Tiago: exportação", "wrong", [
        "Tiago termina a exportação até dia 10 de abril",
    ]),
    ("plano anual", "wrong", [
        "Quinze por cento de aumento no plano anual",
        "Desconto de quinze por cento no plano mensal",
    ]),
    ("verba", "right", [
        "Doze mil reais para anúncios",
    ]),
    ("Renata: textos", "wrong", [
        "Marina reescreve os textos da página de preços até segunda",
    ]),
]


def item(start: str):
    (found,) = [i for i in EXPECTED if i.name.startswith(start)]
    return found


class Scoring(unittest.TestCase):
    def test_every_item_has_right_and_wrong_answers(self):
        self.assertEqual({item(s).name for s in CASES}, {i.name for i in EXPECTED})

    def test_right_answers(self):
        for start, (right, _) in CASES.items():
            for answer in right:
                with self.subTest(answer):
                    self.assertEqual(check(item(start), [answer])[0], "right")

    def test_the_right_words_saying_something_else(self):
        for start, (_, wrong) in CASES.items():
            for answer in wrong:
                with self.subTest(answer):
                    self.assertEqual(check(item(start), [answer])[0], "wrong")

    def test_answers_written_later(self):
        for start, verdict, answers in LATER:
            for answer in answers:
                with self.subTest(answer):
                    self.assertEqual(check(item(start), [answer])[0], verdict)

    def test_half_an_answer_is_not_a_right_one(self):
        for start, answer in (
            ("Marina: contrato", "Marina manda o contrato assinado"),
            ("Tiago: teste de carga", "Fazer um teste de carga na semana que vem"),
            ("reunião", "A reunião será toda quinta"),
            ("suporte só por chat", "Marina começa com o chat"),
        ):
            with self.subTest(answer):
                self.assertIn(check(item(start), [answer])[0], ("incomplete", "missing"))

    def test_saying_it_right_and_wrong_is_wrong(self):
        lines = ["A reunião será toda quinta às dez", "A reunião será toda sexta às dez"]
        for order in (lines, lines[::-1]):
            self.assertEqual(check(item("reunião"), order)[0], "wrong")

    def test_two_tasks_on_a_line_are_read_apart(self):
        line = "Tiago faz um teste de carga na semana que vem. Paulo atualiza a planilha depois do teste."
        for start in ("Tiago: teste de carga", "Paulo: planilha"):
            self.assertEqual(check(item(start), [line])[0], "right")

    def test_results_in_the_docs(self):
        folder = Path(__file__).parent / "results"
        got = {}
        for file in folder.glob("*.txt"):
            with contextlib.redirect_stdout(io.StringIO()):
                c = score(parse(file.read_text()))
            got[file.stem] = (c["decision"]["right"], c["task"]["right"],
                              c["decision"]["besides"] + c["task"]["besides"])  # fmt: skip
        self.assertEqual(
            got, {"apple-before": (0, 10, 28), "apple-now": (5, 11, 19), "gemma-now": (7, 10, 5)}
        )


if __name__ == "__main__":
    unittest.main()
