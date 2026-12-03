use laravel::db::{self, Values, seeder, values};

use crate::config::hotel::Site;

struct Category {
    name: &'static str,
    content: &'static str,
    image_url: Option<&'static str>,
    button_text: &'static str,
    button_url: Option<&'static str>,
    position: i32,
    small_box: bool,
}

#[seeder]
pub async fn website_rule_categories() -> laravel::Result<()> {
    let now = super::now();
    let rows: Vec<Values> = RULE_CATEGORIES
        .iter()
        .map(|(name, description)| {
            values! {
                badge: "hotel-icon",
                created_at: now.as_str(),
                description: *description,
                name: *name,
                updated_at: now.as_str(),
            }
        })
        .collect();
    db::table("website_rule_categories")
        .upsert(
            rows,
            ["name"],
            ["name", "description", "badge", "created_at", "updated_at"],
        )
        .await?;

    Ok(())
}

/// Adds the rules only to a hotel without rules, in the first three rule categories.
#[seeder]
pub async fn website_rules() -> laravel::Result<()> {
    if db::table("website_rules").exists().await? {
        return Ok(());
    }

    let categories: Vec<u64> = db::table("website_rule_categories")
        .order_by("id")
        .limit(3)
        .pluck("id")
        .await?;
    if categories.len() < RULE_CATEGORIES.len() {
        return Err(laravel::Error::msg("The rules need the three default rule categories."));
    }

    let now = super::now();
    let rows: Vec<Values> = RULES
        .iter()
        .map(|(category, paragraph, rule)| {
            values! {
                category_id: categories[*category],
                created_at: now.as_str(),
                paragraph: *paragraph,
                rule: *rule,
                updated_at: now.as_str(),
            }
        })
        .collect();
    db::table("website_rules").insert(rows).await?;

    Ok(())
}

#[seeder]
pub async fn website_help_center_categories() -> laravel::Result<()> {
    let site_name = laravel::config().section::<Site>().name.clone();
    let escaped_site_name = super::escape(&site_name);

    for category in &HELP_CENTER_CATEGORIES {
        let name = category.name.replace("{site}", &site_name);
        let mut values = Values::new()
            .set("name", name.as_str())
            .set("content", category.content.replace("{site}", &escaped_site_name));
        if let Some(image_url) = category.image_url {
            values = values.set("image_url", image_url);
        }
        values = values.set("button_text", category.button_text.replace("{site}", &site_name));
        if let Some(button_url) = category.button_url {
            values = values.set("button_url", button_url);
        }
        values = values.set("position", category.position);
        if category.small_box {
            values = values.set("small_box", true);
        }

        db::table("website_help_center_categories")
            .update_or_insert(values! { name: name.as_str() }, values)
            .await?;
    }

    Ok(())
}

const RULE_CATEGORIES: [(&str, &str); 3] = [
    ("General Rules", "The general rules of the hotel"),
    ("Account Rules", "The general account rules on Habbo"),
    ("Hotel", "Hotel rules & guidelines"),
];

