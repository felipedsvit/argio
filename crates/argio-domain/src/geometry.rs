use crate::DomainError;

/// Maior valor absoluto de uma coordenada, em unidades de grade.
pub const MAX_COORDINATE: i32 = 100_000;

/// Posição em unidades de grade, com `y` crescendo para baixo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    x: i32,
    y: i32,
}

impl Point {
    /// Cria um ponto dentro da área de desenho.
    ///
    /// # Errors
    ///
    /// [`DomainError::OutOfRange`] se alguma coordenada passar de [`MAX_COORDINATE`].
    pub fn new(x: i32, y: i32) -> Result<Self, DomainError> {
        let range = -MAX_COORDINATE..=MAX_COORDINATE;
        if range.contains(&x) && range.contains(&y) {
            Ok(Self { x, y })
        } else {
            Err(DomainError::OutOfRange)
        }
    }

    /// Coordenada horizontal.
    #[must_use]
    pub fn x(self) -> i32 {
        self.x
    }

    /// Coordenada vertical.
    #[must_use]
    pub fn y(self) -> i32 {
        self.y
    }
}

/// Rotação horária em torno da origem do componente.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rotation {
    /// Sem rotação.
    #[default]
    R0,
    /// 90 graus.
    R90,
    /// 180 graus.
    R180,
    /// 270 graus.
    R270,
}

impl Rotation {
    /// O ângulo em graus.
    #[must_use]
    pub fn degrees(self) -> u16 {
        match self {
            Self::R0 => 0,
            Self::R90 => 90,
            Self::R180 => 180,
            Self::R270 => 270,
        }
    }

    /// A rotação seguinte, 90 graus no sentido horário.
    #[must_use]
    pub fn clockwise(self) -> Self {
        match self {
            Self::R0 => Self::R90,
            Self::R90 => Self::R180,
            Self::R180 => Self::R270,
            Self::R270 => Self::R0,
        }
    }

    /// Gira um deslocamento em torno da origem.
    #[must_use]
    pub fn apply(self, (x, y): (i32, i32)) -> (i32, i32) {
        match self {
            Self::R0 => (x, y),
            Self::R90 => (-y, x),
            Self::R180 => (-x, -y),
            Self::R270 => (y, -x),
        }
    }
}

impl TryFrom<u16> for Rotation {
    type Error = DomainError;

    fn try_from(degrees: u16) -> Result<Self, DomainError> {
        match degrees {
            0 => Ok(Self::R0),
            90 => Ok(Self::R90),
            180 => Ok(Self::R180),
            270 => Ok(Self::R270),
            other => Err(DomainError::InvalidRotation(other)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_should_refuse_coordinates_outside_the_drawing_area() {
        assert!(Point::new(MAX_COORDINATE, -MAX_COORDINATE).is_ok());
        assert_eq!(Point::new(MAX_COORDINATE + 1, 0), Err(DomainError::OutOfRange));
        assert_eq!(Point::new(0, i32::MIN), Err(DomainError::OutOfRange));
    }

    #[test]
    fn rotation_should_round_trip_and_refuse_other_angles() {
        for degrees in [0, 90, 180, 270] {
            assert_eq!(Rotation::try_from(degrees).unwrap().degrees(), degrees);
        }
        assert_eq!(Rotation::try_from(45), Err(DomainError::InvalidRotation(45)));
    }

    #[test]
    fn turning_clockwise_should_take_the_top_to_the_right() {
        let mut rotation = Rotation::R0;
        for expected in [(0, -2), (2, 0), (0, 2), (-2, 0)] {
            assert_eq!(rotation.apply((0, -2)), expected);
            rotation = rotation.clockwise();
        }
        assert_eq!(rotation, Rotation::R0);
    }
}
