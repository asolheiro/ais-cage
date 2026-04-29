pub mod app;
pub mod auth;
pub mod config;
pub mod projects;
pub mod runtime;
pub mod terminal;
pub mod ui;

pub mod i18n {
    rust_i18n::i18n!("locales", fallback = "en");
}
