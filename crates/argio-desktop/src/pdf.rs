//! A folha para imprimir: um PDF de uma página, com a moldura, a legenda e o desenho em vetores
//! (ADR-036).
//!
//! Recebe as mesmas formas que a tela desenharia, então a folha não tem um segundo desenho para
//! manter. O arquivo é montado à mão, porque usa uma parte pequena do formato, e a fonte da tela vai
//! dentro dele, para que qualquer letra saia igual em qualquer leitor.

mod font;

use eframe::egui::epaint::{ColorMode, PathShape, TextShape};
use eframe::egui::{Color32, Pos2, Rect, Shape, Stroke, pos2};
use font::Face;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Pontos do PDF em um milímetro.
const MM: f32 = 72.0 / 25.4;
/// Folhas deitadas, da menor para a maior: nome, largura e altura em milímetros.
const SHEETS: [(&str, f32, f32); 2] = [("A4", 297.0, 210.0), ("A3", 420.0, 297.0)];
/// Margens em milímetros. A da esquerda é maior, para arquivar.
const BINDING: f32 = 20.0;
const MARGIN: f32 = 10.0;
/// Altura da legenda e folga do desenho até a moldura, em milímetros.
const TITLE: f32 = 12.0;
const GAP: f32 = 5.0;
/// Largura de uma unidade de grade no papel, em milímetros: a maior, para um desenho pequeno não
/// virar cartaz, e a menor em que os textos ainda se leem em A4.
const LARGEST: f32 = 5.0;
const SMALLEST: f32 = 2.5;
/// Tamanho dos textos da legenda, em pontos.
const TEXT: f32 = 10.0;

/// O que a folha mostra.
pub struct Sheet<'a> {
    /// As formas do desenho, em uma escala qualquer.
    pub shapes: &'a [Shape],
    /// A área que elas ocupam.
    pub bounds: Rect,
    /// Quanto uma unidade de grade mede nessa escala.
    pub unit: f32,
    /// O nome do projeto.
    pub name: &'a str,
    /// O resto da legenda, depois do formato do papel, da esquerda para a direita.
    pub notes: &'a [String],
}

