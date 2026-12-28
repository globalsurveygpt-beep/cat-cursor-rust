#define mix lerp
#define fract frac
#define FN
#define LOOP [loop]
#define UNROLL [unroll]
#define WITH
#define PASS
#define PRIM(name, i) Prim name = prims[i]
struct Prim { float4 a, b, sh, up, info; };
struct U { float4 view, headC, headF, headL, headU, fur, fur2, eye, pupil, outline, lineC, inner, acc, p1, p2, p3, place; };
cbuffer C0 : register(b0) { U u; };
cbuffer C1 : register(b1) { Prim prims[100]; };
cbuffer C2 : register(b2) { uint4 who[1024]; };
cbuffer C3 : register(b3) { float4 area; };
Texture2D picture : register(t0);
SamplerState sam : register(s0);
