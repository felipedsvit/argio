//! O que o PDF precisa saber de uma fonte TrueType: o número e a largura de cada letra.
//!
//! A fonte é a Tinos, embutida no programa. Mesmo assim, toda leitura confere o tamanho do arquivo.

/// Uma fonte TrueType aberta.
pub(super) struct Face<'a> {
    file: &'a [u8],
    /// Unidades da fonte em um corpo.
    units: f32,
    /// Onde começam a tabela que leva da letra ao desenho, no formato 4, e a das larguras.
    letters: usize,
    widths: usize,
    /// Quantos desenhos têm largura própria. Os seguintes repetem a última.
    counted: u16,
    bounds: [f32; 4],
    heights: (f32, f32),
}

fn number(file: &[u8], at: usize) -> Option<u16> {
    let bytes = file.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes(bytes.try_into().ok()?))
}

fn signed(file: &[u8], at: usize) -> Option<f32> {
    Some(f32::from(number(file, at)?.cast_signed()))
}

fn offset(file: &[u8], at: usize) -> Option<usize> {
    let bytes = file.get(at..at.checked_add(4)?)?;
    usize::try_from(u32::from_be_bytes(bytes.try_into().ok()?)).ok()
}

impl<'a> Face<'a> {
    pub(super) fn parse(file: &'a [u8]) -> Option<Self> {
        let table = |name: &[u8; 4]| {
            let mut entries = (0..usize::from(number(file, 4)?)).map(|index| 12 + index * 16);
            let entry = entries.find(|at| file.get(*at..*at + 4) == Some(name))?;
            offset(file, entry + 8)
        };
        let (head, hhea, cmap) = (table(b"head")?, table(b"hhea")?, table(b"cmap")?);
        let mut maps = (0..usize::from(number(file, cmap + 2)?)).map(|index| cmap + 4 + index * 8);
        let letters = maps.find_map(|entry| {
            let at = cmap + offset(file, entry + 4)?;
            (number(file, at)? == 4).then_some(at)
        })?;
        let units = f32::from(number(file, head + 18)?);
        let per_mille = |at| Some(signed(file, at)? * 1000.0 / units);
        Some(Self {
            file,
            units,
            letters,
            widths: table(b"hmtx")?,
            counted: number(file, hhea + 34)?,
            bounds: [
                per_mille(head + 36)?,
                per_mille(head + 38)?,
                per_mille(head + 40)?,
                per_mille(head + 42)?,
            ],
            heights: (per_mille(hhea + 4)?, per_mille(hhea + 6)?),
        })
    }

    pub(super) fn file(&self) -> &[u8] {
        self.file
    }

    /// Os limites de todas as letras, em milésimos do corpo: esquerda, baixo, direita e cima.
    pub(super) fn bounds(&self) -> [f32; 4] {
        self.bounds
    }

    /// Quanto as letras sobem e descem da linha de base, em milésimos do corpo.
    pub(super) fn heights(&self) -> (f32, f32) {
        self.heights
    }

    /// O número do desenho da letra. 0 é o desenho que a fonte usa para o que não tem.
    pub(super) fn glyph(&self, letter: char) -> u16 {
        u16::try_from(u32::from(letter)).ok().and_then(|code| self.find(code)).unwrap_or(0)
    }

    fn find(&self, code: u16) -> Option<u16> {
        let read = |at| number(self.file, at);
        let double = usize::from(read(self.letters + 6)?);
        let ends = self.letters + 14;
        let (starts, deltas) = (ends + double + 2, ends + 2 * double + 2);
        let ranges = deltas + double;
        for at in (0..double).step_by(2) {
            if code > read(ends + at)? {
                continue;
            }
            let start = read(starts + at)?;
            if code < start {
                return None;
            }
            let (delta, range) = (read(deltas + at)?, read(ranges + at)?);
            if range == 0 {
                return Some(code.wrapping_add(delta));
            }
            // O formato conta esta distância a partir do próprio campo.
            let place = ranges + at + usize::from(range) + 2 * usize::from(code - start);
            let glyph = read(place)?;
            return Some(if glyph == 0 { 0 } else { glyph.wrapping_add(delta) });
        }
        None
    }

    /// A largura do desenho, em corpos.
    pub(super) fn advance(&self, glyph: u16) -> f32 {
        let index = glyph.min(self.counted.saturating_sub(1));
        let width = number(self.file, self.widths + 4 * usize::from(index));
        f32::from(width.unwrap_or(0)) / self.units
    }

    /// A largura de uma linha, em corpos.
    pub(super) fn width(&self, line: &str) -> f32 {
        line.chars().map(|letter| self.advance(self.glyph(letter))).sum()
    }
}