impl Sheet<'_> {
    /// O arquivo pronto. `None` se a fonte da tela não puder ser usada.
    pub fn pdf(&self) -> Option<Vec<u8>> {
        let definitions = eframe::egui::FontDefinitions::default();
        let family = definitions.families.get(&eframe::egui::FontFamily::Proportional)?;
        let data = definitions.font_data.get(family.first()?)?;
        let face = Face::parse((*data.font).as_ref())?;
        let room = |(_, width, height): (&str, f32, f32)| {
            Rect::from_min_max(
                pos2(BINDING + GAP, MARGIN + GAP) * MM,
                pos2(width - MARGIN - GAP, height - MARGIN - TITLE - GAP) * MM,
            )
        };
        let scale = |sheet: (&str, f32, f32)| {
            let fits = room(sheet).size() / self.bounds.size().max(eframe::egui::Vec2::splat(1.0));
            fits.min_elem().min(LARGEST * MM / self.unit)
        };
        let readable = |sheet: &(&str, f32, f32)| scale(*sheet) * self.unit >= SMALLEST * MM;
        let [_, largest] = SHEETS;
        let sheet = SHEETS.into_iter().find(readable).unwrap_or(largest);
        let (paper, width, height) = (sheet.0, sheet.1 * MM, sheet.2 * MM);

        let mut page = Page { face: &face, used: BTreeMap::new(), out: String::new() };
        // O eixo vertical do PDF sobe, e o da tela desce.
        page.op(format_args!("1 0 0 -1 0 {height:.2} cm 1 j"));
        self.frame(&mut page, paper, width, height);
        let (scale, center) = (scale(sheet), room(sheet).center());
        let origin = center - self.bounds.center().to_vec2() * scale;
        page.op(format_args!("q {scale:.5} 0 0 {scale:.5} {:.2} {:.2} cm", origin.x, origin.y));
        for shape in self.shapes {
            page.shape(shape);
        }
        page.op(format_args!("Q"));
        Some(write(&face, &page.used, &page.out, (width, height), self.name))
    }

    /// A moldura e a legenda, embaixo.
    fn frame(&self, page: &mut Page<'_>, paper: &str, width: f32, height: f32) {
        let stroke = |width| Stroke::new(width, Color32::BLACK);
        let (left, right) = (BINDING * MM, width - MARGIN * MM);
        let (top, bottom) = (MARGIN * MM, height - MARGIN * MM);
        let title = bottom - TITLE * MM;
        let corners = [(left, top), (right, top), (right, bottom), (left, bottom)];
        page.path(&corners.map(|(x, y)| pos2(x, y)), true, Color32::TRANSPARENT, stroke(1.4));
        page.path(
            &[pos2(left, title), pos2(right, title)],
            false,
            Color32::TRANSPARENT,
            stroke(0.7),
        );
        let base = (title + bottom + TEXT * 0.7) / 2.0;
        // Da direita para a esquerda, e o nome fica com o que sobrar.
        let mut edge = right;
        let notes = self.notes.iter().map(String::as_str).rev().chain([paper]);
        for note in notes {
            let size = page.face.width(note) * TEXT;
            page.text(pos2(edge - size - 3.0 * MM, base), TEXT, Color32::BLACK, note);
            edge -= size + 6.0 * MM;
            page.path(
                &[pos2(edge, title), pos2(edge, bottom)],
                false,
                Color32::TRANSPARENT,
                stroke(0.7),
            );
        }
        let room = (edge - left) / TEXT - 6.0 * MM / TEXT;
        let mut name = self.name.to_owned();
        while page.face.width(&name) > room {
            // Tira a letra antes das reticências, até caber.
            let kept: Vec<char> = name.trim_end_matches('…').chars().collect();
            let Some((_, kept)) = kept.split_last() else { break };
            name = kept.iter().chain(['…'].iter()).collect();
        }
        page.text(pos2(left + 3.0 * MM, base), TEXT, Color32::BLACK, &name);
    }
}

/// O conteúdo da página, em operadores do PDF.
struct Page<'a> {
    face: &'a Face<'a>,
    /// As letras usadas, pelo número delas na fonte.
    used: BTreeMap<u16, char>,
    out: String,
}

/// A cor sobre o papel branco, ou `None` se não aparece.
fn on_paper(color: Color32) -> Option<[f32; 3]> {
    let [red, green, blue, alpha] = color.to_array();
    let rest = 255 - alpha;
    let part = |value: u8| f32::from(value.saturating_add(rest)) / 255.0;
    (alpha > 0).then(|| [red, green, blue].map(part))
}

