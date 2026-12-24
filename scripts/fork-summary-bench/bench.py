"""How well a model summarizes a 1h20 meeting, with the app's own prompts.

    swiftc -O apple.swift -o /tmp/apple
    python3 bench.py --apple /tmp/apple                 # Apple Intelligence
    python3 bench.py --url http://localhost:11434/v1 --model gemma4:e4b-it-q4_K_M

The meeting is invented (meeting.py). `--way old` runs what the app did before
long calls got their own path, with the prompts of that time (`--rust`, from
`git show 8da5134:src-tauri/src/fork/summaries.rs`). The steps mirror write_report in
src-tauri/src/fork/summaries.rs; the prompts are read from
summary_prompts.rs, in Portuguese.
"""

import argparse
import json
import re
import subprocess
import time
import unicodedata
import urllib.request
from pathlib import Path

import meeting

RUST = Path(__file__).parent / "../../src-tauri/src/fork/summary_prompts.rs"
SAME_PART, OTHER_PART = 0.5, 0.92
SMALL_WORDS = set(
    "a o as os e de da do das dos em no na um uma uns para pelo pela por com que ao sera serao "
    "foi the an to of in on for and is be will with by".split()
)


rust = RUST


def prompt(name: str) -> str:
    source = rust.read_text()
    found = re.search(rf'const {name}: &str =\s*"(.*?)(?<!\\)";', source, re.S)
    text = re.sub(r"\\\n\s*", "", found.group(1))
    return text.replace('\\"', '"')


def in_old_language(text: str) -> str:
    return f"{text}\nKeep the labels in English, but write the content in this language: pt-BR."


def in_language(text: str) -> str:
    return f"{text}\nEscreva tudo em português do Brasil, mesmo que o texto esteja em outra língua."


class Model:
    def __init__(self, args):
        self.args, self.calls, self.failed = args, 0, []
        self.apple = args.apple and subprocess.Popen(
            [args.apple], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
        )

    def ask(self, instructions: str, text: str) -> str | None:
        """`None` when the model refused or failed."""
        self.calls += 1
        if self.apple:
            request = {"instructions": instructions, "text": text, "old": self.args.way == "old"}
            self.apple.stdin.write(json.dumps(request) + "\n")
            self.apple.stdin.flush()
            answer = json.loads(self.apple.stdout.readline())
        else:
            answer = self.post(f"{instructions}\n\n<transcript>\n{text}\n</transcript>")
        if self.args.verbose:
            print(f"--- {self.calls} ({len(text)} chars)\n{answer}")
        if answer.get("error"):
            self.failed.append(answer["error"][:200])
        return answer.get("text")

    def post(self, content: str) -> dict:
        body = {
            "model": self.args.model,
            "messages": [{"role": "user", "content": content}],
            "reasoning_effort": "none",
            **json.loads(self.args.extra),
        }
        request = urllib.request.Request(
            f"{self.args.url}/chat/completions",
            json.dumps(body).encode(),
            {"Content-Type": "application/json"},
        )
        try:
            with urllib.request.urlopen(request, timeout=900) as r:
                return {"text": json.load(r)["choices"][0]["message"]["content"]}
        except OSError as e:
            return {"error": str(e)}


def parse(answer: str) -> dict:
    report = {"SUMMARY": [], "TOPIC": [], "DECISION": [], "TASK": []}
    section = "SUMMARY"
    answer = answer.replace("**", "")
    for ours, theirs in (("RESUMO", "SUMMARY"), ("ASSUNTO", "TOPIC"), ("DECISÃO", "DECISION"), ("TAREFA", "TASK")):
        answer = answer.replace(f"{ours}:", f"{theirs}:")
    for line in re.sub(r"(SUMMARY|TOPIC|DECISION|TASK):", r"\n\1:", answer).splitlines():
        line = line.strip(" -*•#")
        if m := re.match(r"(SUMMARY|TOPIC|DECISION|TASK)S?:\s*(.*)", line):
            section, line = m.groups()
        nothing = re.fullmatch(
            r"(none|n/a|nenhuma?|não há|nada)?"
            r"|(não (há|houve|foi|foram|ficou) |nenhum|no |none |there (are|were) no )"
            r"(\S+ ){0,4}(decis|decisõ|taref|task).*",
            line.strip(" .").lower(),
        )
        if not nothing and line not in report[section]:
            report[section].append(line)
    return report


def to_lines(report: dict) -> str:
    return "\n".join(f"{label}: {item}" for label, items in report.items() for item in items)


def split(text: str, limit: int) -> list[str]:
    parts, part = [], ""
    for line in text.splitlines(keepends=True):
        if part and len(part) + len(line) > limit:
            parts.append(part.strip())
            part = ""
        part += line
    return [*parts, part.strip()]


def stems(text: str) -> set[str]:
    folded = unicodedata.normalize("NFD", text.lower())
    plain = "".join(c for c in folded if not unicodedata.combining(c))
    return {w[:5] for w in re.findall(r"[^\W_]+", plain) if w not in SMALL_WORDS}


