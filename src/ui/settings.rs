use winreg::{enums::HKEY_CURRENT_USER, RegKey};
fn prefs() -> Option<RegKey> {
    RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey("Software\\Sonora\\Desktop")
        .ok()
        .map(|(key, _)| key)
}
pub(super) fn read(key: &str) -> String {
    prefs()
        .and_then(|registry| registry.get_value(key).ok())
        .unwrap_or_default()
}
pub(super) fn store(key: &str, value: &str) {
    if let Some(registry) = prefs() {
        let _ = registry.set_value(key, &value);
    }
}
#[derive(Default, Clone, PartialEq, Eq)]
pub(super) struct Network {
    pub(super) kind: usize,
    pub(super) server: String,
    pub(super) port: String,
    pub(super) user: String,
    pub(super) password: String,
    pub(super) remember: bool,
}
impl Network {
    pub(super) fn value(&self) -> anyhow::Result<String> {
        if self.kind == 0 {
            return Ok(String::new());
        }
        anyhow::ensure!(self.kind <= 3, "Неизвестный тип прокси");
        anyhow::ensure!(
            !self.user.is_empty() || self.password.is_empty(),
            "Введите имя пользователя"
        );
        let port = self.port.parse::<u16>()?;
        anyhow::ensure!(
            port > 0
                && !self.server.trim().is_empty()
                && !self.server.contains(['/', '@', '?', '#', ' ']),
            "Проверьте адрес и порт"
        );
        let mut address = url::Url::parse(&format!(
            "{}://localhost",
            ["", "socks5h", "http", "https"][self.kind]
        ))?;
        address.set_host(Some(self.server.trim()))?;
        address
            .set_port(Some(port))
            .map_err(|_| anyhow::anyhow!("Проверьте порт"))?;
        if !self.user.is_empty() {
            let _ = address.set_username(&self.user);
            let _ = address.set_password(Some(&self.password));
        }
        Ok(address.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_empty_host_and_invalid_port() {
        let mut proxy = Network {
            kind: 1,
            port: "1080".into(),
            ..Network::default()
        };
        assert!(proxy.value().is_err());
        proxy.server = "127.0.0.1".into();
        assert_eq!(proxy.value().unwrap(), "socks5h://127.0.0.1:1080");
        proxy.port = "0".into();
        assert!(proxy.value().is_err());
    }
}
