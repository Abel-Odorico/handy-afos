"""Checks what a summary says against what the meeting settled.

Finding the right words isn't enough: "dark mode is in the first version" has
the words of the decision and says the opposite. So each item is looked for by
its subject, and then its date, time, amount, person and direction must all
match. What was got wrong is told apart from what is only incomplete.
"""

import re
from dataclasses import dataclass, field

import meeting

PEOPLE = [w.lower() for w in meeting.WHO]
NUMBERS = {
    "dois": 2, "duas": 2, "três": 3, "quatro": 4, "cinco": 5, "seis": 6, "sete": 7, "oito": 8,
    "nove": 9, "dez": 10, "onze": 11, "doze": 12, "treze": 13, "quatorze": 14, "catorze": 14,
    "quinze": 15, "dezesseis": 16, "dezessete": 17, "dezoito": 18, "dezenove": 19, "vinte": 20,
    "trinta": 30, "quarenta": 40, "cinquenta": 50,
}  # fmt: skip
MONTHS = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto",
          "setembro", "outubro", "novembro", "dezembro"]  # fmt: skip
WEEKDAYS = ["segunda", "terça", "quarta", "quinta", "sexta", "sábado", "domingo"]
NOT = r"\b(?:não|nunca|jamais|nem|sem)\b"


@dataclass
class Item:
    kind: str
    name: str
    # Every one of these is in a sentence about this item, and none of `other`.
    about: list[str]
    other: str = r"$^"
    # Dates, times and amounts: each must be there, and no other of its type.
    facts: dict = field(default_factory=dict)
    # Tasks: who does it, and by when.
    owner: str = ""
    due: str = ""
    # Decisions with a direction: words that say it, and that say the opposite.
    yes: str = ""
    no: str = ""
    # Details that make it wrong whatever else it says.
    never: str = r"$^"


def normal(text: str) -> str:
    """Lowercase, with numbers as digits: "doze mil" and "12.000" are "12 mil"."""
    text = text.lower()
    words = "|".join(NUMBERS)
    text = re.sub(
        rf"\b(vinte|trinta|quarenta|cinquenta) e (um|uma|{words})\b",
        lambda m: str(NUMBERS[m[1]] + NUMBERS.get(m[2], 1)),
        text,
    )
    text = re.sub(rf"\b({words})\b", lambda m: str(NUMBERS[m[1]]), text)
    text = re.sub(r"\b(\d+)[.,]?000\b", r"\1 mil", text)
    text = re.sub(r"\bàs (\d{1,2})(?: horas)? e meia\b", r"às \1h30", text)
    # "On the 17th, not the 3rd" is about the 17th.
    text = re.sub(r", (?:e )?não (?:em |no |na |às |dia |com |de )*\d[^,.;]*", "", text)
    return re.sub(r"\b(\d+) ?(?:%|por cento)", r"\1%", text)


def facts(text: str) -> dict[str, set]:
    """The dates, times and amounts a normalized sentence gives, by type."""
    found: dict[str, set] = {k: set() for k in ("day", "month", "weekday", "hour", "percent", "thousand", "when")}
    for day, month in re.findall(r"\b(\d{1,2})(?:º)? de (" + "|".join(MONTHS) + r")\b", text):
        found["day"].add(int(day))
        found["month"].add(MONTHS.index(month) + 1)
    for day, month in re.findall(r"\b(\d{1,2})/(\d{1,2})\b", text):
        found["day"].add(int(day))
        found["month"].add(int(month))
    found["day"] |= {int(d) for d in re.findall(r"\bdia (\d{1,2})\b", text)}
    ordinal = r"(?! (?:versão|parte|etapa|fase|vez|opção|reunião))"
    for before, day in re.findall(rf"(\b(?:depois|após|a partir) d?[aeo]? ?)?\b({'|'.join(WEEKDAYS)})s?(?:-feira)?\b{ordinal}", text):
        found["weekday"].add(f"depois de {day}" if before else day)
    hours = r"\b(às )?(\d{1,2})(?:(?:h|:)([0-5]\d)| ?(h|horas))?\b(?! ?%| mil)( da (?:tarde|noite))?"
    for at, number, minutes, unit, late in re.findall(hours, text):
        if not (at or minutes or unit):
            continue
        hour = int(number) + int(minutes or 0) / 60
        found["hour"].add(hour + 12 if late and hour < 12 else hour)
    found["percent"] = {int(n) for n in re.findall(r"\b(\d+)%", text)}
    found["thousand"] = {int(n) for n in re.findall(r"\b(\d+) mil\b", text)}
    for name, pattern in {
        "hoje": r"\bhoje\b",
        "amanhã": r"(?<!depois de )\bamanhã\b",
        "depois de amanhã": r"\bdepois de amanhã\b",
        "esta semana": r"\b(?:n?esta|n?essa|desta) semana\b",
        "semana que vem": r"\bsemana que vem\b|\bpróxima semana\b",
        "fim do mês": r"\b(?:fim|final) d(?:o|este) mês\b",
        "mês que vem": r"\bmês que vem\b|\bpróximo mês\b",
        "depois do teste": r"\b(?:depois|após) d?o (?:teste|resultado)",
        "antes do teste": r"\bantes do (?:teste|resultado)",
    }.items():
        if re.search(pattern, text):
            found["when"].add(name)
    return found


