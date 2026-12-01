/// PHP's `(int)` cast of a setting: the leading integer, or 0.
pub fn int(value: Option<&str>) -> i64 {
    let Some(value) = value else {
        return 0;
    };
    let value = value.trim_start();
    let (sign, digits) = match value.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, value.strip_prefix('+').unwrap_or(value)),
    };
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());

    digits[..end].parse::<i64>().map_or(0, |number| sign * number)
}

/// PHP's `$value ?: $default`, which skips null, "" and "0".
pub fn or<'a>(value: Option<&'a str>, default: &'a str) -> &'a str {
    match value {
        Some(value) if !value.is_empty() && value != "0" => value,
        _ => default,
    }
}

pub fn is_on(value: Option<&str>) -> bool {
    int(value) != 0
}
