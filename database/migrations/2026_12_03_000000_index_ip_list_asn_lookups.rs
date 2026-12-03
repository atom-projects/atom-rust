use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_index("website_ip_blacklist", "website_ip_blacklist_asn_blacklist_asn_index").await? {
        tx.query("alter table `website_ip_blacklist` add index `website_ip_blacklist_asn_blacklist_asn_index`(`asn`, `blacklist_asn`)")
            .statement()
            .await?;
    }
    if !tx.schema().has_index("website_ip_whitelist", "website_ip_whitelist_asn_whitelist_asn_index").await? {
        tx.query("alter table `website_ip_whitelist` add index `website_ip_whitelist_asn_whitelist_asn_index`(`asn`, `whitelist_asn`)")
            .statement()
            .await?;
    }

    Ok(())
}
