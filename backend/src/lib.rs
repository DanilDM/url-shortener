pub mod db;
pub mod state;
pub mod route;
pub mod util;
pub mod cron;

pub mod auth;
pub mod urls;
pub mod redirect;

pub const OPENAPI_PATH: &str = "/api/v1/openapi.json";
pub const CODE_LEN: usize = 8;