def said(text: str, pattern: str) -> set[bool]:
    """Whether `pattern` is affirmed, denied or both, where it shows up."""
    return {
        not re.search(NOT + r"(?: [\w-]+){0,3} ?$", text[: m.start()])
        for m in re.finditer(pattern, text)
    }


def judge(item: Item, sentence: str) -> tuple[str, str] | None:
    """`None` if the sentence isn't about the item. Otherwise "right",
    "incomplete" or "wrong", and why."""
    text = normal(sentence)
    if re.search(item.other, text) or not all(re.search(a, text) for a in item.about):
        return None
    found = facts(text)
    if again := re.search(item.never, text):
        return "wrong", f'"{again[0]}"'
    if item.kind == "task" and re.search(r"\bjá\b", text):
        return "wrong", "given as done"
    if item.yes:
        right, opposite = said(text, item.yes), said(text, item.no)
        ways = right | {not o for o in opposite}
        if not ways:
            return None
        if ways == {False}:
            return "wrong", "says the opposite"
        if len(ways) == 2:
            return "incomplete", "says one thing and its opposite"
    elif re.search(r"\b(?:não|nunca|jamais|nem)\b|\bcancel|\bdesist", text):
        return "wrong", "says the opposite"
    if item.facts and not any(found[k] for k in item.facts):
        return None
    for kind, value in item.facts.items():
        if found[kind] - {value}:
            return "wrong", f"{kind} {sorted(found[kind] - {value})}, not {value}"
    if gone := [k for k in item.facts if not found[k]]:
        return "incomplete", f"no {', '.join(gone)}"
    if item.kind == "task":
        named = [p for p in re.findall(r"\w+", text) if p in PEOPLE]
        if named and named[0] != item.owner:
            return "wrong", f"{named[0].title()}, not {item.owner.title()}"
        # Every deadline given as a day of the month was in March.
        if found["month"] - {3}:
            return "wrong", "another month"
        dues = found["weekday"] | found["when"] | {f"dia {d}" for d in found["day"]}
        if dues - {item.due}:
            return "wrong", f"{', '.join(sorted(dues - {item.due}))}, not {item.due}"
        if gone := [w for w, ok in (("person", named), ("deadline", dues)) if not ok]:
            return "incomplete", f"no {', '.join(gone)}"
    return "right", ""


def sentences(line: str) -> list[str]:
    return [s for s in re.split(r"(?<=[.;!?])\s+|,? mas ", line) if s.strip()]


def check(item: Item, lines: list[str]) -> tuple[str, str]:
    """What the whole list says about an item. A list that also says it wrong
    can't be trusted, so one wrong line outweighs a right one."""
    verdicts = [(v, s) for line in lines for s in sentences(line) if (v := judge(item, s))]
    for wanted in ("wrong", "right", "incomplete"):
        for (verdict, why), sentence in verdicts:
            if verdict == wanted:
                return verdict, f"{why}: {sentence}" if why else ""
    return "missing", ""