def likeness(a: str, b: str) -> float:
    a, b = stems(a), stems(b)
    return 2 * len(a & b) / max(1, len(a) + len(b))


def repeats(decision: str, task: str) -> bool:
    """A decision that is the same person doing the same thing as a task."""
    return stems(decision.split()[0]) == stems(task.split()[0]) and likeness(decision, task) >= SAME_PART


def add_missed(items: list[str], more: list[str], same: float = SAME_PART) -> None:
    pairs = [(likeness(a, b), i, j) for i, a in enumerate(items) for j, b in enumerate(more)]
    twins = {}
    for score, i, j in sorted(pairs, key=lambda p: -p[0]):
        if score >= same and j not in twins and i not in twins.values():
            twins[j] = i
    for j, new in enumerate(more):
        if j not in twins:
            items.append(new)
        elif len(new) > len(items[twins[j]]):
            items[twins[j]] = new


def old(model: Model, text: str, limit: int) -> dict:
    entry, form = prompt("ENTRY"), prompt("FORMAT")
    parts, note = split(text, limit), ""
    while len(parts) > 1:
        what = in_old_language(f"{entry}{prompt('PART_NOTE')}{note}\n{form}")
        reports = [model.ask(what, p) for p in parts]
        if None in reports:
            raise SystemExit(f"The whole summary failed: {model.failed}")
        parts = split("\n\n".join(to_lines(parse(r)) for r in reports), limit)
        note = prompt("MERGE_NOTE")
    report = parse(model.ask(in_old_language(f"{entry}{note}\n{form}"), parts[0]) or "")
    found = [parse(model.ask(in_old_language(prompt("TASKS")), p) or "")["TASK"] for p in split(text, limit)]
    add_missed(report["TASK"], sum(found, []))
    return report


def new(model: Model, text: str, limit: int) -> dict:
    form = prompt("FORMAT_PT")
    report = {"SUMMARY": [], "TOPIC": [], "DECISION": [], "TASK": []}
    for part in split(text, limit):
        what = in_language(f"{prompt('ENTRY_PT')}{prompt('PART_NOTE_PT')}\n{form}")
        got = parse(model.ask(what, part) or "")
        more = parse(model.ask(in_language(prompt("SECOND_LOOK_PT")), part) or "")
        report["SUMMARY"].append(" ".join(got["SUMMARY"]))
        for label in ("DECISION", "TASK"):
            add_missed(got[label], more[label])
        got["DECISION"] = [d for d in got["DECISION"] if not any(repeats(d, t) for t in got["TASK"])]
        for label in ("DECISION", "TASK"):
            add_missed(report[label], got[label], OTHER_PART)
        report["TOPIC"] += got["TOPIC"]
    notes = "\n".join(report["SUMMARY"] + report["DECISION"])
    while len(split(notes, limit)) > 1:
        notes = "\n".join(
            " ".join(parse(model.ask(in_language(prompt("OVERVIEW_PT")), p) or "")["SUMMARY"])
            for p in split(notes, limit)
        )
    final = parse(model.ask(in_language(prompt("OVERVIEW_PT")), notes) or "")
    return {**report, "SUMMARY": final["SUMMARY"], "TOPIC": final["TOPIC"]}


def has(line: str, words: list[str]) -> bool:
    return all(re.search(w, line.lower()) for w in words)


def score(report: dict) -> None:
    for kind, label in (("decision", "DECISION"), ("task", "TASK")):
        wanted = [(name, words) for k, name, words in meeting.EXPECTED if k == kind]
        missing = [n for n, words in wanted if not any(has(i, words) for i in report[label])]
        extra = [i for i in report[label] if not any(has(i, w) for _, w in wanted)]
        print(f"{label}: {len(wanted) - len(missing)}/{len(wanted)}, {len(extra)} besides")
        print("  missing:", "; ".join(missing) or "-")
        for i in extra:
            print("  besides:", i)
    settled = report["DECISION"] + report["SUMMARY"]
    print("dropped ideas given as settled:", [n for n, w in meeting.WRONG if any(has(i, w) for i in settled)])


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--apple")
    p.add_argument("--url")
    p.add_argument("--model", default="")
    p.add_argument("--extra", default="{}")
    p.add_argument("--way", choices=["old", "new"], default="new")
    p.add_argument("--limit", type=int, default=0)
    p.add_argument("--chars", type=int, default=65_000)
    p.add_argument("--verbose", action="store_true")
    p.add_argument("--rust", type=Path, default=RUST)
    args = p.parse_args()
    global rust
    rust = args.rust
    model, text = Model(args), meeting.meeting(args.chars)
    start = time.time()
    run = {"old": old, "new": new}[args.way]
    report = run(model, text, args.limit or (6_000 if args.apple else 9_000))
    print(to_lines(report), "\n")
    print(f"{len(text)} chars, {model.calls} requests, {time.time() - start:.0f} s, failed: {model.failed}")
    score(report)


if __name__ == "__main__":
    main()