const RULES: [(usize, &str, &str); 25] = [
    (
        0,
        "1.1",
        "Do not abuse the Call for Help (CFH) system; it should be used during emergency purposes only.",
    ),
    (
        0,
        "1.2",
        "Do not advertise other Habbo Retros; hotel links or purposely mentioning the name of another hotel with the intentions of advertising is not permitted.",
    ),
    (
        0,
        "1.3",
        "Do not attempt to or scam credits or furniture from other users through betting, gaming, or trading.",
    ),
    (
        0,
        "1.4",
        "Do not bully, harass, or abuse other users; avoid violent or aggressive behavior.",
    ),
    (
        0,
        "1.5",
        "Do not disclose any personal information of another user (e.g., address, IP Address, phone number, school, private images etc.) without their consent.",
    ),
    (
        0,
        "1.6",
        "Do not excessively repeat identical or similar statements (spamming).",
    ),
    (
        0,
        "1.7",
        "Users are to not participate in any sexual, inappropriate, or generally objective acts towards other users without their prior consent.",
    ),
    (0, "1.8", "Do not make rooms with inappropriate or abusive names."),
    (
        0,
        "1.9",
        "Do not attempt to or successfully harm a user’s home internet connection.",
    ),
    (
        0,
        "1.10",
        "Do not disrupt events with explicit language or negative behavior.",
    ),
    (
        1,
        "2.1",
        "Do not attempt to or give away, buy, sell, or trade your Habbo account and/or items for virtual items from another game, accounts from another game, cash, or vice versa without permission from an Administrator. This includes giving away, buying, selling or trading furniture/currency for Habbo furniture/currency or vice versa. ",
    ),
    (
        1,
        "2.2",
        "Do not create a username with an offensive name that is insulting, racist, harassing, or generally objectionable.",
    ),
    (1, "2.3", "Do not evade an IP Address ban."),
    (1, "2.4", "Do not share your account with other users."),
    (
        1,
        "2.5",
        "Do not threaten to, attempt to, or hack other users accounts.",
    ),
    (
        1,
        "2.6",
        "Do not create multiple accounts for the purpose of taking an advantage over gaining more in-game currency and/or rares of any kind.",
    ),
    (
        1,
        "2.7",
        "Do not re-appeal your ban unless stated otherwise. This means if you re-appeal in 2 days after your first appeal was denied and you were told to re-appeal in 2-3 weeks, you will be banned from the forum as well as the hotel.",
    ),
    (
        1,
        "2.8",
        "Accounts are limited to 2 per person. This means, only 1 Alt acc is acceptable. Anything more than this, will result in a full account wipe including credits, and rares.",
    ),
    (
        2,
        "3.1",
        "Do not attempt to or exploit errors of Habbo; report it to the Administration immediately.",
    ),
    (
        2,
        "3.2",
        "Do not attempt to or refund your VIP Membership or donation to Habbo at any given time; all payments are final.",
    ),
    (
        2,
        "3.3",
        "Do not intentionally give wrong or misleading information to staff members in reports about rule violations, complaints, bug reports, or support requests.",
    ),
    (
        2,
        "3.4",
        "Do not make false statements against Habbo or any other part of its services.",
    ),
    (
        2,
        "3.5",
        "Do not pretend to be a representative of Habbo. This includes mimicing, acting like them, and or claim to have staff powers.",
    ),
    (
        2,
        "3.6",
        "Do not threaten to, attempt to, or use any scripts or third party software to enter, disrupt, or modify Habbo.",
    ),
    (
        2,
        "3.7",
        "Non-harmful auto-typing, auto-clicking and other programs can only be used if you are the room owner or with permission from the room owner.",
    ),
];

