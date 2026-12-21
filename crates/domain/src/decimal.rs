use std::fmt;

/// An exact decimal number with at most two decimal places, held as a whole
/// number of hundredths so it never picks up a float's rounding error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Decimal(i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DecimalError {
    #[error("a number is digits with an optional sign and decimal point, such as 7.5 or -2")]
    Invalid,
    #[error("a number has at most {} decimal places", Decimal::MAX_PLACES)]
    TooManyPlaces,
    #[error("a number is between -{max} and {max}", max = Decimal::MAX)]
    TooLarge,
}

impl Decimal {
    pub const MAX_PLACES: u8 = 2;
    /// The largest magnitude, as written.
    pub const MAX: &str = "999999999.99";
    const MAX_HUNDREDTHS: i64 = 99_999_999_999;
    const MAX_WHOLE_DIGITS: usize = 9;

    /// Reads `-?digits(.digits)?` with at most two decimal places, after
    /// trimming. More places are refused, never rounded: "7.55" is not "7.6".
    /// Trailing zeros count as places: "7.500" is refused.
    pub fn parse(raw: &str) -> Result<Self, DecimalError> {
        let raw = raw.trim();
        let (negative, unsigned) = match raw.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, raw),
        };
        let (whole, fraction) = match unsigned.split_once('.') {
            Some((whole, fraction)) => (whole, Some(fraction)),
            None => (unsigned, None),
        };
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if !digits(whole) || fraction.is_some_and(|f| !digits(f)) {
            return Err(DecimalError::Invalid);
        }
        let fraction = fraction.unwrap_or("");
        if fraction.len() > usize::from(Self::MAX_PLACES) {
            return Err(DecimalError::TooManyPlaces);
        }
        let whole = whole.trim_start_matches('0');
        if whole.len() > Self::MAX_WHOLE_DIGITS {
            return Err(DecimalError::TooLarge);
        }
        let number = |s: &str| s.parse::<i64>().unwrap_or(0);
        let cents = match fraction.len() {
            0 => 0,
            1 => number(fraction) * 10,
            _ => number(fraction),
        };
        let hundredths = number(whole) * 100 + cents;
        Ok(Self(if negative { -hundredths } else { hundredths }))
    }

    /// The number of hundredths, as storage keeps it.
    pub fn from_hundredths(hundredths: i64) -> Result<Self, DecimalError> {
        if hundredths.abs() > Self::MAX_HUNDREDTHS {
            return Err(DecimalError::TooLarge);
        }
        Ok(Self(hundredths))
    }

    pub fn hundredths(self) -> i64 {
        self.0
    }

    /// The mean of `values` rounded to `places` decimal places, half away
    /// from zero: 7.25 at one place is 7.3 and -7.25 is -7.3. The sum and
    /// the division are exact, so 7.5, 6, and 8 average 7.2, not a float's
    /// 7.1666. `None` when there are no values.
    pub fn mean(values: impl IntoIterator<Item = Decimal>, places: u8) -> Option<Decimal> {
        let (sum, count) = values.into_iter().fold((0i128, 0i128), |(sum, count), v| {
            (sum + i128::from(v.0), count + 1)
        });
        if count == 0 {
            return None;
        }
        let step = 10i128.pow(u32::from(Self::MAX_PLACES.saturating_sub(places)));
        let divisor = count * step;
        let steps = (2 * sum.abs() + divisor) / (2 * divisor) * sum.signum();
        Some(Self((steps * step) as i64))
    }

    /// The fewest decimal places that write the number exactly: 0 for 8,
    /// 1 for 7.5, 2 for 7.25.
    pub fn places(self) -> u8 {
        match self.0 % 100 {
            0 => 0,
            cents if cents % 10 == 0 => 1,
            _ => 2,
        }
    }
}

/// The shortest exact form: "8", "7.5", "7.25", "-0.5".
impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let whole = self.0.abs() / 100;
        let cents = self.0.abs() % 100;
        match self.places() {
            0 => write!(f, "{sign}{whole}"),
            1 => write!(f, "{sign}{whole}.{}", cents / 10),
            _ => write!(f, "{sign}{whole}.{cents:02}"),
        }
    }
}
