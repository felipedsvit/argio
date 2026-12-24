//! Ícones da janela e a logo, desenhados com o `Painter` do `egui` numa grade de 16 × 16. O tema só
//! dá a cor, então servem aos dois temas. O nome lido e anunciado é o do botão, e não o do ícone.

use eframe::egui::{Color32, Mesh, Painter, Rect, Shape, Stroke, StrokeKind, Vec2, pos2};

/// O contorno da logo. É uma marca, e não uma informação: não precisa do contraste dos ícones.
pub const LOGO_EDGE: Color32 = Color32::from_rgb(0xae, 0x10, 0x33);

/// Um ícone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    New,
    Open,
    Save,
    SaveAs,
    Print,
    Undo,
    Redo,
    Search,
    Gear,
    Help,
    Minimize,
    Maximize,
    Close,
    ChevronDown,
    Plus,
    Minus,
    Fit,
    Panel,
    Console,
    Wire,
    Junction,
    Pointer,
    Move,
    Rotate,
    Delete,
    Pan,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ZoomWindow,
    ZoomSelection,
    Run,
    Stop,
    Step,
    Arrange,
    Grid,
    Numbers,
    Values,
    Layers,
    ExportPdf,
}

/// Logo do ArgIO: um "A" cuja perna esquerda é um raio.
///
/// Mesma geometria de `icons/logo.svg`: as pistas de circuito ficam de fora, porque não se veem a este tamanho.
pub fn logo(p: &Painter, rect: Rect) {
    let side = rect.width().min(rect.height());
    let origin = rect.center() - Vec2::splat(side / 2.0);
    let at = |(x, y): (f32, f32)| origin + Vec2::new(x + 52.0, y - 22.0) * side / 1130.0;
    let rgb = Color32::from_rgb;
    let part = |pts: &[((f32, f32), Color32)], triangles: &[[u32; 3]]| {
        let mut mesh = Mesh::default();
        for &(point, color) in pts {
            mesh.colored_vertex(at(point), color);
        }
        for &[a, b, c] in triangles {
            mesh.add_triangle(a, b, c);
        }
        p.add(Shape::mesh(mesh));
        // O contorno suaviza os bordos da malha.
        let outline = pts.iter().map(|&(point, _)| at(point)).collect();
        p.add(Shape::closed_line(outline, Stroke::new(side / 48.0, LOGO_EDGE)));
    };
    let (dark, red) = (rgb(0xa3, 0x0e, 0x2d), rgb(0xd2, 0x13, 0x36));
    // Dobra inferior.
    part(
        &[
            ((587.0, 681.0), rgb(0x8c, 0x0c, 0x2a)),
            ((691.0, 924.0), rgb(0x76, 0x0a, 0x24)),
            ((365.0, 924.0), rgb(0xbe, 0x10, 0x34)),
        ],
        &[[0, 1, 2]],
    );
    // Raio.
    let mid = rgb(0xc4, 0x11, 0x33);
    part(
        &[
            ((28.0, 757.0), rgb(0xb4, 0x0f, 0x31)),
            ((328.0, 34.0), rgb(0xe0, 0x2c, 0x48)),
            ((569.0, 34.0), red),
            ((321.0, 648.0), mid),
            ((511.0, 648.0), mid),
            ((60.0, 1141.0), dark),
            ((259.0, 757.0), rgb(0xb4, 0x0f, 0x31)),
        ],
        &[[0, 1, 2], [0, 2, 3], [0, 3, 6], [6, 3, 4], [6, 4, 5]],
    );
    // Perna direita.
    part(
        &[
            ((569.0, 34.0), rgb(0x86, 0x0a, 0x28)),
            ((998.0, 1093.0), red),
            ((758.0, 1093.0), red),
            ((446.0, 342.0), rgb(0xa0, 0x0e, 0x2e)),
        ],
        &[[0, 1, 2], [0, 2, 3]],
    );
}

