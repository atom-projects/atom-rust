use crate::config::paypal::Paypal;

const PAYPAL_CURRENCIES: [(&str, u32); 25] = [
    ("AUD", 2),
    ("BRL", 2),
    ("CAD", 2),
    ("CHF", 2),
    ("CNY", 2),
    ("CZK", 2),
    ("DKK", 2),
    ("EUR", 2),
    ("GBP", 2),
    ("HKD", 2),
    ("HUF", 2),
    ("ILS", 2),
    ("JPY", 0),
    ("MXN", 2),
    ("MYR", 2),
    ("NOK", 2),
    ("NZD", 2),
    ("PHP", 2),
    ("PLN", 2),
    ("SEK", 2),
    ("SGD", 2),
    ("THB", 2),
    ("TWD", 2),
    ("USD", 2),
    ("ZAR", 2),
];

#[derive(Debug, thiserror::Error)]
#[error("`{0}` is not a supported storefront currency")]
pub struct UnknownCurrency(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Currency {
    code: &'static str,
    digits: u32,
}

impl Currency {
    pub fn of(code: &str) -> Result<Self, UnknownCurrency> {
        let code = code.trim().to_uppercase();

        PAYPAL_CURRENCIES
            .iter()
            .find(|(known, _)| *known == code)
            .map(|&(code, digits)| Self { code, digits })
            .ok_or(UnknownCurrency(code))
    }

    pub fn storefront() -> Result<Self, UnknownCurrency> {
        Self::of(&laravel::config().section::<Paypal>().currency)
    }

    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn minor_from_major(&self, major: i64) -> Option<i64> {
        major.checked_mul(10_i64.pow(self.digits))
    }

    /// Parses a decimal such as "10.00" into minor units, refusing values that would need rounding.
    pub fn minor_from_decimal(&self, value: &str) -> Option<i64> {
        let (negative, unsigned) = match value.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, value),
        };
        let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));

        if whole.is_empty() || !whole.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        if !fraction.bytes().all(|byte| byte.is_ascii_digit()) || (unsigned.contains('.') && fraction.is_empty()) {
            return None;
        }

        let fraction = fraction.trim_end_matches('0');
        let digits = usize::try_from(self.digits).ok()?;
        if fraction.len() > digits {
            return None;
        }

        let whole: i64 = whole.parse().ok()?;
        let fraction: i64 = format!("{fraction:0<digits$}").parse().unwrap_or(0);
        let minor = self.minor_from_major(whole)?.checked_add(fraction)?;

        Some(if negative { -minor } else { minor })
    }

    pub fn decimal(&self, minor: i64) -> String {
        let digits = usize::try_from(self.digits).unwrap_or_default();
        let sign = if minor < 0 { "-" } else { "" };
        let unsigned = minor.unsigned_abs();

        if digits == 0 {
            return format!("{sign}{unsigned}");
        }

        let scale = 10_u64.pow(self.digits);

        format!("{sign}{}.{:0digits$}", unsigned / scale, unsigned % scale)
    }

    pub fn format(&self, minor: i64) -> String {
        format!("{} {}", self.code, self.decimal(minor))
    }
}
