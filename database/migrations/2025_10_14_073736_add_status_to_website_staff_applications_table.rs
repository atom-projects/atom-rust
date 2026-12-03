use laravel::db::AnyTransaction;

const TABLE: &str = "website_staff_applications";

const COLUMNS: [(&str, &str); 5] = [
    (
        "status",
        "alter table `website_staff_applications` add `status` varchar(20) not null default 'pending' after `content`",
    ),
    (
        "approved_by",
        "alter table `website_staff_applications` add `approved_by` int null after `status`",
    ),
    (
        "approved_at",
        "alter table `website_staff_applications` add `approved_at` timestamp null after `approved_by`",
    ),
    (
        "rejected_by",
        "alter table `website_staff_applications` add `rejected_by` int null after `approved_at`",
    ),
    (
        "rejected_at",
        "alter table `website_staff_applications` add `rejected_at` timestamp null after `rejected_by`",
    ),
];

const FOREIGN_KEYS: [(&str, &str); 2] = [
    (
        "wsa_approved_by_fk",
        "alter table `website_staff_applications` add constraint `wsa_approved_by_fk` foreign key (`approved_by`) references `users` (`id`) on delete set null",
    ),
    (
        "wsa_rejected_by_fk",
        "alter table `website_staff_applications` add constraint `wsa_rejected_by_fk` foreign key (`rejected_by`) references `users` (`id`) on delete set null",
    ),
];

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for (column, sql) in COLUMNS {
        if !tx.schema().has_column(TABLE, column).await? {
            tx.query(sql).statement().await?;
        }
    }

    for (name, sql) in FOREIGN_KEYS {
        let keys = tx.schema().foreign_keys(TABLE).await?;
        if !keys
            .iter()
            .any(|key| key.name.as_deref().is_some_and(|found| found.eq_ignore_ascii_case(name)))
        {
            tx.query(sql).statement().await?;
        }
    }

    Ok(())
}
