//! Backend para qBittorrent: envuelve el cliente de la WebUI v2 ya existente.

use super::{Backend, unsupported};
use crate::api::QbtClient;
use crate::config::{ClientKind, InstanceCfg};
use crate::model::{Details, Snapshot};
use crate::worker::Cmd;

pub struct QbtBackend {
    client: QbtClient,
    version: String,
    api: String,
}

impl QbtBackend {
    pub fn new(cfg: &InstanceCfg, password: &str) -> Result<Self, String> {
        let client = QbtClient::new(
            &cfg.base_url,
            &cfg.username,
            password,
            cfg.insecure_tls,
            &cfg.proxy_user,
            &cfg.proxy_pass,
            &cfg.cert_pem,
        )?;
        Ok(Self {
            client,
            version: String::new(),
            api: String::new(),
        })
    }
}

impl Backend for QbtBackend {
    fn kind(&self) -> ClientKind {
        ClientKind::Qbittorrent
    }

    fn login(&mut self) -> Result<(), String> {
        self.client.login()?;
        self.version = self.client.app_version().unwrap_or_default();
        self.api = self.client.api_version().unwrap_or_default();
        Ok(())
    }

    fn base(&self) -> String {
        self.client.base.clone()
    }

    fn client_version(&self) -> (String, String) {
        (self.version.clone(), self.api.clone())
    }

    fn poll(&mut self, snap: &mut Snapshot) -> Result<(), String> {
        let v = self.client.sync(snap.rid)?;
        snap.apply_sync(&v);
        Ok(())
    }

    fn act(&mut self, cmd: &Cmd) -> Result<(), String> {
        crate::worker::exec_qbt(&mut self.client, cmd)
    }

    fn details(&mut self, hash: &str) -> Result<Details, String> {
        crate::worker::fetch_details_qbt(&mut self.client, hash)
    }
}

/// Marca para errores de acciones que este backend sí implementa pero aún no.
#[allow(dead_code)]
fn _not_yet() -> String {
    unsupported(ClientKind::Qbittorrent, "acción")
}