impl Page<'_> {
    fn op(&mut self, text: std::fmt::Arguments<'_>) {
        // Escrever em um texto não falha.
        let _ = writeln!(self.out, "{text}");
    }

    fn fill_color(&mut self, color: Color32) -> bool {
        let Some([red, green, blue]) = on_paper(color) else { return false };
        self.op(format_args!("{red:.3} {green:.3} {blue:.3} rg"));
        true
    }

    fn stroke_color(&mut self, stroke: Stroke) -> bool {
        let Some([red, green, blue]) = on_paper(stroke.color).filter(|_| stroke.width > 0.0) else {
            return false;
        };
        self.op(format_args!("{red:.3} {green:.3} {blue:.3} RG {:.3} w", stroke.width));
        true
    }

    /// Pinta o caminho que `draw` escrever.
    fn paint(&mut self, fill: Color32, stroke: Stroke, draw: impl Fn(&mut Self)) {
        let (fill, stroke) = (self.fill_color(fill), self.stroke_color(stroke));
        let operator = match (fill, stroke) {
            (true, true) => "B",
            (true, false) => "f",
            (false, true) => "S",
            (false, false) => return,
        };
        draw(self);
        self.op(format_args!("{operator}"));
    }

    fn path(&mut self, points: &[Pos2], closed: bool, fill: Color32, stroke: Stroke) {
        self.paint(fill, stroke, |page| {
            for (index, at) in points.iter().enumerate() {
                let operator = if index == 0 { "m" } else { "l" };
                page.op(format_args!("{:.2} {:.2} {operator}", at.x, at.y));
            }
            if closed {
                page.op(format_args!("h"));
            }
        });
    }

    fn curve(&mut self, [one, two, to]: [Pos2; 3]) {
        let [a, b, c] = [one, two, to];
        self.op(format_args!(
            "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
            a.x, a.y, b.x, b.y, c.x, c.y
        ));
    }

    fn ellipse(&mut self, center: Pos2, (rx, ry): (f32, f32), fill: Color32, stroke: Stroke) {
        // Quatro curvas, com o desvio usual para imitar o arco.
        const BEND: f32 = 0.552_285;
        let at = |x: f32, y: f32| pos2(center.x + x * rx, center.y + y * ry);
        self.paint(fill, stroke, |page| {
            let start = at(1.0, 0.0);
            page.op(format_args!("{:.2} {:.2} m", start.x, start.y));
            page.curve([at(1.0, BEND), at(BEND, 1.0), at(0.0, 1.0)]);
            page.curve([at(-BEND, 1.0), at(-1.0, BEND), at(-1.0, 0.0)]);
            page.curve([at(-1.0, -BEND), at(-BEND, -1.0), at(0.0, -1.0)]);
            page.curve([at(BEND, -1.0), at(1.0, -BEND), start]);
            page.op(format_args!("h"));
        });
    }

    fn shape(&mut self, shape: &Shape) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| self.shape(shape)),
            Shape::Circle(circle) => {
                let radius = (circle.radius, circle.radius);
                self.ellipse(circle.center, radius, circle.fill, circle.stroke);
            }
            Shape::Ellipse(ellipse) => {
                let radius = (ellipse.radius.x, ellipse.radius.y);
                self.ellipse(ellipse.center, radius, ellipse.fill, ellipse.stroke);
            }
            Shape::LineSegment { points, stroke } => {
                self.path(points, false, Color32::TRANSPARENT, *stroke);
            }
            Shape::Path(PathShape { points, closed, fill, stroke }) => {
                let color = match stroke.color {
                    ColorMode::Solid(color) => color,
                    ColorMode::UV(_) => Color32::BLACK,
                };
                self.path(points, *closed, *fill, Stroke::new(stroke.width, color));
            }
            Shape::Rect(rect) => {
                let area = rect.rect;
                let corners =
                    [area.left_top(), area.right_top(), area.right_bottom(), area.left_bottom()];
                self.path(&corners, true, rect.fill, rect.stroke);
            }
            Shape::Text(text) => self.galley(text),
            // O desenho do esquema não usa nenhuma destas.
            Shape::Noop
            | Shape::Band(_)
            | Shape::Mesh(_)
            | Shape::QuadraticBezier(_)
            | Shape::CubicBezier(_)
            | Shape::Callback(_)
            | Shape::Clear(_) => {}
        }
    }

    fn galley(&mut self, text: &TextShape) {
        let Some(section) = text.galley.job.sections.first() else { return };
        let color = match (text.override_text_color, section.format.color) {
            (Some(color), _) => color,
            (None, Color32::PLACEHOLDER) => text.fallback_color,
            (None, color) => color,
        };
        for row in &text.galley.rows {
            let Some(first) = row.glyphs.first() else { continue };
            let at = text.pos + row.pos.to_vec2() + first.pos.to_vec2();
            let line: String = row.glyphs.iter().map(|glyph| glyph.chr).collect();
            self.text(at, section.format.font_id.size, color, &line);
        }
    }

    /// Escreve uma linha, com o começo da linha de base em `at`.
    fn text(&mut self, at: Pos2, size: f32, color: Color32, line: &str) {
        if !self.fill_color(color) {
            return;
        }
        let mut codes = String::new();
        for letter in line.chars() {
            let glyph = self.face.glyph(letter);
            self.used.entry(glyph).or_insert(letter);
            let _ = write!(codes, "{glyph:04X}");
        }
        self.op(format_args!(
            "BT /F {size:.2} Tf 1 0 0 -1 {:.2} {:.2} Tm <{codes}> Tj ET",
            at.x, at.y
        ));
    }
}

