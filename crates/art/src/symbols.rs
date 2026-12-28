//! Small one-coloured signs: the superheroes' powers, and what buttons do. Drawn on a square of 24, y down.

use cat_core::style::Power;

use crate::canvas::{Canvas, Ink, Shape};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Symbol {
    Power(Power),
    Plus,
    Pencil,
    Bin,
    Brush,
    Off,
}

/// A star with four points and curved sides.
fn star(x: f32, y: f32, r: f32) -> Shape {
    Shape::new(|p| {
        p.move_to(x, y - r);
        for (dx, dy) in [(r, 0.0), (0.0, r), (-r, 0.0), (0.0, -r)] {
            p.quad_to(x, y, x + dx, y + dy);
        }
        p.close();
    })
}

pub fn symbol(c: &mut Canvas<'_>, what: Symbol, side: f32, ink: Ink) {
    c.apart(|c| {
        c.scale(side / 24.0, side / 24.0);
        let solid = |c: &mut Canvas<'_>, s: &Shape| {
            c.fill(s, ink);
            c.line(s, ink, 1.2);
        };
        match what {
            Symbol::Power(Power::None) => {
                c.line(&Shape::circle(12.0, 12.0, 8.5), ink, 2.0);
                c.line(&Shape::lines(&[(6.0, 18.0), (18.0, 6.0)]), ink, 2.0);
            }
            Symbol::Power(Power::Lightning) => {
                let bolt = [(14.0, 3.0), (5.5, 13.5), (11.2, 13.5), (9.8, 21.0), (18.5, 10.2), (12.8, 10.2)];
                solid(c, &Shape::poly(&bolt));
            }
            Symbol::Power(Power::Fire) => {
                let flame = Shape::new(|p| {
                    p.move_to(12.8, 2.5);
                    p.cubic_to(13.6, 7.0, 19.0, 9.6, 19.0, 15.0);
                    p.cubic_to(19.0, 19.2, 16.0, 21.5, 12.0, 21.5);
                    p.cubic_to(8.0, 21.5, 5.0, 19.0, 5.0, 14.9);
                    p.cubic_to(5.0, 12.4, 6.2, 10.4, 7.6, 9.0);
                    p.cubic_to(7.9, 10.8, 8.6, 11.8, 9.8, 12.4);
                    p.cubic_to(9.2, 8.6, 10.2, 5.0, 12.8, 2.5);
                    p.close();
                });
                c.fill(&flame, ink);
            }
            Symbol::Power(Power::Ice) => {
                for i in 0..3u8 {
                    c.apart(|c| {
                        c.shift(12.0, 12.0);
                        c.turn(f32::from(i) * std::f32::consts::FRAC_PI_3);
                        c.line(&Shape::lines(&[(0.0, -9.5), (0.0, 9.5)]), ink, 1.7);
                        for y in [-1.0, 1.0f32] {
                            let twig = [(-3.0, 8.4 * y), (0.0, 5.4 * y), (3.0, 8.4 * y)];
                            c.line(&Shape::lines(&twig), ink, 1.7);
                        }
                    });
                }
            }
            Symbol::Power(Power::Quake) => {
                solid(c, &Shape::poly(&[(2.5, 19.0), (9.0, 6.5), (15.5, 19.0)]));
                solid(c, &Shape::poly(&[(17.5, 19.0), (12.9, 10.8), (15.0, 8.0), (21.5, 19.0)]));
            }
            Symbol::Power(Power::Shadow) => {
                for (x, y, r) in [(7.5, 14.5, 4.5), (12.0, 10.5, 5.5), (17.0, 14.0, 4.5)] {
                    c.fill(&Shape::circle(x, y, r), ink);
                }
                c.fill(&Shape::rounded(4.0, 13.0, 16.5, 6.0, 3.0), ink);
            }
            Symbol::Power(Power::Stars) => {
                for (x, y, r) in [(9.5, 13.5, 7.5), (17.8, 6.0, 4.6), (18.5, 18.0, 3.4)] {
                    c.fill(&star(x, y, r), ink);
                }
            }
            Symbol::Plus => {
                c.line(&Shape::lines(&[(12.0, 5.0), (12.0, 19.0)]), ink, 2.4);
                c.line(&Shape::lines(&[(5.0, 12.0), (19.0, 12.0)]), ink, 2.4);
            }
            Symbol::Pencil => {
                c.line(&Shape::lines(&[(8.0, 16.0), (17.5, 6.5)]), ink, 4.6);
                c.fill(&Shape::poly(&[(4.0, 20.0), (5.2, 14.6), (9.4, 18.8)]), ink);
            }
            Symbol::Bin => {
                c.line(&Shape::lines(&[(4.5, 7.0), (19.5, 7.0)]), ink, 2.0);
                c.line(&Shape::lines(&[(9.5, 7.0), (9.5, 4.0), (14.5, 4.0), (14.5, 7.0)]), ink, 2.0);
                c.line(&Shape::lines(&[(6.5, 7.0), (7.5, 20.0), (16.5, 20.0), (17.5, 7.0)]), ink, 2.0);
            }
            Symbol::Brush => {
                c.line(&Shape::lines(&[(12.5, 12.0), (19.5, 4.5)]), ink, 3.6);
                let hair = Shape::new(|p| {
                    p.move_to(9.6, 11.6);
                    p.cubic_to(13.6, 11.6, 14.6, 17.0, 10.8, 19.2);
                    p.cubic_to(8.6, 20.5, 5.0, 20.2, 3.2, 18.6);
                    p.cubic_to(5.6, 18.0, 5.0, 11.6, 9.6, 11.6);
                    p.close();
                });
                c.fill(&hair, ink);
            }
            Symbol::Off => {
                let ring = Shape::new(|p| {
                    p.move_to(7.4, 6.2);
                    p.cubic_to(1.6, 10.6, 4.2, 20.5, 12.0, 20.5);
                    p.cubic_to(19.8, 20.5, 22.4, 10.6, 16.6, 6.2);
                });
                c.line(&ring, ink, 2.4);
                c.line(&Shape::lines(&[(12.0, 3.0), (12.0, 11.0)]), ink, 2.4);
            }
        }
    });
}
