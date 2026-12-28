//! The graphics card has to draw what the processor draws.

use cat_core::maths::V2;
use cat_core::powers::Spark;
use cat_core::rig::CANVAS;

#[cfg(any(windows, target_os = "macos"))]
const W: u32 = 360;
#[cfg(any(windows, target_os = "macos"))]
const H: u32 = 330;

/// Every character, in moves that show all parts of the shader.
#[cfg(any(windows, target_os = "macos"))]
fn frames() -> Vec<(String, cat_core::rig::RigFrame)> {
    use cat_core::pose::{Act, Animator};
    let acts = [
        (Act::Idle, 0.4, -2.3),
        (Act::Run, 0.2, 0.3),
        (Act::Meow, 0.3, -1.9),
        (Act::Loading, 0.6, -1.6),
        (Act::Fall, 1.4, -2.0),
        (Act::Sleep, 2.0, -0.9),
        (Act::Walk, 0.2, 1.8),
    ];
    let mut out = Vec::new();
    for (i, s) in cat_core::style::builtins().iter().enumerate() {
        for (k, (act, t, heading)) in acts.into_iter().enumerate() {
            if s.animal == cat_core::style::Animal::Picture || (i + k) % 2 == 1 {
                continue;
            }
            let mut a = Animator::new(1);
            a.heading = heading;
            a.play(act, false);
            a.seek(t);
            out.push((format!("{} {}", s.id, act.name()), cat_art::still::rig(&a, s)));
        }
    }
    out
}

/// One spark of each kind, thin and thick.
#[cfg(any(windows, target_os = "macos"))]
fn sparks() -> Vec<Spark> {
    use cat_core::maths::V4;
    let one = |i: u8| {
        let (kind, x, y) = (f32::from(i % 8), 25.0 + f32::from(i % 8) * 27.0, 40.0 + f32::from(i / 8) * 60.0);
        let line = kind == 0.0 || kind == 7.0;
        let r = f32::from(i / 8 + 1) * if line { 1.2 } else { 4.5 };
        let ab = V4::new(x, y, if line { x + 9.0 } else { x }, if line { y + 24.0 } else { y });
        Spark { ab, color: V4::new(0.9, 0.5, 0.2, 0.85), shape: V4::new(r, r * 0.6, kind, 0.4) }
    };
    (0..24).map(one).collect()
}

/// How many pixels differ more than a little, how much more, and the average.
#[cfg(any(windows, target_os = "macos"))]
fn compare(name: &str, card: &[u8], own: &[u8]) -> (usize, f64) {
    assert_eq!(card.len(), own.len());
    let far = |i: usize| (0..4).map(|k| card[i * 4 + k].abs_diff(own[i * 4 + k])).max().unwrap_or(0);
    let all: Vec<u8> = (0..card.len() / 4).map(far).collect();
    let (bad, sum) = (all.iter().filter(|d| **d > 24).count(), all.iter().map(|d| f64::from(*d)).sum::<f64>());
    if let Ok(folder) = std::env::var("CATCURSOR_SHOTS") {
        for (what, data) in [("card", card), ("own", own)] {
            let mut p = cat_art::Pixmap::new(W, H).expect("a size");
            p.data_mut().copy_from_slice(data);
            p.save_png(format!("{folder}/{name} {what}.png")).expect("writing");
        }
    }
    (bad, sum / all.len() as f64)
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
fn the_card_draws_the_same() {
    use cat_art::canvas::blank;
    use cat_gpu::{Area, Gpu, Job, View, sheet};

    let gpu = Gpu::new().expect("a graphics card, or Windows' own renderer");
    let mut worst = Vec::new();
    let view = View { area: Area::new(0, 0, W as i32, H as i32), scale: 1.5, at: V2::new(0.0, 0.0) };
    for (name, rig) in frames() {
        let card = gpu.read(W, H, &[Job::Cat { rig: &rig, view }]).expect("drawn");
        let mut own = blank(W, H);
        cat_art::cat::draw(&mut own.as_mut(), &rig, view.scale, 0.0, 0.0);
        worst.push((compare(&name, &card, own.data()), name));
    }
    let list = sparks();
    let card = gpu.read(W, H, &[Job::Sparks { list: &list, view }]).expect("drawn");
    let mut own = blank(W, H);
    cat_art::spark::draw(&mut own.as_mut(), &list, view.scale, 0.0, 0.0);
    worst.push((compare("sparks", &card, own.data()), "sparks".into()));

    worst.sort_by_key(|((bad, _), _)| std::cmp::Reverse(*bad));
    println!("the worst: {:?}", &worst[..6]);
    for ((bad, average), name) in worst {
        assert!(bad < 60 && average < 0.12, "{name}: {bad} pixels differ, {average} on average");
    }

    // A picture that is shown one to one comes out as it went in.
    let shown = cat_art::still::thumb(&cat_core::style::builtins()[1], 200);
    let image = gpu.image(200, 200).expect("a picture");
    gpu.write(&image, Area::new(0, 0, 200, 200), shown.data());
    let (vertices, indices) = sheet(0.0, 0.0, 200.0, 200.0, 1.0);
    let clip = Area::new(0, 0, 200, 150);
    let job = Job::Mesh { image: &image, vertices: &vertices, indices: &indices, clip };
    let card = gpu.read(200, 200, &[job]).expect("drawn");
    let seen = 200 * 150 * 4;
    assert!(card[..seen].iter().zip(shown.data()).all(|(a, b)| a.abs_diff(*b) <= 1));
    assert!(card[seen..].iter().all(|x| *x == 0), "nothing outside of the clip");
}

/// The bones that a square is told about are enough: nothing outside of its list would change it.
#[test]
fn no_square_misses_a_bone() {
    let s = &cat_core::style::builtins()[15];
    let mut a = cat_core::pose::Animator::new(3);
    a.heading = 0.4;
    a.play(cat_core::pose::Act::Run, false);
    a.seek(0.3);
    let f = cat_art::still::rig(&a, s);
    let (tiles, who) = f.tiles(10.0, 1.0);
    assert!(who.len() < 16 * 1024, "{} fit into the shader", who.len());
    assert!(tiles.len() < 300, "most of the canvas is empty: {}", tiles.len());
    let listed = |x: f32, y: f32| {
        let own = tiles.iter().find(|t| (t.at.x..t.at.x + 10.0).contains(&x) && (t.at.y..t.at.y + 10.0).contains(&y));
        own.map_or(&[][..], |t| &who[t.start as usize..(t.start + t.count) as usize])
    };
    let (body, ground) = (f.u.p1.y + 4.0, 10.0);
    for i in 0..60 * 55 {
        let p = V2::new((i % 60) as f32 * CANVAS.x / 60.0 + 1.0, (i / 60) as f32 * CANVAS.y / 55.0 + 1.0);
        let near = listed(p.x, p.y);
        for (n, q) in (0u8..).zip(&f.prims) {
            let matters = q.distance(p) < body || q.shadow_distance(p) < ground;
            assert!(!matters || near.contains(&n), "bone {n} is missing at {p:?}");
        }
    }
}

/// Keeps the numbers here and in the shader the same.
#[test]
fn a_spark_is_twelve_numbers() {
    assert_eq!(size_of::<Spark>(), 48);
}