/// Um texto do PDF em UTF-16, que aceita qualquer letra e não tem caractere especial.
fn utf16(text: &str) -> String {
    text.encode_utf16().fold(String::new(), |mut all, unit| {
        let _ = write!(all, "{unit:04X}");
        all
    })
}

/// Junta as partes do arquivo, com a tabela que diz onde cada uma começa.
fn write(
    face: &Face<'_>,
    used: &BTreeMap<u16, char>,
    content: &str,
    (width, height): (f32, f32),
    name: &str,
) -> Vec<u8> {
    let widths = used.keys().fold(String::new(), |mut all, glyph| {
        let _ = write!(all, "{glyph} [{:.0}] ", face.advance(*glyph) * 1000.0);
        all
    });
    let mut letters = String::from(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /A def \
         /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n",
    );
    // O formato aceita até 100 letras em cada bloco.
    for block in used.iter().collect::<Vec<_>>().chunks(100) {
        let _ = writeln!(letters, "{} beginbfchar", block.len());
        for (glyph, letter) in block {
            let _ = writeln!(letters, "<{glyph:04X}> <{}>", utf16(&letter.to_string()));
        }
        letters.push_str("endbfchar\n");
    }
    letters.push_str("endcmap CMapName currentdict /CMap defineresource pop end end");
    let [left, bottom, right, top] = face.bounds();
    let (ascent, descent) = face.heights();
    let font = "/BaseFont /ArgIO /Subtype";
    let parts: [(String, Option<&[u8]>); 10] = [
        ("/Type /Catalog /Pages 2 0 R".to_owned(), None),
        ("/Type /Pages /Kids [3 0 R] /Count 1".to_owned(), None),
        (
            format!(
                "/Type /Page /Parent 2 0 R /MediaBox [0 0 {width:.2} {height:.2}] /Contents 4 0 R \
                 /Resources << /Font << /F 5 0 R >> >>"
            ),
            None,
        ),
        (String::new(), Some(content.as_bytes())),
        (
            format!(
                "/Type /Font {font} /Type0 /Encoding /Identity-H /DescendantFonts [6 0 R] \
                 /ToUnicode 9 0 R"
            ),
            None,
        ),
        (
            format!(
                "/Type /Font {font} /CIDFontType2 /CIDToGIDMap /Identity /CIDSystemInfo \
                 << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 7 0 R \
                 /W [{widths}]"
            ),
            None,
        ),
        (
            format!(
                "/Type /FontDescriptor /FontName /ArgIO /Flags 4 /ItalicAngle 0 /StemV 60 \
                 /FontBBox [{left:.0} {bottom:.0} {right:.0} {top:.0}] /Ascent {ascent:.0} \
                 /Descent {descent:.0} /CapHeight {ascent:.0} /FontFile2 8 0 R"
            ),
            None,
        ),
        (format!("/Length1 {}", face.file().len()), Some(face.file())),
        (String::new(), Some(letters.as_bytes())),
        (format!("/Title <FEFF{}> /Producer (ArgIO)", utf16(name)), None),
    ];
    let mut file = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut places = String::new();
    for (index, (entries, stream)) in parts.iter().enumerate() {
        let _ = writeln!(places, "{:010} 00000 n ", file.len());
        let number = index + 1;
        file.extend(format!("{number} 0 obj\n<< {entries}").bytes());
        if let Some(stream) = stream {
            file.extend(format!(" /Length {} >>\nstream\n", stream.len()).bytes());
            file.extend_from_slice(stream);
            file.extend(b"\nendstream\nendobj\n");
        } else {
            file.extend(b" >>\nendobj\n");
        }
    }
    let (start, count) = (file.len(), parts.len() + 1);
    file.extend(format!("xref\n0 {count}\n0000000000 65535 f \n{places}").bytes());
    file.extend(
        format!(
            "trailer\n<< /Size {count} /Root 1 0 R /Info 10 0 R >>\nstartxref\n{start}\n%%EOF\n"
        )
        .bytes(),
    );
    file
}
