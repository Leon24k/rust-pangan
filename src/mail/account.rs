use laravel::mail::{Mailable, Message};

/// How long the framework keeps verification links and reset tokens valid.
const LINK_MINUTES: u32 = 60;

/// Asks a new user to confirm their address, in place of the framework's English email.
pub struct VerifyEmailAddress {
    pub name: String,
    pub url: String,
}

impl Mailable for VerifyEmailAddress {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new().subject("Verifikasi alamat email Anda").text(format!(
            "Halo {name},\n\n\
             Buka tautan ini untuk memverifikasi alamat email akun {app} Anda:\n\n\
             {url}\n\n\
             Tautan berlaku {LINK_MINUTES} menit. Jika Anda tidak membuat akun, abaikan email ini.\n",
            name = self.name,
            app = laravel::config().app.name,
            url = self.url,
        )))
    }
}

/// The link to choose a new password, in place of the framework's English email.
pub struct ResetPasswordLink {
    pub name: String,
    pub url: String,
}

impl Mailable for ResetPasswordLink {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new().subject("Atur ulang kata sandi Anda").text(format!(
            "Halo {name},\n\n\
             Kami menerima permintaan untuk mengatur ulang kata sandi akun {app} Anda. \
             Buka tautan ini untuk membuat kata sandi baru:\n\n\
             {url}\n\n\
             Tautan berlaku {LINK_MINUTES} menit. Jika Anda tidak memintanya, abaikan email ini \
             dan kata sandi Anda tidak berubah.\n",
            name = self.name,
            app = laravel::config().app.name,
            url = self.url,
        )))
    }
}
