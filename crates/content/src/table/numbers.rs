//! What of a table is a number.

/// The numbers of a table, by its separator.
#[derive(Clone, Copy)]
pub(super) struct Numbers {
    /// Whether a comma may be the decimal point: not where it separates the cells.
    comma: bool,
}

impl Numbers {
    pub(super) fn of(separator: u8) -> Self {
        Self { comma: separator != b',' }
    }

    /// The value of a cell; `None` for what is no number.
    pub(super) fn value(self, cell: &str) -> Option<f64> {
        if !self.is_number(cell) {
            return None;
        }
        let value = if cell.contains(',') { cell.replace(',', ".").parse() } else { cell.parse() };
        // Of zeros one is as good as the other.
        value.ok().map(|value: f64| value + 0.0)
    }

    /// Whether a cell is a sign, digits with one decimal point at most, and an exponent, of which only a digit must be.
    pub(super) fn is_number(self, cell: &str) -> bool {
        let cell = without_sign(cell.as_bytes());
        let end = cell.iter().position(|byte| matches!(byte, b'e' | b'E'));
        let (mantissa, exponent) = match end {
            Some(end) => (&cell[..end], Some(&cell[end + 1..])),
            None => (cell, None),
        };
        let is_point = |byte: &u8| *byte == b'.' || (self.comma && *byte == b',');
        let points = mantissa.iter().filter(|byte| is_point(byte)).count();
        let digits = mantissa.iter().filter(|byte| byte.is_ascii_digit()).count();
        digits > 0 && points <= 1 && digits + points == mantissa.len() && exponent.is_none_or(is_exponent)
    }
}

fn is_exponent(text: &[u8]) -> bool {
    let digits = without_sign(text);
    !digits.is_empty() && digits.iter().all(u8::is_ascii_digit)
}

fn without_sign(text: &[u8]) -> &[u8] {
    text.strip_prefix(b"+").or_else(|| text.strip_prefix(b"-")).unwrap_or(text)
}
