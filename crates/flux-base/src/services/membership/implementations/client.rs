use super::super::{Client, RequestResponse, VerifyResponse};
use super::{storage, transport};
use crate::{
    membership::{
        CodeSent, Membership,
        MembershipError::{self, BadAnswer, Storage},
    },
    model::membership::{PUBLIC_KEY, input},
};
use gpui::App;
use serde_json::json;
use std::time::Duration;

impl Client {
    pub(super) fn for_app(cx: &App) -> Self {
        let path = crate::settings::file_path(cx).map(|p| p.with_file_name("beta-badge.json"));
        #[cfg(feature = "scenario")]
        let (path, role, api) = super::scenario::configure(path);
        Self {
            path,
            #[cfg(feature = "scenario")]
            role,
            #[cfg(feature = "scenario")]
            api,
            #[cfg(test)]
            server: None,
            #[cfg(test)]
            test_key: None,
        }
    }

    fn server(&self) -> &str {
        #[cfg(test)]
        return self
            .server
            .as_deref()
            .expect("unexpected membership network request");
        #[cfg(not(test))]
        "https://fluxeditor.tech"
    }

    fn key(&self) -> &[u8; 32] {
        #[cfg(test)]
        if let Some(key) = &self.test_key {
            return key;
        }
        &PUBLIC_KEY
    }

    pub(super) fn load(&self) -> Option<Membership> {
        #[cfg(feature = "scenario")]
        if let Some(role) = self.role {
            return Some(super::scenario::membership(role));
        }
        storage::read(self.path.as_deref()?)?
            .verify(self.key(), None)
            .ok()
    }

    pub(super) fn remove(&self) -> Result<(), MembershipError> {
        if let Some(path) = &self.path {
            storage::remove(path).map_err(|_| Storage)?;
        }
        Ok(())
    }

    pub(super) fn request(
        &self,
        email: &str,
        code: Option<&str>,
    ) -> Result<CodeSent, MembershipError> {
        let email = input::email(email)?;
        let code = code.map(input::access_code).transpose()?;
        #[cfg(feature = "scenario")]
        if let Some(api) = &self.api {
            return super::scenario::request(api);
        }
        let mut body = json!({"email": email});
        if let Some(code) = code {
            body["code"] = code.into();
        }
        let response: RequestResponse = transport::post(self.server(), "request", body)?;
        if !response.ok {
            return Err(BadAnswer);
        }
        Ok(CodeSent {
            // The letter has been sent: an odd hint is no reason to stop before the code.
            email_hint: input::shown_hint(response.email_hint, &email),
            expires_in: Duration::from_secs(response.expires_in_sec.into()),
        })
    }

    pub(super) fn confirm(&self, email: &str, otp: &str) -> Result<Membership, MembershipError> {
        let email = input::email(email)?;
        let otp = input::otp(otp)?;
        #[cfg(feature = "scenario")]
        if let Some(api) = &self.api {
            return super::scenario::confirm(api, self.role);
        }
        let path = self.path.as_deref().ok_or(Storage)?;
        let response: VerifyResponse =
            transport::post(self.server(), "verify", json!({"email": email, "otp": otp}))?;
        if !response.ok {
            return Err(BadAnswer);
        }
        let member = response.certificate.verify(self.key(), Some(&email))?;
        storage::save(path, &response.certificate).map_err(|_| Storage)?;
        Ok(member)
    }
}
