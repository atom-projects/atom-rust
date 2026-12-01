use laravel::crypt;

pub fn encrypt(value: &str) -> laravel::Result<String> {
    crypt::encrypt_string(&format!("s:{}:\"{value}\";", value.len()))
}

pub fn decrypt(payload: &str) -> laravel::Result<String> {
    let serialized = crypt::decrypt_string(payload)?;

    unserialize(&serialized)
        .map(str::to_owned)
        .ok_or_else(|| laravel::Error::msg("The encrypted value is not a PHP string."))
}

fn unserialize(serialized: &str) -> Option<&str> {
    let (length, rest) = serialized.strip_prefix("s:")?.split_once(":\"")?;
    let value = rest.strip_suffix("\";")?;

    (length.parse() == Ok(value.len())).then_some(value)
}
