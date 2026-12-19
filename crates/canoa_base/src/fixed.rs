/// The fixed-width number types (NUM3).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Fixed {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
}

impl Fixed {
    pub const ALL: [Fixed; 9] = [
        Fixed::I8,
        Fixed::I16,
        Fixed::I32,
        Fixed::I64,
        Fixed::U8,
        Fixed::U16,
        Fixed::U32,
        Fixed::U64,
        Fixed::F32,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Fixed::I8 => "i8",
            Fixed::I16 => "i16",
            Fixed::I32 => "i32",
            Fixed::I64 => "i64",
            Fixed::U8 => "u8",
            Fixed::U16 => "u16",
            Fixed::U32 => "u32",
            Fixed::U64 => "u64",
            Fixed::F32 => "f32",
        }
    }

    pub fn named(name: &str) -> Option<Fixed> {
        Fixed::ALL.into_iter().find(|fixed| fixed.name() == name)
    }

    pub fn is_whole(self) -> bool {
        self != Fixed::F32
    }

    pub fn is_signed(self) -> bool {
        matches!(self, Fixed::I8 | Fixed::I16 | Fixed::I32 | Fixed::I64)
    }

    pub fn width(self) -> u32 {
        match self {
            Fixed::I8 | Fixed::U8 => 8,
            Fixed::I16 | Fixed::U16 => 16,
            Fixed::I32 | Fixed::U32 | Fixed::F32 => 32,
            Fixed::I64 | Fixed::U64 => 64,
        }
    }

    /// The least and the greatest value of a whole-number type.
    pub fn range(self) -> (i128, i128) {
        if self.is_signed() {
            let half = 1i128 << (self.width() - 1);
            (-half, half - 1)
        } else {
            (0, (1i128 << self.width()) - 1)
        }
    }
}
