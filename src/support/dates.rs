use laravel::time::Timestamp;

pub fn iso8601(timestamp: Timestamp) -> String {
    timestamp.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}
