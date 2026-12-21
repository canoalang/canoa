import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

/// The host function of `extern async fn send` in `canoa/contract.cn` (FFI2): one HTTP call.
/// An answer that URLSession cannot give is the status 0 and the text of the error.
func send(_ base: String, _ call: Call) async -> Reply {
    guard let url = URL(string: base + call.path) else {
        return Reply(status: 0, kind: "", text: "invalid URL")
    }
    var request = URLRequest(url: url, timeoutInterval: 10)
    request.httpMethod = call.method
    request.httpBody = call.body.map { Data($0.utf8) }
    do {
        let (data, response) = try await URLSession.shared.data(for: request)
        let http = response as! HTTPURLResponse
        return Reply(
            status: http.statusCode,
            kind: http.value(forHTTPHeaderField: "Content-Type") ?? "",
            text: String(data: data, encoding: .utf8) ?? "not UTF-8"
        )
    } catch {
        return Reply(status: 0, kind: "", text: "\(error)")
    }
}
