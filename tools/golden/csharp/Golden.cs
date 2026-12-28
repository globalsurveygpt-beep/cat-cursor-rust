// Writes what the old C# code computes. crates/core/tests/golden.rs does the same steps in the same order.
using System;
using System.Collections.Generic;
using System.IO;
using static System.Math;

static class Lang { public static string L(string key, params string[] fill) => key; }

static class Golden
{
    static readonly List<float> o = new List<float>();
    static void Put(params float[] l) => o.AddRange(l);
    static void Put(V4 v) => Put(v.x, v.y, v.z, v.w);
    static unsafe void Put(Pose p) { float* x = (float*)&p; for (int i = 0; i < sizeof(Pose) / 4; i++) Put(x[i]); }
    static void Save(string dir, string name) { using (var f = new BinaryWriter(File.Create(Path.Combine(dir, name)))) foreach (var x in o) f.Write(x); Console.WriteLine(name + " " + o.Count); o.Clear(); }

    static void Put(RigFrame f)
    {
        Put(f.prims.Count); foreach (var p in f.prims) { Put(p.a); Put(p.b); Put(p.sh); Put(p.up); Put(p.info); }
        var u = f.u; foreach (var v in new[] { u.view, u.headC, u.headF, u.headL, u.headU, u.fur, u.fur2, u.eye, u.pupil, u.outline, u.line, u.inner, u.acc, u.p1, u.p2, u.p3 }) Put(v);
        Put(f.head.x, f.head.y, f.earTop.x, f.earTop.y, f.paw.x, f.paw.y);
        foreach (var b in f.bones) Put(b[b.Length - 1].x, b[b.Length - 1].y);
    }

    static MouseSample Script(int i)
    {
        double t = i / 60.0; var m = new MouseSample { p = new P2(500, 500) };
        if (t < 6) { m.p = new P2(500 + 380 * Sin(t * 3.1) * Cos(t * 1.7), 500 + 300 * Sin(t * 2.3)); m.leftClicks = i % 47 == 0 ? 1 : 0; m.scroll = i % 200 < 30 ? 6 : 0; }
        else if (t < 8) m.p.x += 35 * Sin(t * 2 * PI * 3);
        else if (t < 12) { }
        else if (t < 14) m.p.x += 150 * Sin(t * 2 * PI * 4);
        else if (t < 18) m.p = new P2(500 + 400 * Sin((t - 14) * 2.2), 900 - 400 * Cos((t - 14) * 2.2));
        else if (t < 20) { m.p.x += 100 * (t - 18); m.left = true; m.leftClicks = i == 1080 ? 1 : 0; }
        else if (t < 22) { m.rightClicks = i == 1230 ? 1 : 0; m.otherClicks = i == 1280 ? 1 : 0; }
        else if (t < 24) { if (i == 1332 || i == 1350) m.volume = 0.8f; }
        else if (t < 26) m.busy = true;
        else if (t < 28) { m.small = true; m.p.x += 90 * (t - 26); }
        else if (t < 130) m.typed = i == 2000;
        else m.p.x += 200 * (t - 130);
        return m;
    }

    static void Main(string[] args)
    {
        string dir = args[0];
        foreach (Act a in Enum.GetValues(typeof(Act))) foreach (float h in new[] { -2.3f, -0.8f, 0.9f }) foreach (float t in new[] { 0.05f, 0.2f, 0.5f, 1.0f, 2.3f })
                { M.state = 1; var n = new Animator { heading = h }; n.play(a); n.seek(t); Put(n.pose); Put((int)n.eyes, n.spin); }
        Save(dir, "poses.bin");
        foreach (var toy in Toys.Real) for (int i = 0; i < 40; i++)
            { float t = i * 0.37f; var n = new Animator { toys = toy }; n.play(Act.play); n.seek(t); Put(n.pose); var s = toy.At(t); Put(s.p.x, s.p.y, s.p.z, s.turn, s.back ? 1 : 0, toy.Happy(t) ? 1 : 0); }
        Save(dir, "toys.bin");
        var acts = (Act[])Enum.GetValues(typeof(Act)); int k = 0;
        foreach (var s in Style.Builtins) for (int j = 0; j < 2; j++, k++)
            {
                var a = acts[k * 5 % acts.Length]; float t = 0.3f + k * 0.11f; var n = new Animator { heading = k * 0.7f - 3 }; n.play(a); n.seek(t);
                Put(Rig.Build(n.pose, s, n.heading + n.spin, n.eyes, a == Act.loading ? M.frac(t * 1.1f) : -1, t, 0.8f));
            }
        Save(dir, "bones.bin");

        M.state = 42; var f = new Follower { size = 0.72, toy = Plaything.any }; f.jump(new P2(500, 500)); float cues = 0;
        for (int i = 0; i < 133 * 60; i++)
        {
            f.step(1 / 60.0, Script(i)); if (f.cue is Act c) cues = cues * 20 + (int)c + 1;
            if (i % 10 != 9) continue;
            var n = f.anim; Put((int)n.act, (int)n.toy, (int)n.eyes, cues); cues = 0;
            Put((float)f.pos.x, (float)f.pos.y, n.heading, n.t, (float)f.shrink, n.push, n.turnRate, n.gait, n.toyShow, (float)f.gap, (float)f.calm);
            Put(n.pose.head.x, n.pose.head.y, n.pose.head.z, n.pose.tailCurl, n.pose.squash, n.pose.eyeOpen);
        }
        Save(dir, "follower.bin");
    }
}
