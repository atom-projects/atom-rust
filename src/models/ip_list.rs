use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "website_ip_blacklist")]
pub struct IpBlacklist {
    pub id: u64,
    pub ip_address: String,
    pub asn: Option<String>,
    #[default]
    pub blacklist_asn: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[model(table = "website_ip_whitelist")]
pub struct IpWhitelist {
    pub id: u64,
    pub ip_address: String,
    pub asn: Option<String>,
    #[default]
    pub whitelist_asn: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
