use laravel::db::{self, col, seeder, values};

use crate::config::hotel::Site;
use crate::models::Settings;

#[seeder]
pub async fn website_settings() -> laravel::Result<()> {
    let hotel_name: Option<String> = db::table("website_settings")
        .filter(col("key").eq("hotel_name"))
        .value("value")
        .await?;
    let site_name = laravel::config().section::<Site>().name.clone();

    rename_rare_values_icons_path().await?;

    for (key, value, comment) in SETTINGS {
        if db::table("website_settings")
            .filter(col("key").eq(key))
            .exists()
            .await?
        {
            continue;
        }

        let value = match key {
            "start_motto" => format!("I love {} hotel", hotel_name.as_deref().unwrap_or(&site_name)),
            "maintenance_message" => maintenance_message(hotel_name.as_deref().unwrap_or_default()),
            _ => value.to_owned(),
        };
        db::table("website_settings")
            .insert(values! { key: key, value: value, comment: comment })
            .await?;
    }

    let recaptcha: Option<String> = db::table("website_settings")
        .filter(col("key").eq("google_recaptcha_enabled"))
        .value("value")
        .await?;
    if recaptcha.as_deref() == Some("1") {
        db::table("website_settings")
            .filter(col("key").eq("cloudflare_turnstile_enabled"))
            .update(values! { value: "0" })
            .await?;
    }

    Settings::forget().await
}

/// Older installs stored the furniture icon path as `rare_values_icons_path`. Keeps its value unless
/// the new key already exists.
async fn rename_rare_values_icons_path() -> laravel::Result<()> {
    let old_key = || db::table("website_settings").filter(col("key").eq("rare_values_icons_path"));

    if db::table("website_settings")
        .filter(col("key").eq("furniture_icons_path"))
        .exists()
        .await?
    {
        old_key().delete().await?;
    } else {
        old_key().update(values! { key: "furniture_icons_path" }).await?;
    }

    Ok(())
}

/// PHP builds this message before it seeds `hotel_name`, so a fresh install gets it without a name.
fn maintenance_message(hotel_name: &str) -> String {
    format!(
        "We're working very hard on making {hotel_name} the best possible version of itself 💛<br><br> We want to make sure {hotel_name} lives up to the standards you deserve, hence we currently have no ETA for when we can open our doors.<br><br>We promise that once we feel confident that {hotel_name} is ready for launch, we'll let everyone know about it.<br><br>- The {hotel_name} team ⭐"
    )
}

