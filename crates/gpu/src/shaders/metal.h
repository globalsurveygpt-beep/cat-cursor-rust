#include <metal_stdlib>
using namespace metal;
#define FN static
#define LOOP
#define UNROLL
#define WITH , constant U &u, constant Prim *prims, constant uint4 *who
#define PASS , u, prims, who
#define PRIM(name, i) constant Prim &name = prims[i]
struct Prim { float4 a, b, sh, up, info; };
struct U { float4 view, headC, headF, headL, headU, fur, fur2, eye, pupil, outline, lineC, inner, acc, p1, p2, p3, place; };
