// How long a dictation of several minutes takes on Apple Intelligence, whole and
// in parts, and what is left uncleaned. The text is made up.
//   swiftc -O long.swift -o /tmp/long && /tmp/long longo.txt prompt1.txt [prompt2.txt]
import Foundation
import FoundationModels
let args = CommandLine.arguments
func read(_ p: String) -> String { try! String(contentsOfFile: p, encoding: .utf8).trimmingCharacters(in: .whitespacesAndNewlines) }
let text = read(args[1])
func split(_ s: String, _ max: Int) -> [String] {
    var out: [String] = [], cur = ""
    for raw in s.components(separatedBy: ". ") {
        let f = raw.hasSuffix(".") ? raw : raw + "."
        if !cur.isEmpty && cur.count + f.count + 1 > max { out.append(cur); cur = "" }
        cur += (cur.isEmpty ? "" : " ") + f
    }
    if !cur.isEmpty { out.append(cur) }
    return out
}
func ask(_ ins: String, _ t: String) async -> String {
    let m = SystemLanguageModel(guardrails: .permissiveContentTransformations)
    let s = LanguageModelSession(model: m, instructions: ins)
    do { return try await s.respond(to: "<transcript>\n\(t)\n</transcript>", options: GenerationOptions(sampling: .greedy)).content }
    catch { return "ERRO: \(error)" }
}
func words(_ s: String) -> [String] { s.lowercased().components(separatedBy: CharacterSet.alphanumerics.union(CharacterSet(charactersIn: "-")).inverted).filter { !$0.isEmpty } }
func n(_ s: String, _ list: [String]) -> Int { let w = words(s); return list.reduce(0) { a, x in a + w.filter { $0 == x }.count } }
let names = ["aroeira", "valdemir", "terracota", "jucilene", "osmar", "pirambeira"]
let fixes = ["três dias, quer", "na quinta, não", "segunda, ou melhor", "oitenta metros", "trezentos, aliás"]
func report(_ label: String, _ o: String, _ secs: Double, _ parts: Int) {
    let left = n(o, ["né", "hum", "éé"]) + o.lowercased().components(separatedBy: "tipo assim").count - 1
    let old = fixes.filter { o.lowercased().contains($0) }.count
    print("== \(label): \(parts) partes, \(String(format: "%.1f", secs))s, palavras \(words(text).count)->\(words(o).count), muletas restantes \(left), correções não feitas \(old)/5, nomes \(n(o, names))/\(n(text, names)), erros \(o.components(separatedBy: "ERRO:").count - 1)")
}
report("original", text, 0, 0)
for p in args.dropFirst(2) {
    let ins = read(p).replacingOccurrences(of: "${output}", with: "")
    for size in [100_000, 1500, 800, 400] {
        for parallel in (size == 100_000 ? [1] : [1, 3]) {
            let parts = split(text, size), t0 = Date()
            var res = [String](repeating: "", count: parts.count)
            await withTaskGroup(of: (Int, String).self) { g in
                var next = 0
                while next < min(parallel, parts.count) { let i = next; g.addTask { (i, await ask(ins, parts[i])) }; next += 1 }
                for await (i, r) in g { res[i] = r; if next < parts.count { let j = next; g.addTask { (j, await ask(ins, parts[j])) }; next += 1 } }
            }
            let o = res.joined(separator: " ")
            report("\((p as NSString).lastPathComponent) tam \(size == 100_000 ? "inteiro" : String(size)) x\(parallel)", o, Date().timeIntervalSince(t0), parts.count)
            if parallel == 1 { try? o.write(toFile: "saida-\((p as NSString).lastPathComponent)-\(size).txt", atomically: true, encoding: .utf8) }
        }
    }
}
