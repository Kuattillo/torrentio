//! Clientes de BitTorrent soportados tras una interfaz común.
//!
//! Cada backend sabe: iniciar sesión, devolver el estado completo en un
//! `Snapshot` (la UI es la misma para todos) y ejecutar los comandos que su
//! protocolo permite. Lo que un cliente no soporta devuelve un error legible
//! que acaba en el registro, en lugar de fallar en silencio.

pub mod deluge;
pub mod qbittorrent;
pub mod rutorrent;
pub mod synology;
pub mod transmission;
pub mod utorrent;

use crate::config::{ClientKind, InstanceCfg};
use crate::model::{Details, Snapshot};
use crate::worker::Cmd;

pub trait Backend: Send {
    fn kind(&self) -> ClientKind;
    /// Inicia sesión / valida credenciales. Debe fallar con un mensaje claro.
    fn login(&mut self) -> Result<(), String>;
    /// Actualiza `snap` con el estado actual del cliente.
    fn poll(&mut self, snap: &mut Snapshot) -> Result<(), String>;
    /// Ejecuta una acción. Devuelve error si este cliente no la soporta.
    fn act(&mut self, cmd: &Cmd) -> Result<(), String>;
    /// URL base, para los mensajes de estado.
    fn base(&self) -> String;
    /// (versión del cliente, versión del protocolo). Se pide tras el login.
    fn client_version(&self) -> (String, String) {
        (String::new(), String::new())
    }
    /// Detalles del torrent (propiedades, pares, archivos, trackers).
    fn details(&mut self, hash: &str) -> Result<Details, String> {
        let _ = hash;
        Err("este cliente no expone detalles".into())
    }
}

/// Cliente HTTP con el juego de opciones que comparten todos los backends.
///
/// `cert_pem` es la ruta a un certificado raíz propio (TLS con CA privada), tal y
/// como se configura por instancia.
pub fn http_client_with_cert(
    insecure: bool,
    cert_pem: &str,
) -> Result<reqwest::blocking::Client, String> {
    let mut b = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(25))
        .connect_timeout(std::time::Duration::from_secs(8))
        .danger_accept_invalid_certs(insecure)
        .cookie_store(true)
        .user_agent("Torrentio");
    let path = cert_pem.trim();
    if !path.is_empty() {
        let pem = std::fs::read(path)
            .map_err(|e| format!("no se pudo leer el certificado {path}: {e}"))?;
        let cert = reqwest::Certificate::from_pem(&pem)
            .map_err(|e| format!("certificado PEM no válido en {path}: {e}"))?;
        b = b.add_root_certificate(cert);
    }
    b.build().map_err(|e| format!("cliente HTTP: {e}"))
}

/// Cliente HTTP sin certificado propio.
pub fn http_client(insecure: bool) -> Result<reqwest::blocking::Client, String> {
    http_client_with_cert(insecure, "")
}

/// Base normalizada: sin barra final, con esquema.
pub fn base_of(url: &str) -> String {
    crate::api::normalize_base(url)
}

pub fn build(cfg: &InstanceCfg, password: &str) -> Result<Box<dyn Backend>, String> {
    match cfg.kind {
        ClientKind::Qbittorrent => Ok(Box::new(qbittorrent::QbtBackend::new(cfg, password)?)),
        ClientKind::Transmission => Ok(Box::new(transmission::Transmission::new(cfg, password)?)),
        ClientKind::Deluge => Ok(Box::new(deluge::Deluge::new(cfg, password)?)),
        ClientKind::Rutorrent => Ok(Box::new(rutorrent::RTorrent::new(cfg, password)?)),
        ClientKind::Utorrent => Ok(Box::new(utorrent::Utorrent::new(cfg, password)?)),
        ClientKind::Synology => Ok(Box::new(synology::Synology::new(cfg, password)?)),
    }
}

/// Texto cómodo para mensajes de error de acciones no soportadas.
pub fn unsupported(kind: ClientKind, what: &str) -> String {
    format!("{} no permite «{}» desde Torrentio", kind.short(), what)
}

/// Los hashes pueden venir como `|`-unidos en qBittorrent, pero aquí siempre son
/// una lista suelta por torrent.
pub fn one(hash: &str) -> String {
    hash.to_string()
}

/// Diagnóstico genérico para clientes que no son qBittorrent: URL → TCP →
/// login + primera lectura. Devuelve los mismos pasos que `api::diagnose`.
pub fn diagnose_generic(
    kind: ClientKind,
    url: &str,
    user: &str,
    pass: &str,
    insecure: bool,
) -> Vec<crate::api::DiagStep> {
    let mut steps = Vec::new();
    let base = base_of(url);
    steps.push(crate::api::DiagStep {
        label: "URL".into(),
        ok: !base.is_empty(),
        detail: base.clone(),
    });
    let (host, port) = crate::api::host_port(&base);
    let addr = format!("{host}:{port}");
    let tcp = std::net::TcpStream::connect_timeout(
        &match addr.parse() {
            Ok(a) => a,
            Err(_) => {
                // Resolver por nombre
                use std::net::ToSocketAddrs;
                match addr.to_socket_addrs().ok().and_then(|mut i| i.next()) {
                    Some(a) => a,
                    None => {
                        steps.push(crate::api::DiagStep {
                            label: "TCP".into(),
                            ok: false,
                            detail: format!("no se pudo resolver {host}"),
                        });
                        return steps;
                    }
                }
            }
        },
        std::time::Duration::from_secs(6),
    );
    let tcp_ok = tcp.is_ok();
    steps.push(crate::api::DiagStep {
        label: "TCP".into(),
        ok: tcp_ok,
        detail: if tcp_ok {
            format!("{addr} acepta conexiones")
        } else {
            format!("no se puede conectar a {addr} (puerto cerrado, servicio parado o cortafuegos)")
        },
    });
    if !tcp_ok {
        return steps;
    }
    let cfg = InstanceCfg {
        kind,
        id: "diag".into(),
        name: "diag".into(),
        base_url: base,
        username: user.trim().to_string(),
        insecure_tls: insecure,
        ..Default::default()
    };
    match build(&cfg, pass).and_then(|mut b| {
        b.login()?;
        let (v, _) = b.client_version();
        let mut snap = crate::model::Snapshot::default();
        b.poll(&mut snap)?;
        Ok(format!("{v} · {} torrents", snap.torrents.len()))
    }) {
        Ok(detail) => steps.push(crate::api::DiagStep {
            label: "Login y lectura".into(),
            ok: true,
            detail,
        }),
        Err(e) => steps.push(crate::api::DiagStep {
            label: "Login y lectura".into(),
            ok: false,
            detail: e,
        }),
    }
    steps
}
