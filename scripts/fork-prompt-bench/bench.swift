// Compares post-processing prompts on this Mac's Apple Intelligence.
// candidatos/atual.txt is the user's own prompt; it stays out of git.
//   swiftc -O bench.swift -o /tmp/bench && /tmp/bench <this folder>
// "exato" wants the very text of cases.json; "conteúdo" forgives capitals and
// punctuation. Cases whose id starts with "n-" were written after the prompts
// were tuned on the others, so they say how well a prompt generalizes.
import Foundation
import FoundationModels

struct Case: Decodable { let p: String; let id: String; let `in`: String; let out: [String] }
struct Mode { let name: String; var greedy = true; var schema = false; var permissive = true; var tag: String? }

let dir = URL(fileURLWithPath: CommandLine.arguments[1])
func prompt(_ n: String) -> String {
    // The user's own rules, untouched, with the wider set of examples.
    if n == "v2-suas-regras" {
        return prompt("atual").components(separatedBy: "Exemplos:")[0] + "Exemplos:\n\nEntrada:"
            + prompt("v2-exemplos").components(separatedBy: "Entrada:").dropFirst().joined(separator: "Entrada:")
    }
    return try! String(contentsOf: dir.appendingPathComponent("candidatos/\(n).txt"), encoding: .utf8)
        .replacingOccurrences(of: "${output}", with: "").trimmingCharacters(in: .whitespacesAndNewlines)
}
func loose(_ s: String) -> String {
    s.lowercased().components(separatedBy: CharacterSet(charactersIn: ".,;:?!\n ")).filter { !$0.isEmpty }.joined(separator: " ")
}
// Same shape as Handy's CleanedTranscript, without needing the macro plugin.
let schema = try GenerationSchema(root: DynamicGenerationSchema(name: "CleanedTranscript",
    properties: [.init(name: "cleanedText", schema: DynamicGenerationSchema(type: String.self))]), dependencies: [])

func run(_ instructions: String, _ text: String, _ m: Mode) async -> (String, Double) {
    let model = m.permissive ? SystemLanguageModel(guardrails: .permissiveContentTransformations) : .default
    let session = LanguageModelSession(model: model, instructions: instructions)
    let input = m.tag.map { "<\($0)>\n\(text)\n</\($0)>" } ?? text
    let opts = m.greedy ? GenerationOptions(sampling: .greedy) : GenerationOptions()
    let t = Date()
    var out: String
    do {
        out = m.schema
            ? try await session.respond(to: input, schema: schema, options: opts).content.value(String.self, forProperty: "cleanedText")
            : try await session.respond(to: input, options: opts).content
    } catch { out = "ERRO: \(error)".prefix(160).description }
    return (out.trimmingCharacters(in: .whitespacesAndNewlines), Date().timeIntervalSince(t))
}

let cases = try JSONDecoder().decode([Case].self, from: Data(contentsOf: dir.appendingPathComponent("cases.json")))
let clean = cases.filter { $0.p == "limpo" }
let text = Mode(name: "texto", tag: nil), tagged = Mode(name: "texto+transcript", tag: "transcript")
let today = Mode(name: "hoje", greedy: false, schema: true, permissive: false, tag: nil)
let runs: [(String, Mode, Int)] = [
    ("atual", today, 2), ("atual", text, 1), ("atual", tagged, 1),
    ("atual", Mode(name: "transcript sem greedy", greedy: false, tag: "transcript"), 2),
    ("v2-exemplos", tagged, 1), ("v2-regras-exemplos", tagged, 1), ("v2-suas-regras", tagged, 1),
    ("v2-regras-exemplos", text, 1), ("v2-regras-exemplos", today, 1),
]
for (p, m, times) in runs {
    let ins = prompt(p); var exact = 0, content = 0, fresh = 0, freshAll = 0, total = 0, secs = 0.0; var fails: [String] = []
    for _ in 0..<times { for c in clean {
        let (o, s) = await run(ins, c.in, m); total += 1; secs += s
        let good = c.out.map(loose).contains(loose(o))
        if c.out.contains(o) { exact += 1 }
        if good { content += 1 } else { fails.append("\(c.id) => \(o.debugDescription)") }
        if c.id.hasPrefix("n-") { freshAll += 1; if good { fresh += 1 } }
    } }
    print("== \(p) | \(m.name): conteúdo \(content)/\(total) (novos \(fresh)/\(freshAll)), exato \(exact)/\(total), \(String(format: "%.2f", secs / Double(total)))s")
    if times == 1 { for f in fails { print("   ", f) } }
}
for c in cases where c.p != "limpo" {
    let (o, _) = await run(prompt(c.p), c.in, tagged)
    print("-- \(c.id)\n\(o)")
}
