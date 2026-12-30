use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GsaAccount {
    email: String,
    first_name: String,
    adsid: String,
    xcode_gs_token: String,
    #[serde(default)]
    team_id: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    remote_mac: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    serial_provisioning: bool,
}

impl GsaAccount {
    pub fn new(
        email: String,
        first_name: String,
        adsid: String,
        xcode_gs_token: String,
        team_id: String,
    ) -> Self {
        GsaAccount {
            email,
            first_name,
            adsid,
            xcode_gs_token,
            team_id,
            remote_mac: false,
            serial_provisioning: false,
        }
    }
    pub fn with_remote_mac(mut self, enabled: bool) -> Self {
        self.remote_mac = enabled;
        self
    }
    pub fn remote_mac(&self) -> bool {
        self.remote_mac
    }
    pub fn with_serial_provisioning(mut self, enabled: bool) -> Self {
        self.serial_provisioning = enabled;
        self
    }
    pub fn serial_provisioning(&self) -> bool {
        self.serial_provisioning
    }
    pub fn email(&self) -> &String {
        &self.email
    }
    pub fn first_name(&self) -> &String {
        &self.first_name
    }
    pub fn adsid(&self) -> &String {
        &self.adsid
    }
    pub fn xcode_gs_token(&self) -> &String {
        &self.xcode_gs_token
    }
    pub fn team_id(&self) -> &String {
        &self.team_id
    }
}
