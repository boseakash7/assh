#[derive(Clone)]
pub struct Host {
    pub name: String,
    pub hostname: Option<String>,
    pub user: Option<String>,
    pub identity_file: Option<String>,
}