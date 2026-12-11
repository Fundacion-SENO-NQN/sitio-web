use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub(crate) struct ForgotPassword {
    pub(crate) identifier: String,
}

#[derive(Deserialize)]
pub(crate) struct ResetPassword {
    pub(crate) token: String,
    pub(crate) password: String,
    pub(crate) password_confirmation: String,
}

#[derive(Serialize)]
pub(crate) struct Message {
    pub(crate) message: &'static str,
}
