"""Scores a model on the dictations of cases.json, asked the way Handy asks a
"Custom" provider: one message, with the dictation in place of ${output}.

    python3 bench.py http://localhost:11434/v1 gemma4:e4b [reasoning_effort]

"exato" wants the very text of cases.json; "palavras" forgives capitals and
punctuation; "novos" are the cases written after the prompt was tuned. Set
API_KEY for a service that needs one: the dictations are made up, but they do
leave this computer then.
"""

import json
import os
import re
import sys
import time
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROMPT = HERE / "../../src/fork/prompts/templates/ditado-limpo.txt"


def ask(url, model, effort, text):
    body = {
        "model": model,
        "messages": [{"role": "user", "content": text}],
        "reasoning_effort": effort,
    }
    headers = {"Content-Type": "application/json"}
    if os.environ.get("API_KEY"):
        headers["Authorization"] = f"Bearer {os.environ['API_KEY']}"
    request = urllib.request.Request(
        f"{url.rstrip('/')}/chat/completions", json.dumps(body).encode(), headers
    )
    started = time.time()
    with urllib.request.urlopen(request, timeout=600) as response:
        answer = json.load(response)["choices"][0]["message"]["content"] or ""
    answer = re.sub(r"(?s)^\s*<think>.*?</think>", "", answer).strip()
    return answer, time.time() - started


def words(text):
    return [w for w in re.split(r"[.,;:?!\s]+", text.lower()) if w]


def main():
    url, model = sys.argv[1:3]
    effort = sys.argv[3] if len(sys.argv) > 3 else "none"
    prompt = PROMPT.read_text(encoding="utf-8").strip()
    cases = json.loads((HERE / "cases.json").read_text(encoding="utf-8"))
    cases = [c for c in cases if c["p"] == "limpo"]
    exact = right = new_right = 0
    seconds = []
    for case in cases:
        answer, took = ask(url, model, effort, prompt.replace("${output}", case["in"]))
        seconds.append(took)
        exact += answer in case["out"]
        if words(answer) in [words(o) for o in case["out"]]:
            right += 1
            new_right += case["id"].startswith("z-")
        else:
            print(f"   {case['id']} => {answer!r}", flush=True)
    new = sum(c["id"].startswith("z-") for c in cases)
    # The first one also waits for the model to load.
    usual = sorted(seconds[1:])[len(seconds[1:]) // 2]
    print(
        f"== {model}: exato {exact}/{len(cases)}, palavras {right}/{len(cases)}, "
        f"novos {new_right}/{new}; primeiro {seconds[0]:.1f}s, depois {usual:.1f}s"
    )


if __name__ == "__main__":
    main()
