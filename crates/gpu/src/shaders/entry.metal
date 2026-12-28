
// `area` is the size of the picture in pixels, or the part of the world that it shows.
static float4 place(float2 p, float4 area) { return float4(p.x / area.x * 2 - 1, 1 - p.y / area.y * 2, 0, 1); }
static float2 corner(uint v) { return float2(v & 1, v >> 1); }

struct Tile { float4 box; uint2 list, more; };
struct CatV { float4 pos [[position]]; uint2 list [[flat]]; };
vertex CatV cat_vs(uint v [[vertex_id]], uint i [[instance_id]], constant Tile *tiles [[buffer(0)]], constant float4 &area [[buffer(1)]]) {
    CatV o; o.pos = place(mix(tiles[i].box.xy, tiles[i].box.zw, corner(v)), area); o.list = tiles[i].list; return o;
}
fragment float4 cat_fs(CatV i [[stage_in]], constant U &u [[buffer(0)]], constant Prim *prims [[buffer(1)]], constant uint4 *who [[buffer(2)]]) { return cat(i.pos.xy, i.list, u, prims, who); }

struct Spark { float4 ab, color, shape; };
struct SparkV { float4 pos [[position]]; float2 p; float4 color [[flat]]; float4 ab [[flat]]; float4 shape [[flat]]; };
vertex SparkV spark_vs(uint v [[vertex_id]], uint i [[instance_id]], constant Spark *sparks [[buffer(0)]], constant float4 &area [[buffer(1)]]) {
    Spark s = sparks[i]; SparkV o; o.p = spark_corner(corner(v) * 2 - 1, s.ab, s.shape); o.color = s.color; o.ab = s.ab; o.shape = s.shape;
    float2 q = (o.p - area.xy) / area.zw; o.pos = float4(q * 2 - 1, 0, 1); return o;
}
fragment float4 spark_fs(SparkV i [[stage_in]]) { return spark(i.p, i.ab, i.color, i.shape); }

struct Vertex { packed_float2 pos, uv; uchar4 color; };
struct MeshV { float4 pos [[position]]; float2 uv; float4 color; };
vertex MeshV mesh_vs(uint v [[vertex_id]], constant Vertex *all [[buffer(0)]], constant float4 &area [[buffer(1)]]) {
    MeshV o; o.pos = place(all[v].pos, area); o.uv = all[v].uv; o.color = float4(all[v].color) / 255; return o;
}
fragment float4 mesh_fs(MeshV i [[stage_in]], texture2d<float> picture [[texture(0)]], sampler sam [[sampler(0)]]) { return picture.sample(sam, i.uv) * i.color; }