const SETTINGS: [(&str, &str, &str); 58] = [
    ("theme", "dusk", "Specifies the active CMS theme (dusk, atom)"),
    ("hotel_name", "Atom", "Specifies the name of the hotel"),
    (
        "rcon_ip",
        "127.0.0.1",
        "Specifies the RCON IP used for the CMS to perform RCON commands",
    ),
    (
        "rcon_port",
        "3001",
        "Specifies the RCON port used for the CMS to perform RCON commands",
    ),
    (
        "start_motto",
        "I love Atom CMS hotel",
        "Specifies the start motto the user gets assigned upon registration",
    ),
    (
        "start_credits",
        "5000",
        "Specifies the amount of credits a user receives upon registration",
    ),
    (
        "start_duckets",
        "5000",
        "Specifies the amount of duckets a user receives upon registration",
    ),
    (
        "start_diamonds",
        "100",
        "Specifies the amount of diamonds a user receives upon registration",
    ),
    (
        "start_points",
        "0",
        "Specifies the amount of points a user receives upon registration",
    ),
    (
        "avatar_imager",
        "https://www.habbo.com/habbo-imaging/avatarimage?figure=",
        "The base url for the imager used to render avatars on the CMS",
    ),
    (
        "start_look",
        "fa-201407-1324.hr-828-1035.ch-3001-1261-1408.sh-3068-92-1408.cp-9032-1308.lg-270-1281.hd-209-3",
        "Sets the starting outfit for any new user registering",
    ),
    (
        "referrals_needed",
        "5",
        "Specifies the amount of referrals needed before being able to claim the referral reward",
    ),
    (
        "referral_reward_amount",
        "30",
        "Specifies the reward amount when a user claims a reward",
    ),
    (
        "referral_reward_currency_type",
        "diamonds",
        "Specify what type of currency that are given upon referral reward claim (credits, duckets, diamonds, points)",
    ),
    (
        "point_currency_number",
        "101",
        "Determines what number the points currency type is",
    ),
    (
        "discord_invitation_link",
        "https://discord.gg/rX3aShUHdg",
        "The link used to invite people to your Discord server",
    ),
    (
        "discord_widget_id",
        "1008150166521524264",
        "The Discord widget ID you want to show on the CMS",
    ),
    (
        "min_staff_rank",
        "4",
        "The minimum rank before being considered a staff member",
    ),
    (
        "min_rank_to_see_hidden_staff",
        "6",
        "The minimum rank to enable seeing hidden staff ranks & members",
    ),
    (
        "badges_path",
        "/client/flash/c_images/album1584",
        "The path to the badges folder, for the frontend",
    ),
    (
        "badge_path_filesystem",
        "/var/www/gamedata/c_images/album1584",
        "The path to the badges folder, for the backend",
    ),
    (
        "group_badge_path",
        "/client/flash/c_images/Badgeparts/generated",
        "The path that contains all the generated group badges",
    ),
    (
        "ads_path_filesystem",
        "/var/www/gamedata/custom",
        "The path for loading ADS from disk - for the Backend",
    ),
    (
        "ads_picture_path",
        "/gamedata/custom",
        "The path for loading ADS from the CMS - for the Frontend",
    ),
    (
        "nitro_external_texts_file",
        "/var/www/gamedata/config/ExternalTexts.json",
        "The path for loading ExternalTexts",
    ),
    (
        "flash_external_texts_file",
        "",
        "The path to the flash client external_flash_texts file, used by the badge page (leave empty when not serving the flash client)",
    ),
    (
        "maintenance_enabled",
        "0",
        "Determines whether maintenance is enabled or not",
    ),
    (
        "min_maintenance_login_rank",
        "5",
        "The minimum rank required to login to the hotel during maintenance",
    ),
    (
        "maintenance_message",
        "We're working very hard on making  the best possible version of itself 💛<br><br> We want to make sure  lives up to the standards you deserve, hence we currently have no ETA for when we can open our doors.<br><br>We promise that once we feel confident that  is ready for launch, we'll let everyone know about it.<br><br>- The  team ⭐",
        "The maintenance message displayed to users while maintenance is activated",
    ),
    (
        "username_regex",
        "/^[a-zA-Z0-9_.-]+$/u",
        "The regex used to validate username input fields",
    ),
    (
        "min_housekeeping_rank",
        "6",
        "The minimum rank required to see the housekeeping button",
    ),
    ("housekeeping_url", "/housekeeping", "The url to the housekeeping page"),
    (
        "max_accounts_per_ip",
        "2",
        "The maximum allowed accounts registered per IP address",
    ),
    (
        "google_recaptcha_enabled",
        "0",
        "Toggles whether google recaptcha is enabled or not - Do not enable if turnstile is enabled",
    ),
    (
        "cloudflare_turnstile_enabled",
        "0",
        "Determines whether cloudflare turnstile is enabled or not - Do not enable if google recaptche is enabled",
    ),
    (
        "vpn_block_enabled",
        "0",
        "Toggles whether the VPN blocker is enabled or not",
    ),
    (
        "ipdata_api_key",
        "ADD-API-KEY-HERE",
        "The API key needed from ipdata.co to block VPNs (Only necessary if vpn block is enabled)",
    ),
    (
        "cms_logo",
        "/assets/images/kasja_atomlogo.png",
        "Default logo for the cms",
    ),
    (
        "cms_header",
        "/assets/images/kasja_mepage_header.png",
        "Default header for the me page",
    ),
    (
        "cms_me_backdrop",
        "/assets/images/kasja_mepage_image.png",
        "Default backdrop header for the me page",
    ),
    (
        "room_thumbnail_path",
        "/client/flash/c_images/rooms",
        "Path to room thumbnails",
    ),
    (
        "hotel_home_room",
        "0",
        "The homeroom every new users will be assigned to, leave as 0 if you do not wish to assign any home room",
    ),
    (
        "cms_color_mode",
        "light",
        "Determines the color mode of the CMS (light = normal, dark = dark mode)",
    ),
    (
        "force_staff_2fa",
        "0",
        "If set to 1 every staff will be forced to apply 2FA before being able to visit any other page",
    ),
    (
        "website_wordfilter_enabled",
        "1",
        "Determines whether the wordfilter on the CMS will be enabled or not",
    ),
    (
        "requires_beta_code",
        "0",
        "Determines whether users need a beta code to register or not (0 for no & 1 for yes)",
    ),
    (
        "disable_registration",
        "0",
        "Determines whether registration is enabled or not (0 for no & 1 for yes)",
    ),
    (
        "give_hc_on_register",
        "0",
        "Determines whether the registered user will receive HC upon registration",
    ),
    (
        "hc_on_register_duration",
        "315569260",
        "Specifies the amount of time a user receives their HC subscription for (The default amount is 10 years)",
    ),
    (
        "max_comment_per_article",
        "2",
        "Specifies the amount of times a user can comment per article",
    ),
    (
        "furniture_icons_path",
        "/client/flash/dcr/hof_furni/icons",
        "The path used to display furniture icons - eg. on rare values",
    ),
    (
        "nitro_path",
        "/client/nitro/nitro-react/dist",
        "The path in which your index.html for nitro is located",
    ),
    (
        "enable_client_buttons",
        "0",
        "Shows the home, reload, fullscreen and online count buttons in the client (0 = off, 1 = on)",
    ),
    (
        "vote_site",
        "findretros",
        "The vote site players must vote on before they enter the hotel (findretros or habboretros)",
    ),
    (
        "enable_discord_webhook",
        "0",
        "Specify whether Discord webhooks will be sent or not (0 for disabled, 1 for enabled)",
    ),
    (
        "discord_webhook_url",
        "",
        "The URL provided by discord to send a webhook request",
    ),
    (
        "max_guestbook_posts_per_profile",
        "3",
        "The amount of guestbook posts a user can post on each user profile",
    ),
    (
        "tinymce_api_key",
        "API-KEY-HERE",
        "The API key necessary in order to use TinyMCE",
    ),
];
