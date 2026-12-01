use crate::config::hotel::Localization;

pub fn preferred(accept_language: Option<&str>, localization: &Localization) -> String {
    let mut locales = vec![localization.fallback.as_str()];
    locales.extend(
        localization
            .available
            .iter()
            .map(String::as_str)
            .filter(|locale| *locale != localization.fallback),
    );

    requested_languages(accept_language.unwrap_or_default())
        .iter()
        .flat_map(|language| combinations(language))
        .find_map(|combination| locales.iter().find(|locale| locale.starts_with(&combination)))
        .unwrap_or(&locales[0])
        .to_string()
}

fn requested_languages(header: &str) -> Vec<String> {
    let mut languages: Vec<(f32, &str)> = header
        .split(',')
        .filter_map(|item| {
            let mut parts = item.split(';').map(str::trim);
            let language = parts.next().filter(|language| !language.is_empty())?;
            let quality = parts
                .find_map(|part| part.strip_prefix("q="))
                .and_then(|quality| quality.parse().ok())
                .unwrap_or(1.0);

            Some((quality, language))
        })
        .collect();

    languages.sort_by(|a, b| b.0.total_cmp(&a.0));
    languages.into_iter().map(|(_, language)| language.to_owned()).collect()
}

fn combinations(language: &str) -> Vec<String> {
    let mut subtags = language.split(['-', '_']);
    let primary = subtags.next().unwrap_or_default().to_lowercase();

    match subtags.next() {
        Some(region) => vec![format!("{primary}_{}", region.to_uppercase()), primary],
        None => vec![primary],
    }
}
