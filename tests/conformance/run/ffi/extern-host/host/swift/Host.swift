#if canImport(Glibc)
import Glibc
#elseif canImport(Darwin)
import Darwin
#endif

func deviceName() -> String { "device" }
nonisolated func nextOf(_ value: Int) -> Int { value + 1 }
@MainActor func share(_ title: String, _ tags: [String]) -> Bool { !title.isEmpty && !tags.isEmpty }
func say(_ line: String) {
    print(line)
    fflush(nil)
}
func find(_ text: String, _ by: Int) -> Int? { text.isEmpty ? nil : by }
func note(_ text: String?) -> String? { text.map { $0 + "." } }
@MainActor func shift(_ point: Point, _ by: Int) -> String { "\(point.label)\(point.x + by)" }
func half(_ value: Double) -> Double { value / 2 }
func initial(_ text: String) -> Unicode.Scalar { text.unicodeScalars.first ?? " " }
func large() -> Int { 9_007_199_254_740_992 }
