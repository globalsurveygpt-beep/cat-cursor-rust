// The few things from macOS that the old code leans on.
import Foundation

func simd_length(_ a: SIMD3<Float>) -> Float { (a * a).sum().squareRoot() }
func simd_normalize(_ a: SIMD3<Float>) -> SIMD3<Float> { a / simd_length(a) }
func simd_dot(_ a: SIMD3<Float>, _ b: SIMD3<Float>) -> Float { (a * b).sum() }
func simd_mix(_ a: SIMD3<Float>, _ b: SIMD3<Float>, _ t: SIMD3<Float>) -> SIMD3<Float> { a + (b - a) * t }
func simd_cross(_ a: SIMD3<Float>, _ b: SIMD3<Float>) -> SIMD3<Float> { SIMD3(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x) }

struct CGVector { var dx: CGFloat, dy: CGFloat; static let zero = CGVector(dx: 0, dy: 0); init(dx: CGFloat, dy: CGFloat) { self.dx = dx; self.dy = dy } }
struct NSColor { var rgba: SIMD4<Float>
    init(hex: String) { let v = UInt32(hex, radix: 16) ?? 0; rgba = SIMD4(Float(v >> 16 & 255) / 255, Float(v >> 8 & 255) / 255, Float(v & 255) / 255, 1) } }
func L(_ key: String) -> String { key }

/// The same random numbers as in Rust.
enum G {
    nonisolated(unsafe) static var state: UInt64 = 0
    static func unit() -> Double {
        state &+= 0x9E3779B97F4A7C15; var z = state
        z = (z ^ (z >> 30)) &* 0xBF58476D1CE4E5B9; z = (z ^ (z >> 27)) &* 0x94D049BB133111EB; z ^= z >> 31
        return Double(z >> 11) / Double(UInt64(1) << 53)
    }
    static func range(_ a: CGFloat, _ b: CGFloat) -> CGFloat { a + (b - a) * CGFloat(unit()) }
    static func coin() -> Bool { unit() < 0.5 }
}
