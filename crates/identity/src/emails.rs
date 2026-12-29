#[derive(Clone, PartialEq, Eq)]
pub struct Email {
    pub to: String,
    pub subject: &'static str,
    pub html: String,
}

struct Template {
    subject: &'static str,
    path: &'static str,
    color: &'static str,
    title: &'static str,
    introduction: &'static str,
    button: &'static str,
    footers: &'static [&'static str],
}

const VERIFICATION: Template = Template {
    subject: "Verify your ToDue email address",
    path: "/verify-email",
    color: "#2563eb",
    title: "Welcome to ToDue!",
    introduction: "Thanks for signing up. Please verify your email address to get started.",
    button: "Verify Email Address",
    footers: &["This link will expire in 24 hours."],
};

const RESET: Template = Template {
    subject: "Reset your ToDue password",
    path: "/reset-password",
    color: "#dc2626",
    title: "Reset Your Password",
    introduction: "We received a request to reset your password. \
        Click the button below to create a new password.",
    button: "Reset Password",
    footers: &[
        "This link will expire in 1 hour.",
        "If you didn't request this, you can safely ignore this email.",
    ],
};

const PAGE: &str = r#"<!DOCTYPE html>
<html>
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
</head>
<body style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto,
 'Helvetica Neue', Arial, sans-serif; line-height: 1.6; color: #333; max-width: 600px;
 margin: 0 auto; padding: 20px;">
<div style="background-color: #f8f9fa; border-radius: 8px; padding: 30px; margin: 20px 0;">
<h1 style="color: {color}; margin-top: 0;">{title}</h1>
<p style="font-size: 16px; margin: 20px 0;">{introduction}</p>
<div style="text-align: center; margin: 30px 0;">
<a href="{link}" style="background-color: {color}; color: white; padding: 12px 30px;
 text-decoration: none; border-radius: 6px; display: inline-block;
 font-weight: 600;">{button}</a>
</div>
<p style="font-size: 14px; color: #666; margin-top: 30px;">Or copy and paste this link into
 your browser:</p>
<p style="font-size: 12px; color: #666; word-break: break-all; background-color: #fff;
 padding: 10px; border-radius: 4px;">{link}</p>
{footers}
</div>
</body>
</html>
"#;

const FOOTER: &str = r#"<p style="font-size: 12px; color: #999;">{footer}</p>"#;

fn render_pure(template: &Template, application_url: &str, to: String, token: &str) -> Email {
    assert!(!token.is_empty());
    let link = format!("{application_url}{}?token={token}", template.path);
    let footers = template
        .footers
        .iter()
        .map(|footer| FOOTER.replace("{footer}", footer));
    let html = PAGE
        .replace("{color}", template.color)
        .replace("{title}", template.title)
        .replace("{introduction}", template.introduction)
        .replace("{button}", template.button)
        .replace("{footers}", &footers.collect::<Vec<String>>().join("\n"))
        .replace("{link}", &link);
    assert!(html.contains(&link));
    Email {
        to,
        subject: template.subject,
        html,
    }
}

pub fn verification_email_pure(application_url: &str, to: String, token: &str) -> Email {
    render_pure(&VERIFICATION, application_url, to, token)
}

pub fn reset_email_pure(application_url: &str, to: String, token: &str) -> Email {
    render_pure(&RESET, application_url, to, token)
}
