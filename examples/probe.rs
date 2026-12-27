//! Sonda manual contra una instancia real (no forma parte de la app).
//!
//! Uso:  cargo run --example probe -- http://host:puerto usuario contraseña

use torrentio::api::QbtClient;
use torrentio::model::Snapshot;
use torrentio::worker::{Cmd, Conn, Worker};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("uso: probe <url> <usuario> <contraseña>");
        std::process::exit(2);
    }
    let (url, user, pass) = (&args[0], &args[1], &args[2]);

    // --- cliente directo ---
    match QbtClient::new(url, user, pass, false, "", "", "") {
        Ok(mut c) => match c.login() {
            Ok(()) => {
                println!("login OK");
                println!("version: {:?}", c.app_version());
                println!("api: {:?}", c.api_version());
                match c.sync(0) {
                    Ok(v) => {
                        let mut snap = Snapshot::default();
                        snap.apply_sync(&v);
                        println!(
                            "sync OK: rid={} torrents={} categorias={} etiquetas={}",
                            snap.rid,
                            snap.torrents.len(),
                            snap.categories.len(),
                            snap.tags.len()
                        );
                        println!(
                            "servidor: dl={} up={} libre={} dht={}",
                            snap.server.dl_info_speed,
                            snap.server.up_info_speed,
                            snap.server.free_space_on_disk,
                            snap.server.dht_nodes
                        );
                        for (i, t) in snap.torrents.values().take(5).enumerate() {
                            println!(
                                "  {}: {} [{:?}] {:.1}% seeds={} cat={:?}",
                                i + 1,
                                t.name,
                                t.state,
                                t.progress * 100.0,
                                t.num_seeds,
                                t.category
                            );
                        }
                    }
                    Err(e) => println!("sync ERROR: {e}"),
                }
            }
            Err(e) => println!("login ERROR: {e}"),
        },
        Err(e) => println!("cliente ERROR: {e}"),
    }

    // --- worker (el camino real de la app) ---
    let cfg = torrentio::config::InstanceCfg {
        id: "probe".into(),
        name: "probe".into(),
        base_url: url.clone(),
        username: user.clone(),
        password: String::new(),
        poll_ms: 2000,
        ..Default::default()
    };
    let w = Worker::spawn(cfg, pass.clone());
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(150));
        let v = w.view();
        if v.conn == Conn::Online {
            println!(
                "worker ONLINE: torrents={} rid={}",
                v.snap.torrents.len(),
                v.snap.rid
            );
            w.send(Cmd::LoadDetails(
                v.snap.torrents.keys().next().cloned().unwrap_or_default(),
            ));
            std::thread::sleep(std::time::Duration::from_millis(600));
            let v2 = w.view();
            println!(
                "detalles: {}",
                v2.details
                    .as_ref()
                    .map(|d| format!(
                        "props={} trackers={} pares={} archivos={}",
                        d.properties.len(),
                        d.trackers.len(),
                        d.peers.len(),
                        d.files.len()
                    ))
                    .unwrap_or_else(|| "no cargados".into())
            );
            return;
        }
        if v.conn == Conn::Error {
            println!("worker ERROR: {:?}", v.error);
            return;
        }
    }
    println!("worker: sin conexión tras 6 s");
}
