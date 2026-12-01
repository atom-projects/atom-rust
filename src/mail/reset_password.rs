use laravel::mail::{Mailable, Message};

pub struct ResetPassword {
    pub token: String,
    pub url: String,
}

impl Mailable for ResetPassword {
    fn build(&self) -> laravel::Result<Message> {
        let url = escape_html(&self.url);

        Ok(Message::new()
            .subject("Reset Password")
            .html(format!(
                "<!doctype html>\n<html lang=\"en\"><body>\n<p>You requested a password reset.</p>\n<p><a href=\"{url}\">Reset your password</a></p>\n<p>If you did not request this, you can ignore this email.</p>\n</body></html>\n"
            ))
            .text(format!(
                "You requested a password reset.\n\nReset your password: {}\n\nIf you did not request this, you can ignore this email.\n",
                self.url
            )))
    }
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