def score(report: dict) -> dict:
    """Prints how a report did, and returns the counts."""
    counts = {}
    for kind, label in (("decision", "DECISION"), ("task", "TASK")):
        items = [i for i in EXPECTED if i.kind == kind]
        results = {i.name: check(i, report[label]) for i in items}
        extra = [
            line for line in report[label] if not any(judge(i, s) for i in items for s in sentences(line))
        ]
        verdicts = [v for v, _ in results.values()]
        counts[kind] = {v: verdicts.count(v) for v in ("right", "incomplete", "wrong", "missing")}
        counts[kind]["besides"] = len(extra)
        print(f"{label}: {counts[kind]['right']}/{len(items)} right, " + ", ".join(
            f"{n} {v}" for v, n in counts[kind].items() if v != "right"
        ))  # fmt: skip
        for name, (verdict, why) in results.items():
            if verdict != "right":
                print(f"  {verdict}: {name}" + (f" ({why})" if why else ""))
        for line in extra:
            print("  besides:", line)
    # Prose packs several items in a sentence, so it's read clause by clause.
    prose = [clause for line in report["SUMMARY"] for clause in line.split(", ")]
    opening = [
        (i.name, why)
        for i in EXPECTED
        for verdict, why in [check(i, prose)]
        if verdict == "wrong"
    ]
    counts["opening"] = len(opening)
    for name, why in opening:
        print(f"wrong in the opening: {name} ({why})")
    return counts


EXPECTED = [
    Item("decision", "lançamento em 17 de março", [r"lança"], r"export|relatóri",
         facts={"day": 17, "month": 3}),
    Item("decision", "plano anual com 15% de desconto", [r"anual|desconto"], facts={"percent": 15},
         never=r"\baument|\bmensa"),
    Item("decision", "sem modo escuro na primeira versão", [r"escuro"], r"\brespond|\bpergunt",
         yes=r"\bdepois\b|\bfora\b|\badi(?:ad|ar|ou)|\bfutur|\bposterior|\bpróxim|\bexclu|\bsem (?:o )?modo escuro",
         no=r"\bentra|\binclu|\bter[áã]?\b|\btem\b|\bhaver|\blançad|\bfeit|\bfar|\bfaz|\bimplementad|\bestar|\bcom (?:o )?modo escuro"),
    Item("decision", "suporte só por chat no começo", [r"\bchat\b"],
         yes=r"\b(?:só|apenas|somente|exclusivamente|unicamente)(?: \w+){0,3} chat\b",
         no=r"\bchat e (?:\w+ )?telefone|\btelefone e (?:\w+ )?chat|\b(?:sem|não por|não com) (?:o )?chat"),
    Item("decision", "ficar com a Nuvem Norte", [r"nuvem norte"],
         yes=r"\bcontinu|\bmant|\bfic|\bperman|\bsegu|\brenov",
         no=r"\btroc|\bsair|\bsai\b|\bdeix|\bcancel|\babandon|\bmigr|\bsubstitu|\bencerr"),
    Item("decision", "verba de anúncios de 12 mil", [r"anúnci|verba|orçament|divulga"],
         facts={"thousand": 12}, never=r"dólar"),
    Item("decision", "reunião às quintas, 10h", [r"reuni"], facts={"weekday": "quinta", "hour": 10}),
    Item("task", "Marina: contrato da Nuvem Norte até sexta", [r"contrato"], r"venc",
         owner="marina", due="sexta"),
    Item("task", "Tiago: corrigir a tela de pagamento até quarta",
         [r"\b(?:corrig|corrij|consert|resolv|arrum)", r"pagamento|cartão"], r"\btest",
         owner="tiago", due="quarta"),
    Item("task", "Renata: textos da página de preços até segunda", [r"\btexto"],
         owner="renata", due="segunda"),
    Item("task", "Tiago: exportação de relatórios até dia 10", [r"\bexport"], r"confirm|pergunt",
         owner="tiago", due="dia 10"),
    Item("task", "Paulo: pedir orçamento do vídeo hoje", [r"\bped|\bsolicit", r"orçament|cotaç"], r"pergunt|respond",
         owner="paulo", due="hoje"),
    Item("task", "Marina: ligar para a escola Horizonte amanhã", [r"horizonte", r"\blig|\bfal|\bcontat"],
         r"login", owner="marina", due="amanhã", never=r"\besper|\baguard"),
    Item("task", "Renata: pesquisa com vinte clientes até o fim do mês", [r"\bpesquisa"],
         owner="renata", due="fim do mês", never=r"\b(?!20\b)\d+ clientes"),
    Item("task", "Paulo: planilha de custos depois do teste", [r"\bplanilha"], r"relatóri",
         owner="paulo", due="depois do teste"),
    Item("task", "Tiago: teste de carga na semana que vem", [r"teste de carga"], r"planilha",
         owner="tiago", due="semana que vem"),
    Item("task", "Renata: roteiro do treinamento até dia 12", [r"\broteiro"], owner="renata", due="dia 12"),
    Item("task", "Paulo: vaga de atendimento esta semana", [r"\bvaga\b"], owner="paulo", due="esta semana", never=r"\bfech"),
]  # fmt: skip