/// Pinta o ícone no maior quadrado que cabe em `rect`.
pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let side = rect.width().min(rect.height());
    let origin = rect.center() - Vec2::splat(side / 2.0);
    let at = |x: f32, y: f32| pos2(origin.x + x * side / 16.0, origin.y + y * side / 16.0);
    let stroke = Stroke::new((side / 12.0).max(1.0), color);
    let path = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), stroke));
    };
    let circle = |x: f32, y: f32, r: f32| {
        p.circle_stroke(at(x, y), r * side / 16.0, stroke);
    };
    // Formas cheias, como na barra de referência.
    let fill = |pts: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(
            pts.iter().map(|&(x, y)| at(x, y)).collect(),
            color,
            Stroke::NONE,
        ));
    };
    let block = |x0: f32, y0: f32, x1: f32, y1: f32| {
        p.rect_filled(Rect::from_min_max(at(x0, y0), at(x1, y1)), 0.0, color);
    };
    let dot = |x: f32, y: f32, r: f32| {
        p.circle_filled(at(x, y), r * side / 16.0, color);
    };
    let thick = |pts: &[(f32, f32)], width: f32| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| at(x, y)).collect(),
            Stroke::new(width * side / 16.0, color),
        ));
    };
    // Folha cheia com o canto dobrado.
    let sheet = |x0: f32, y0: f32, x1: f32, y1: f32| {
        fill(&[(x0, y0), (x1 - 3.0, y0), (x1 - 3.0, y1), (x0, y1)]);
        fill(&[(x1 - 3.0, y0 + 3.0), (x1, y0 + 3.0), (x1, y1), (x1 - 3.0, y1)]);
        fill(&[(x1 - 2.3, y0), (x1, y0 + 2.3), (x1 - 2.3, y0 + 2.3)]);
    };
    // Disquete cheia: as ranhuras ficam vazias por construção.
    let floppy = || {
        block(1.5, 1.5, 4.0, 14.5);
        block(11.0, 1.5, 12.5, 7.0);
        fill(&[(12.5, 1.5), (14.5, 3.5), (14.5, 7.0), (12.5, 7.0)]);
        block(4.0, 6.0, 11.0, 7.0);
        block(8.5, 1.5, 11.0, 6.0);
        block(1.5, 7.0, 14.5, 9.0);
        block(12.0, 9.0, 14.5, 14.5);
        block(4.0, 13.0, 12.0, 14.5);
        block(5.0, 10.0, 11.0, 12.0);
    };
    match icon {
        Icon::New => sheet(3.0, 1.5, 13.0, 14.5),
        Icon::Open => {
            fill(&[(1.0, 3.0), (6.0, 3.0), (7.5, 5.0), (1.0, 5.0)]);
            block(1.0, 5.0, 12.5, 6.5);
            block(1.0, 6.5, 3.0, 9.0);
            fill(&[(4.0, 7.5), (15.5, 7.5), (13.0, 13.5), (1.5, 13.5)]);
        }
        Icon::Save => floppy(),
        Icon::SaveAs => {
            // Disquete cortada em diagonal pelo lápis.
            block(1.5, 1.5, 4.0, 14.5);
            block(4.0, 1.5, 5.0, 6.0);
            block(8.0, 1.5, 9.5, 6.0);
            block(5.0, 4.5, 8.0, 6.0);
            block(4.0, 12.5, 14.5, 14.5);
            block(12.5, 9.0, 14.5, 12.5);
            thick(&[(8.0, 11.0), (13.5, 4.0)], 3.0);
            fill(&[(6.6, 12.8), (7.0, 10.2), (9.2, 12.0)]);
        }
        Icon::Print => {
            block(4.5, 1.5, 11.5, 5.0);
            block(1.0, 5.5, 15.0, 9.0);
            block(1.0, 9.0, 3.5, 12.0);
            block(12.5, 9.0, 15.0, 12.0);
            block(4.5, 10.0, 11.5, 14.5);
        }
        Icon::Undo => {
            path(&[(3.0, 6.0), (10.0, 6.0), (13.0, 9.0), (10.0, 12.0), (6.0, 12.0)]);
            path(&[(6.0, 3.0), (3.0, 6.0), (6.0, 9.0)]);
        }
        Icon::Redo => {
            path(&[(13.0, 6.0), (6.0, 6.0), (3.0, 9.0), (6.0, 12.0), (10.0, 12.0)]);
            path(&[(10.0, 3.0), (13.0, 6.0), (10.0, 9.0)]);
        }
        Icon::Search => {
            circle(7.0, 7.0, 4.5);
            path(&[(10.5, 10.5), (14.0, 14.0)]);
        }
        Icon::Gear => {
            circle(8.0, 8.0, 4.0);
            circle(8.0, 8.0, 1.5);
            for i in 0..8 {
                let a = std::f32::consts::TAU * i as f32 / 8.0;
                path(&[
                    (8.0 + 4.0 * a.cos(), 8.0 + 4.0 * a.sin()),
                    (8.0 + 6.5 * a.cos(), 8.0 + 6.5 * a.sin()),
                ]);
            }
        }
        Icon::Help => {
            circle(8.0, 8.0, 6.5);
            path(&[(6.0, 6.0), (6.5, 4.5), (9.5, 4.5), (10.0, 6.0), (8.0, 8.5), (8.0, 10.0)]);
            p.circle_filled(at(8.0, 12.0), side / 16.0, color);
        }
        Icon::Minimize => path(&[(3.0, 11.0), (13.0, 11.0)]),
        Icon::Maximize => {
            p.rect_stroke(
                Rect::from_min_max(at(3.0, 3.0), at(13.0, 13.0)),
                0.0,
                stroke,
                StrokeKind::Middle,
            );
        }
        Icon::Close => {
            path(&[(4.0, 4.0), (12.0, 12.0)]);
            path(&[(12.0, 4.0), (4.0, 12.0)]);
        }
        Icon::ChevronDown => path(&[(4.0, 6.0), (8.0, 10.0), (12.0, 6.0)]),
        Icon::Plus => {
            path(&[(3.0, 8.0), (13.0, 8.0)]);
            path(&[(8.0, 3.0), (8.0, 13.0)]);
        }
        Icon::Minus => path(&[(3.0, 8.0), (13.0, 8.0)]),
        Icon::Fit => {
            path(&[(2.0, 6.0), (2.0, 2.0), (6.0, 2.0)]);
            path(&[(10.0, 2.0), (14.0, 2.0), (14.0, 6.0)]);
            path(&[(14.0, 10.0), (14.0, 14.0), (10.0, 14.0)]);
            path(&[(6.0, 14.0), (2.0, 14.0), (2.0, 10.0)]);
        }
        Icon::Panel => {
            path(&[(2.0, 3.0), (14.0, 3.0), (14.0, 13.0), (2.0, 13.0), (2.0, 3.0)]);
            path(&[(10.0, 3.0), (10.0, 13.0)]);
        }
        Icon::Console => {
            path(&[(2.0, 3.0), (14.0, 3.0), (14.0, 13.0), (2.0, 13.0), (2.0, 3.0)]);
            path(&[(4.0, 6.0), (6.5, 8.0), (4.0, 10.0)]);
            path(&[(8.0, 10.5), (12.0, 10.5)]);
        }
        Icon::Wire => {
            path(&[(2.0, 13.0), (2.0, 5.0), (14.0, 5.0), (14.0, 13.0)]);
            dot(2.0, 13.0, 1.6);
            dot(14.0, 13.0, 1.6);
        }
        Icon::Junction => {
            path(&[(1.0, 8.0), (15.0, 8.0)]);
            path(&[(8.0, 1.0), (8.0, 15.0)]);
            dot(8.0, 8.0, 2.4);
        }
        Icon::Pointer => {
            fill(&[(3.5, 1.0), (13.5, 9.0), (3.5, 13.5)]);
            thick(&[(7.0, 8.5), (10.5, 15.0)], 2.2);
        }
        Icon::Move => {
            thick(&[(8.0, 3.0), (8.0, 13.0)], 1.6);
            thick(&[(3.0, 8.0), (13.0, 8.0)], 1.6);
            fill(&[(8.0, 0.5), (10.5, 3.5), (5.5, 3.5)]);
            fill(&[(15.5, 8.0), (12.5, 10.5), (12.5, 5.5)]);
            fill(&[(8.0, 15.5), (5.5, 12.5), (10.5, 12.5)]);
            fill(&[(0.5, 8.0), (3.5, 5.5), (3.5, 10.5)]);
        }
        Icon::Rotate => {
            // Três quartos de volta, da direita até em cima, e a seta.
            let arc: Vec<_> = (0..=18u8)
                .map(|step| {
                    let angle = f32::from(step) * 15.0_f32.to_radians();
                    (8.0 + 5.5 * angle.cos(), 8.0 + 5.5 * angle.sin())
                })
                .collect();
            thick(&arc, 2.0);
            fill(&[(8.0, -0.3), (12.3, 2.5), (8.0, 5.3)]);
        }
        Icon::Delete => {
            block(2.0, 3.0, 14.0, 4.8);
            block(5.5, 1.0, 10.5, 3.0);
            fill(&[(3.5, 6.0), (12.5, 6.0), (11.5, 15.0), (4.5, 15.0)]);
        }
        Icon::Pan => {
            for (x, top) in [(4.8, 3.5), (7.3, 1.8), (9.8, 2.3), (12.3, 4.0)] {
                thick(&[(x, top), (x, 10.0)], 1.9);
                dot(x, top, 0.95);
            }
            thick(&[(1.8, 8.0), (5.0, 11.5)], 2.0);
            fill(&[(3.9, 8.5), (13.2, 8.5), (13.2, 11.0), (11.0, 15.0), (6.0, 15.0), (3.9, 11.5)]);
        }
        Icon::ZoomIn | Icon::ZoomOut | Icon::ZoomReset => {
            circle(7.0, 7.0, 5.5);
            thick(&[(11.0, 11.0), (15.0, 15.0)], 2.4);
            if icon == Icon::ZoomReset {
                path(&[(5.2, 5.4), (6.4, 4.4), (6.4, 9.8)]);
                path(&[(8.8, 5.0), (8.8, 9.8)]);
            } else {
                path(&[(4.2, 7.0), (9.8, 7.0)]);
            }
            if icon == Icon::ZoomIn {
                path(&[(7.0, 4.2), (7.0, 9.8)]);
            }
        }
        Icon::ZoomWindow | Icon::ZoomSelection => {
            path(&[(1.0, 5.0), (1.0, 1.0), (5.0, 1.0)]);
            path(&[(11.0, 1.0), (15.0, 1.0), (15.0, 5.0)]);
            path(&[(1.0, 11.0), (1.0, 15.0), (5.0, 15.0)]);
            circle(7.5, 7.5, 3.5);
            thick(&[(10.0, 10.0), (14.5, 14.5)], 2.4);
            if icon == Icon::ZoomSelection {
                dot(7.5, 7.5, 1.6);
            }
        }
        Icon::Run => fill(&[(3.5, 1.5), (14.0, 8.0), (3.5, 14.5)]),
        Icon::Stop => block(3.0, 3.0, 13.0, 13.0),
        Icon::Step => {
            fill(&[(2.5, 2.0), (10.5, 8.0), (2.5, 14.0)]);
            block(11.0, 2.0, 13.5, 14.0);
        }
        Icon::Arrange => {
            block(1.5, 1.0, 3.0, 15.0);
            block(4.5, 3.0, 14.5, 6.5);
            block(4.5, 9.5, 10.5, 13.0);
        }
        Icon::Grid => {
            for line in [1.5, 5.8, 10.2, 14.5] {
                path(&[(line, 1.5), (line, 14.5)]);
                path(&[(1.5, line), (14.5, line)]);
            }
        }
        Icon::Numbers => {
            // Um símbolo com o 1 em cima e o 2 embaixo.
            path(&[(5.0, 0.5), (5.0, 5.0)]);
            path(&[(2.0, 5.0), (8.0, 5.0), (8.0, 11.0), (2.0, 11.0), (2.0, 5.0)]);
            path(&[(5.0, 11.0), (5.0, 15.5)]);
            path(&[(10.5, 2.2), (12.0, 1.0), (12.0, 6.0)]);
            path(&[
                (10.5, 10.5),
                (13.5, 10.5),
                (13.5, 12.7),
                (10.5, 12.7),
                (10.5, 15.0),
                (13.5, 15.0),
            ]);
        }
        Icon::Values => {
            // Uma etiqueta com linhas de texto.
            path(&[(1.5, 3.0), (14.5, 3.0), (14.5, 13.0), (1.5, 13.0), (1.5, 3.0)]);
            path(&[(4.0, 6.2), (12.0, 6.2)]);
            path(&[(4.0, 9.8), (9.0, 9.8)]);
        }
        Icon::Layers => {
            fill(&[(8.0, 1.0), (15.0, 4.8), (8.0, 8.6), (1.0, 4.8)]);
            thick(&[(1.0, 8.2), (8.0, 12.0), (15.0, 8.2)], 1.7);
            thick(&[(1.0, 11.4), (8.0, 15.2), (15.0, 11.4)], 1.7);
        }
        Icon::ExportPdf => {
            fill(&[(1.5, 1.5), (7.5, 1.5), (7.5, 14.5), (1.5, 14.5)]);
            fill(&[(7.5, 4.5), (10.5, 4.5), (10.5, 14.5), (7.5, 14.5)]);
            fill(&[(8.2, 1.5), (10.5, 3.8), (8.2, 3.8)]);
            fill(&[(12.5, 7.0), (16.0, 10.0), (12.5, 13.0)]);
        }
    }
}
