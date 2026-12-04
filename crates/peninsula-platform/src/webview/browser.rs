pub struct Reader {
    directory: tempfile::TempDir,
}

impl Reader {
    pub fn is_closed(&self) -> bool {
        false
    }

    pub fn new() -> Result<Self, String> {
        Ok(Self {
            directory: tempfile::tempdir().map_err(|error| error.to_string())?,
        })
    }

    pub fn show_url(&self, _title: &str, url: &str) -> Result<(), String> {
        webbrowser::open(url).map_err(|error| error.to_string())
    }

    pub fn show_html(&self, _title: &str, html: &str, _base: Option<&str>) -> Result<(), String> {
        let path = self.directory.path().join("document.html");
        std::fs::write(&path, html).map_err(|error| error.to_string())?;
        let url = url::Url::from_file_path(path).map_err(|_| "无法创建阅读链接")?;
        webbrowser::open(url.as_str()).map_err(|error| error.to_string())
    }
}
