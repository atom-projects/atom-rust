use std::fmt::Write as _;

use laravel::db::AnyTransaction;
use serde_json::Value;

const CHANGE_KEYS: [&str; 2] = ["attributes", "old"];

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_column("activity_log", "attribute_changes").await? {
        tx.query("alter table `activity_log` add `attribute_changes` json null after `causer_id`")
            .statement()
            .await?;
    }

    move_attribute_changes(tx).await?;

    if tx.schema().has_column("activity_log", "batch_uuid").await? {
        tx.query("alter table `activity_log` drop `batch_uuid`")
            .statement()
            .await?;
    }

    Ok(())
}

async fn move_attribute_changes(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let mut last_id = 0_i64;

    loop {
        let rows = tx
            .query("select `id`, `properties` from `activity_log` where ((json_extract(`properties`, '$.\"attributes\"') is not null AND json_type(json_extract(`properties`, '$.\"attributes\"')) != json_type('null')) or (json_extract(`properties`, '$.\"old\"') is not null AND json_type(json_extract(`properties`, '$.\"old\"')) != json_type('null'))) and `id` > ? order by `id` asc limit 1000")
            .bind(last_id)
            .select()
            .await?;

        for row in &rows {
            let id: i64 = row.try_get("id")?;
            let properties: Option<String> = row.try_get("properties")?;
            last_id = id;

            let Ok(Value::Object(properties)) =
                serde_json::from_str::<Value>(properties.as_deref().unwrap_or_default())
            else {
                continue;
            };
            let (changes, remaining): (Vec<_>, Vec<_>) = properties
                .iter()
                .partition(|(key, _)| CHANGE_KEYS.contains(&key.as_str()));
            let changes = php_json_array(&changes)?;
            let remaining = php_json_array(&remaining)?;

            tx.query("update `activity_log` set `attribute_changes` = ?, `properties` = ? where `id` = ?")
                .bind(changes)
                .bind(remaining)
                .bind(id)
                .update()
                .await?;
        }

        if rows.len() < 1000 {
            return Ok(());
        }
    }
}

/// Encodes the entries the way PHP's `json_encode` encodes an array decoded from JSON, or None when it is empty.
fn php_json_array(entries: &[(&String, &Value)]) -> laravel::Result<Option<String>> {
    if entries.is_empty() {
        return Ok(None);
    }

    let mut json = String::new();
    write_entries(&mut json, entries.iter().map(|(key, value)| (key.as_str(), *value)))?;

    Ok(Some(json))
}

fn write_value(json: &mut String, value: &Value) -> laravel::Result<()> {
    match value {
        Value::Null => json.push_str("null"),
        Value::Bool(value) => json.push_str(if *value { "true" } else { "false" }),
        Value::Number(number) => write_number(json, &number.to_string())?,
        Value::String(text) => write_string(json, text),
        Value::Array(items) => {
            json.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    json.push(',');
                }
                write_value(json, item)?;
            }
            json.push(']');
        }
        Value::Object(map) => write_entries(json, map.iter().map(|(key, value)| (key.as_str(), value)))?,
    }

    Ok(())
}

/// PHP arrays turn integer-like keys into integers, and an array keyed 0, 1, 2... encodes as a list.
fn write_entries<'a>(
    json: &mut String,
    entries: impl Iterator<Item = (&'a str, &'a Value)> + Clone,
) -> laravel::Result<()> {
    let is_list = entries
        .clone()
        .enumerate()
        .all(|(index, (key, _))| php_int_key(key) == Some(index as i64));

    json.push(if is_list { '[' } else { '{' });
    for (index, (key, value)) in entries.enumerate() {
        if index > 0 {
            json.push(',');
        }
        if !is_list {
            write_string(json, key);
            json.push(':');
        }
        write_value(json, value)?;
    }
    json.push(if is_list { ']' } else { '}' });

    Ok(())
}

fn php_int_key(key: &str) -> Option<i64> {
    let digits = key.strip_prefix('-').unwrap_or(key);
    let canonical = !digits.is_empty()
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'));

    if canonical && key != "-0" {
        key.parse().ok()
    } else {
        None
    }
}

fn write_number(json: &mut String, text: &str) -> laravel::Result<()> {
    if !text.contains(['.', 'e', 'E'])
        && let Ok(integer) = text.parse::<i64>()
    {
        let _ = write!(json, "{integer}");
        return Ok(());
    }

    let value: f64 = text
        .parse()
        .map_err(|_| laravel::Error::msg(format!("{text} is not a number.")))?;
    if !value.is_finite() {
        return Err(laravel::Error::msg(format!("{text} is too large for a PHP float.")));
    }

    let scientific = format!("{:e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let digits = mantissa.replace('.', "");
    let exponent: i64 = exponent.parse().unwrap_or(0);
    let point = exponent + 1;

    if value.is_sign_negative() {
        json.push('-');
    }

    if !(-3..=17).contains(&point) {
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() { "0" } else { rest };
        let sign = if exponent < 0 { '-' } else { '+' };
        let _ = write!(json, "{first}.{rest}e{sign}{}", exponent.unsigned_abs());
    } else if point <= 0 {
        let _ = write!(json, "0.{}{digits}", "0".repeat(point.unsigned_abs() as usize));
    } else {
        let point = point as usize;
        if digits.len() <= point {
            let _ = write!(json, "{digits}{}", "0".repeat(point - digits.len()));
        } else {
            let _ = write!(json, "{}.{}", &digits[..point], &digits[point..]);
        }
    }

    Ok(())
}

fn write_string(json: &mut String, text: &str) {
    json.push('"');
    for character in text.chars() {
        match character {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            '/' => json.push_str("\\/"),
            '\u{8}' => json.push_str("\\b"),
            '\u{c}' => json.push_str("\\f"),
            '\n' => json.push_str("\\n"),
            '\r' => json.push_str("\\r"),
            '\t' => json.push_str("\\t"),
            character if character < ' ' || !character.is_ascii() => {
                let mut units = [0_u16; 2];
                for unit in character.encode_utf16(&mut units) {
                    let _ = write!(json, "\\u{unit:04x}");
                }
            }
            character => json.push(character),
        }
    }
    json.push('"');
}
