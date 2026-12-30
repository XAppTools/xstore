mod gsa_account;
pub mod secrets;
mod store;
pub use gsa_account::GsaAccount;
pub use store::AccountStore;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{kind}: {0}", kind = xlocale::tr!("I/O error"))]
    Io(#[from] std::io::Error),
    #[error("{kind}: {0}", kind = xlocale::tr!("Serde JSON error"))]
    SerdeJson(#[from] serde_json::Error),
    #[error("{}", xlocale::tr!("Failed to parse"))]
    Parse,
}
