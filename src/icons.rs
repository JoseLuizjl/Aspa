use eframe::egui::{Color32, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, vec2};

pub fn mark(ui: &Ui, origin: Pos2) {
    let colors = crate::theme::colors(ui);
    // Split the outline at the inner notch for convex fills.
    for (color, path) in [
        (
            Color32::from_rgb(0, 168, 129),
            &[
                (4, 44),
                (36, 8),
                (40, 5),
                (44, 4),
                (48, 5),
                (51, 8),
                (53, 13),
                (45, 24),
                (21, 51),
                (12, 55),
                (7, 56),
                (3, 54),
                (1, 51),
                (2, 47),
            ][..],
        ),
        (
            Color32::from_rgb(0, 168, 129),
            &[
                (44, 4),
                (48, 5),
                (51, 8),
                (53, 13),
                (62, 49),
                (62, 54),
                (60, 57),
                (57, 59),
                (53, 59),
                (50, 58),
                (40, 52),
                (44, 24),
            ][..],
        ),
        (
            colors.brand,
            &[
                (22, 57),
                (38, 38),
                (34, 56),
                (32, 59),
                (28, 60),
                (24, 60),
                (21, 59),
            ][..],
        ),
    ] {
        ui.painter().add(Shape::convex_polygon(
            path.iter()
                .map(|&(x, y)| origin + vec2(x as f32, y as f32) * 0.69)
                .collect(),
            color,
            Stroke::NONE,
        ));
    }
}
#[derive(Clone, Copy)]
pub enum Icon {
    Keyboard,
    Cc,
    Sun,
    Moon,
    Trash,
    History,
    Phones,
    Swap,
    Mic,
    Live,
    Speaker,
    Translate,
    Replay,
    Play,
    Latest,
    Stop,
    Tune,
    Reset,
    Refresh,
    Clear,
    Copy,
    Check,
    Information,
    Chevron,
}
pub fn draw(ui: &Ui, center: Pos2, icon: Icon, color: Color32) {
    let colors = crate::theme::colors(ui);
    use Icon::*;
    let painter = ui.painter();
    let pt = |x: f32, y: f32| center + vec2(x - 10., y - 10.);
    let pen = Stroke::new(1.55f32, color);
    let line = |points: &[(i8, i8)]| {
        painter.add(Shape::line(
            points
                .iter()
                .map(|&(x, y)| pt(x as f32, y as f32))
                .collect(),
            pen,
        ));
    };
    let arc = |radius: f32, a: f32, b: f32| {
        painter.add(Shape::line(
            (0..=24)
                .map(|i| {
                    let t = (a + (b - a) * i as f32 / 24.).to_radians();
                    center + vec2(t.cos(), t.sin()) * radius
                })
                .collect(),
            pen,
        ));
    };
    let outline = |x, y, w, h, r: u8| {
        painter.rect_stroke(
            Rect::from_min_size(pt(x, y), vec2(w, h)),
            r,
            pen,
            StrokeKind::Middle,
        );
    };
    match icon {
        Keyboard => {
            outline(1., 4., 18., 12., 2);
            for x in [4., 8., 12., 16.] {
                for y in [7., 10.] {
                    painter.circle_filled(pt(x, y), 0.85, color);
                }
            }
            line(&[(6, 13), (14, 13)]);
        }
        Cc => {
            outline(2., 3.5, 16., 13., 2);
            line(&[(9, 8), (7, 8), (6, 9), (6, 11), (7, 12), (9, 12)]);
            line(&[(15, 8), (13, 8), (12, 9), (12, 11), (13, 12), (15, 12)]);
        }
        Sun => {
            painter.circle_stroke(center, 4., pen);
            for i in 0..8 {
                let ray = eframe::egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                painter.line_segment([center + ray * 6.5, center + ray * 9.], pen);
            }
        }
        Moon => {
            arc(8., 0., 270.);
            let offset = vec2(5., -5.);
            painter.add(Shape::line(
                (0..=24)
                    .map(|i| {
                        let angle = (59. + i as f32 * 152. / 24.).to_radians();
                        center + offset + vec2(angle.cos(), angle.sin()) * 5.83
                    })
                    .collect(),
                pen,
            ));
        }
        Trash => {
            line(&[(3, 5), (17, 5)]);
            line(&[(7, 5), (7, 2), (13, 2), (13, 5)]);
            line(&[(5, 5), (6, 18), (14, 18), (15, 5)]);
            line(&[(9, 9), (9, 14)]);
            line(&[(11, 9), (11, 14)]);
        }
        History => {
            arc(7.5, -145., 175.);
            line(&[(2, 2), (2, 7), (7, 7)]);
            line(&[(10, 6), (10, 10), (14, 12)]);
        }
        Phones => {
            arc(7., 180., 360.);
            outline(3., 10., 3., 6., 1);
            outline(14., 10., 3., 6., 1);
        }
        Swap => {
            line(&[(3, 6), (16, 6), (13, 3)]);
            line(&[(17, 14), (4, 14), (7, 17)]);
        }
        Mic | Live => {
            outline(7.5, 2., 5., 9.5, 3);
            line(&[
                (4, 8),
                (4, 10),
                (5, 12),
                (7, 14),
                (10, 15),
                (13, 14),
                (15, 12),
                (16, 10),
                (16, 8),
            ]);
            if matches!(icon, Live) {
                line(&[(1, 6), (1, 11)]);
                line(&[(19, 6), (19, 11)]);
            } else {
                line(&[(7, 18), (13, 18)]);
            }
            line(&[(10, 15), (10, 18)]);
        }
        Speaker => {
            line(&[(3, 8), (6, 8), (10, 4), (10, 16), (6, 12), (3, 12), (3, 8)]);
            arc(4., -47., 47.);
            arc(7.5, -47., 47.);
        }
        Translate => {
            line(&[(1, 5), (12, 5)]);
            line(&[(6, 2), (6, 5)]);
            line(&[(10, 5), (8, 9), (5, 12), (2, 14)]);
            line(&[(4, 7), (6, 10), (9, 12)]);
            line(&[(10, 17), (14, 8), (18, 17)]);
            line(&[(12, 14), (16, 14)]);
        }
        Replay | Reset => {
            arc(6.6, -149., 151.);
            line(&[(3, 3), (3, 8), (8, 8)]);
            if matches!(icon, Reset) {
                line(&[(10, 6), (10, 10), (13, 12)]);
            }
        }
        Play => {
            painter.add(Shape::convex_polygon(
                vec![pt(5., 3.), pt(17., 10.), pt(5., 17.)],
                color,
                Stroke::NONE,
            ));
        }
        Latest => {
            line(&[(10, 2), (10, 14)]);
            line(&[(5, 9), (10, 14), (15, 9)]);
            line(&[(4, 18), (16, 18)]);
        }
        Stop => outline(4., 4., 12., 12., 2),
        Tune => {
            for (x, y) in [(8., 5.), (12., 15.)] {
                painter.line_segment([pt(2., y), pt(18., y)], pen);
                painter.circle(pt(x, y), 2.6, colors.surface, pen);
            }
        }
        Refresh => {
            arc(6.6, -160., -20.);
            arc(6.6, 20., 160.);
            line(&[(17, 3), (17, 8), (12, 8)]);
            line(&[(3, 17), (3, 12), (8, 12)]);
        }
        Clear => {
            line(&[(5, 5), (15, 15)]);
            line(&[(5, 15), (15, 5)]);
        }
        Check => line(&[(5, 10), (9, 14), (15, 7)]),
        Copy => {
            outline(7., 7., 9., 10., 1);
            line(&[(5, 13), (3, 13), (3, 3), (12, 3), (12, 5)]);
        }
        Information => {
            painter.circle_stroke(center, 7.3, pen);
            line(&[(10, 9), (10, 14)]);
            painter.circle_filled(pt(10., 6.3), 1., color);
        }
        Chevron => line(&[(6, 8), (10, 12), (14, 8)]),
    }
}
