
// `area` is the size of the picture in pixels, or the part of the world that it shows.
float4 place(float2 p) { return float4(p.x / area.x * 2 - 1, 1 - p.y / area.y * 2, 0, 1); }
float2 corner(uint v) { return float2(v & 1, v >> 1); }

struct CatV { float4 pos : SV_Position; nointerpolation uint2 list : LIST; };
CatV cat_vs(uint v : SV_VertexID, float4 box : BOX, uint2 list : LIST) {
    CatV o; o.pos = place(lerp(box.xy, box.zw, corner(v))); o.list = list; return o;
}
float4 cat_fs(CatV i) : SV_Target { return cat(i.pos.xy, i.list); }

struct SparkV { float4 pos : SV_Position; float2 p : P; nointerpolation float4 color : COLOR; nointerpolation float4 ab : AB; nointerpolation float4 shape : SHAPE; };
SparkV spark_vs(uint v : SV_VertexID, float4 ab : AB, float4 color : COLOR, float4 shape : SHAPE) {
    SparkV o; o.p = spark_corner(corner(v) * 2 - 1, ab, shape); o.color = color; o.ab = ab; o.shape = shape;
    float2 q = (o.p - area.xy) / area.zw; o.pos = float4(q * 2 - 1, 0, 1); return o;
}
float4 spark_fs(SparkV i) : SV_Target { return spark(i.p, i.ab, i.color, i.shape); }

struct MeshV { float4 pos : SV_Position; float2 uv : UV; float4 color : COLOR; };
MeshV mesh_vs(float2 pos : POS, float2 uv : UV, float4 color : COLOR) { MeshV o; o.pos = place(pos); o.uv = uv; o.color = color; return o; }
float4 mesh_fs(MeshV i) : SV_Target { return picture.Sample(sam, i.uv) * i.color; }
