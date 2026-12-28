// Writes what the old Swift code computes. crates/core/tests/golden.rs does the same steps in the same order.
import Foundation

var out: [Float] = []
func put(_ l: Float...) { out += l }
func put(_ v: SIMD4<Float>) { out += [v.x, v.y, v.z, v.w] }
func save(_ name: String) {
    let d = out.withUnsafeBytes { Data($0) }
    try! d.write(to: URL(fileURLWithPath: CommandLine.arguments[1]).appendingPathComponent(name)); print(name, out.count); out = []
}
func put(_ f: RigFrame) {
    put(Float(f.prims.count)); for p in f.prims { put(p.a); put(p.b); put(p.sh); put(p.up); put(p.info) }
    let u = f.u; for v in [u.view, u.headC, u.headF, u.headL, u.headU, u.fur, u.fur2, u.eye, u.pupil, u.outline, u.line, u.inner, u.acc, u.p1, u.p2, u.p3] { put(v) }
    put(f.head.x, f.head.y, f.earTop.x, f.earTop.y, f.paw.x, f.paw.y); for b in f.bones { put(b.last!.x, b.last!.y) }
}

let heroes = Style.builtins.filter { $0.power != .none }
for (i, s) in heroes.enumerated() {
    for (j, a) in [Act.run, .drag, .fall, .idle].enumerated() {
        let n = Animator(); n.heading = Float(i) * 0.9 - 2.5; n.play(a)
        for _ in 0..<(12 + 11 * j) { n.step(1 / 60) }
        put(n.wind); put(buildRig(n.pose, style: s, heading: n.heading + n.spin, eyes: n.eyes, spinner: -1, time: n.time, wind: n.wind))
    }
}
save("heroes.bin")

for s in heroes {
    G.state = 7; let p = Powers(); let k: CGFloat = 0.72
    for i in 0..<240 {
        // Run, stop, tap, talk, creep away and vanish.
        let t = Double(i) / 60, act: Act = t < 1 ? .run : t < 2.5 ? .idle : t < 3 ? .walk : .sit
        let x = t < 1 ? 600 * t : t < 2.5 ? 600 : t < 3 ? 600 + 200 * (t - 2.5) : 700, feet = CGPoint(x: x, y: 300 + 80 * sin(t * 5))
        let cue: Act? = i == 70 ? .leftPaw : i == 90 ? .bothPaws : i == 110 ? .meow : nil
        p.step(1 / 60, s.power, style: s, feet: feet, k: k, act: act, cue: cue, paw: CGPoint(x: feet.x + 20, y: feet.y + 5), drift: CGVector(dx: i < 30 ? -40 : 0, dy: 0), quiet: t > 3.6)
        if i % 4 != 3 { continue }
        let l = p.sparks(s, k: k); var ab = SIMD4<Double>(), c = SIMD4<Double>(), z = SIMD4<Double>()
        for q in l { ab += SIMD4<Double>(q.ab); c += SIMD4<Double>(q.color); z += SIMD4<Double>(q.shape) }
        put(Float(l.count)); put(SIMD4<Float>(ab)); put(SIMD4<Float>(c)); put(SIMD4<Float>(z))
    }
}
save("powers.bin")
