// Apple Intelligence for bench.py: one JSON request per line in, one JSON
// answer per line out. "old" asks the way upstream Handy cleans transcripts,
// which summaries used at first; otherwise it asks as the app does now.
import Foundation
import FoundationModels

struct Request: Decodable { let instructions: String; let text: String; let old: Bool }
struct Answer: Encodable { var text: String?; var error: String?; var seconds: Double }

// Same shape as Handy's CleanedTranscript, without needing the macro plugin.
let schema = try GenerationSchema(root: DynamicGenerationSchema(name: "CleanedTranscript",
    properties: [.init(name: "cleanedText", schema: DynamicGenerationSchema(type: String.self))]), dependencies: [])

func answer(_ r: Request) async throws -> String {
    let prompt = "<transcript>\n\(r.text)\n</transcript>"
    guard r.old else {
        let model = SystemLanguageModel(guardrails: .permissiveContentTransformations)
        return try await LanguageModelSession(model: model, instructions: r.instructions)
            .respond(to: prompt, options: GenerationOptions(sampling: .greedy)).content
    }
    let session = LanguageModelSession(model: .default, instructions: r.instructions)
    do {
        return try await session.respond(to: prompt, schema: schema).content
            .value(String.self, forProperty: "cleanedText")
    } catch {
        return try await session.respond(to: prompt).content
    }
}

while let line = readLine() {
    let start = Date()
    var out = Answer(text: nil, error: nil, seconds: 0)
    do {
        out.text = try await answer(JSONDecoder().decode(Request.self, from: Data(line.utf8)))
    } catch { out.error = "\(error)" }
    out.seconds = Date().timeIntervalSince(start)
    print(String(data: try JSONEncoder().encode(out), encoding: .utf8)!)
    fflush(stdout)
}
