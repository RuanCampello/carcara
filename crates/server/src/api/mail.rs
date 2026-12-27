use reqwest::{Client, header::CONTENT_TYPE};
use serde_json::json;
use std::time::Duration;

/// sends e-mails through brevo
pub struct Mailer {
    pub endpoint: String,
    pub key: String,
    /// an address that brevo has verified
    pub sender: String,
    /// where people reach this server, such as `https://carcara.example.com`
    pub public_url: String,
}

/// never has what someone typed, as anyone can have one sent to an address that is not theirs
#[derive(Debug, Clone, Copy)]
pub enum Message<'t> {
    Reset { token: &'t str },
    Confirm { token: &'t str },
    PasswordChanged,
    EmailChanged,
}

const TIMEOUT: Duration = Duration::from_secs(10);

impl Mailer {
    pub fn new(key: String, sender: String, public_url: String) -> Self {
        let endpoint = "https://api.brevo.com/v3/smtp/email".to_owned();

        Self { endpoint, key, sender, public_url }
    }

    pub async fn send(&self, to: &str, message: Message<'_>) -> reqwest::Result<()> {
        let body = json!({
            "sender": { "name": "Carcará", "email": self.sender },
            "to": [{ "email": to }],
            "subject": message.subject(),
            "htmlContent": self.page(message),
        });

        Client::builder()
            .timeout(TIMEOUT)
            .build()?
            .post(&self.endpoint)
            .header("api-key", &self.key)
            .header(CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send()
            .await?
            .error_for_status()?;

        Ok(())
    }

    /// for what already happened, and stays so even when nobody can be told
    pub async fn notify(&self, to: &str, message: Message<'_>) {
        if let Err(error) = self.send(to, message).await {
            eprintln!("e-mail: {error}");
        }
    }

    fn page(&self, message: Message<'_>) -> String {
        let site = self.public_url.trim_end_matches('/');
        // what follows the # never reaches a server, nor its logs
        let (text, button, address) = match message {
            Message::Reset { token } => (
                "O link vale por uma hora. Se não foi você que pediu, ignore este e-mail.",
                "Criar nova senha",
                format!("{site}/reset#{token}"),
            ),
            Message::Confirm { token } => (
                "O link vale por uma hora. Se não foi você que pediu, ignore este e-mail.",
                "Confirmar e-mail",
                format!("{site}/confirm#{token}"),
            ),
            Message::PasswordChanged => (
                "Se não foi você, crie outra agora em “Esqueci minha senha”.",
                "Abrir o Carcará",
                format!("{site}/login"),
            ),
            Message::EmailChanged => (
                "Este endereço não entra mais na sua conta. Se não foi você, fale com quem cuida deste servidor.",
                "Abrir o Carcará",
                format!("{site}/login"),
            ),
        };
        let subject = message.subject();

        format!(
            r#"<!doctype html><html lang="pt-BR"><body style="margin:0;padding:32px 16px;background:#f4f2f8;font-family:Helvetica,Arial,sans-serif;color:#17161a"><div style="max-width:440px;margin:0 auto;padding:28px;background:#fff;border-radius:10px"><p style="margin:0 0 24px;font-weight:bold">Carcará</p><h1 style="margin:0 0 12px;font-size:22px">{subject}</h1><p style="margin:0 0 24px;line-height:1.5">{text}</p><a href="{address}" style="display:inline-block;padding:11px 18px;background:#a277ff;border-radius:6px;color:#17161a;font-weight:bold;text-decoration:none">{button}</a></div></body></html>"#
        )
    }
}

impl Message<'_> {
    const fn subject(self) -> &'static str {
        match self {
            Self::Reset { .. } => "Crie uma nova senha",
            Self::Confirm { .. } => "Confirme seu e-mail",
            Self::PasswordChanged => "Sua senha mudou",
            Self::EmailChanged => "O e-mail da sua conta mudou",
        }
    }
}