const HELP_CENTER_CATEGORIES: [Category; 6] = [
    Category {
        name: "{site} Way",
        content: "Welcome to the {site} Hotel, where fun and excitement are always around the corner! 🎉 To ensure that everyone has the best experience possible, we've created The {site} Way - our special set of rules that keeps our community safe and friendly. 🌈<br><br>It's important to know that these rules and regulations can change without notice. As a member of our awesome {site} community, you agree to follow these terms and conditions. 😊 If you don't, there may be sanctions applied to your account.<br><br>But don't worry! If you have any questions or concerns about The {site} Way, our friendly Hotel Staff are always here to help. 💬 Now, go ahead and click the button below to read The {site} Way and join us in creating a fantastic environment for all! 🚀",
        image_url: Some("safety_tips_1.png"),
        button_text: "{site} Way",
        button_url: Some("/help-center/rules"),
        position: 1,
        small_box: false,
    },
    Category {
        name: "Ban Appeals",
        content: "If you think you've been unfairly banned from our super cool hotel, no worries - we're here to help! 🌟 All you need to do is submit a ticket 🎟️ and let us know what happened.<br><br>We'll check it out and give you a fair chance to return to the awesome world of {site}! 🕺💃 So go ahead, share your side of the story, and let's get you back in on the fun! 😄",
        image_url: Some("safety_tips_5.png"),
        button_text: "Submit a ban appeal",
        button_url: Some("/help-center/tickets/create"),
        position: 2,
        small_box: false,
    },
    Category {
        name: "VPN Unblock",
        content: "We know that sometimes you might need to use a VPN or proxy connection while visiting our fantastic hotel! 🏨 But since we want to keep our community safe and free from toxicity, we block these connections by default. 🛡️<br><br>However, we understand that there are exceptions, and we're here to help! 🌟 If you find yourself in one of these situations, you can request VPN unblocking:<br><br><strong>1.</strong> You're not using a VPN but still got flagged somehow. 🚩<br><strong>2.</strong> You're at school or university and need a VPN to access {site}. 🏫<br><strong>3.</strong> You're on public connections that might be flagged as a VPN. 📱<br><br>Please note that if using a VPN is optional for you, we usually deny the request. This is just to make sure we maintain a positive and friendly environment for all our users! 😄<br><br>To request VPN unblocking, simply submit a ticket with an explanation of your situation, and we'll do our best to help you out! Together, let's keep the {site} Hotel experience amazing for everyone! 🎉",
        image_url: Some("safety_tips_2.png"),
        button_text: "Submit Unblock request",
        button_url: Some("/help-center/tickets/create"),
        position: 3,
        small_box: false,
    },
    Category {
        name: "Scam Reports",
        content: "Hey {site} buddies! 🎉 We know that sometimes, unfortunately, users might try to scam others out of their coins, diamonds, or furniture. 😢 But don't worry, we've got your back! We don't tolerate this kind of behavior, and we're here to help you report it. 🌟<br><br>Have you been scammed? 😨<br><br>If so, we're here to assist! Just follow the template below and include it in a ticket under the 'Scam Reports' option:<br><br><strong>1.</strong> Scammed by:<br><strong>2.</strong> Date of Scam:<br><strong>3.</strong> Items Scammed:<br><strong>4.</strong> Evidence (if available):<br><br>Remember, it's important to be honest and true to yourself! 🌈 Nobody likes a trickster, and stealing won't make you rich - it makes you a criminal. 😔 By reporting scams, we can work together to keep the {site} Hotel a fun, safe, and amazing place for everyone! 🎊",
        image_url: Some("safety_tips_7.png"),
        button_text: "Submit scam report",
        button_url: None,
        position: 4,
        small_box: false,
    },
    Category {
        name: "Room Ads",
        content: "Hey there, {site} friends! 🌟 Did you know that you can make your room even cooler by displaying images in it? 😮 That's right! With room background furniture, you can embed images directly into your room on the hotel! 🖼️<br><br>However, by default, you won't have the furniture access or permission to do this. But no worries, you can apply for it! 🎉 All you need to do is submit a ticket and let us know why you'd like to have these awesome room ad rights. 📝<br><br>Once you've got the permission, you'll be able to customize your room and make it truly one-of-a-kind! 🌈 So go ahead and tell us why you need those rights, and let's take your room to the next level together! 🚀",
        image_url: None,
        button_text: "Submit a ticket",
        button_url: Some("/help-center/tickets/create"),
        position: 1,
        small_box: true,
    },
    Category {
        name: "Something else?",
        content: "We know that sometimes you might have questions, concerns, or just need a little help that doesn't fit into any specific category. No worries, we've got you covered! 🌟<br><br>For anything else that you need assistance with, simply select the 'Other' option when submitting a ticket. 📝<br><br>Our friendly and helpful Hotel Staff will be more than happy to get in touch and provide the support you need. 🤗 So go ahead, reach out to us for any reason, big or small, and let's make your {site} experience the best it can be! 🚀",
        image_url: None,
        button_text: "Submit a ticket",
        button_url: Some("/help-center/tickets/create"),
        position: 2,
        small_box: true,
    },
];
