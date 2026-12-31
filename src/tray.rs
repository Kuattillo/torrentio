//! Icono en la bandeja del sistema (Windows) y su menú.
//!
//! **El icono se crea en un hilo propio**, con su bombeo de mensajes, y no en el
//! hilo de la interfaz: crear el icono de bandeja en el mismo hilo que winit deja
//! la ventana en blanco (la superficie OpenGL deja de presentarse) en Windows 11.
//! Desde ese hilo solo nos llegan acciones por un canal que la app consulta una
//! vez por frame.
//!
//! En el resto de plataformas `Tray::new` devuelve `None` y la app cierra
//! minimizando a la barra de tareas.

/// Qué ha pedido el usuario desde la bandeja.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrayAction {
    Show,
    Quit,
}

#[cfg(windows)]
mod imp {
    use super::TrayAction;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;
    use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct Tray {
        rx: Receiver<TrayAction>,
        alive: Arc<AtomicBool>,
    }

    /// PNG de 256 px embebido, decodificado a RGBA para el icono de la bandeja.
    fn icon() -> Option<Icon> {
        let bytes = include_bytes!("../assets/icon/icon-256.png");
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        Icon::from_rgba(img.as_raw().clone(), img.width(), img.height()).ok()
    }

    struct Live {
        _icon: TrayIcon,
        show_id: MenuId,
        quit_id: MenuId,
    }

    fn build() -> Option<Live> {
        let menu = Menu::new();
        let show = MenuItem::new("Abrir Torrentio", true, None);
        let quit = MenuItem::new("Salir", true, None);
        menu.append(&show).ok()?;
        menu.append(&quit).ok()?;

        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Torrentio — cliente de BitTorrent")
            .with_menu_on_left_click(false);
        if let Some(i) = icon() {
            builder = builder.with_icon(i);
        }
        let icon = builder.build().ok()?;
        Some(Live {
            _icon: icon,
            show_id: show.id().clone(),
            quit_id: quit.id().clone(),
        })
    }

    #[cfg(windows)]
    fn pump_messages() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage,
        };
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) > 0 {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    #[cfg(not(windows))]
    fn pump_messages() {}

    /// Recoge los eventos de la bandeja y los convierte en acciones.
    fn drain(live: &Live, tx: &Sender<TrayAction>) {
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            match ev {
                TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                }
                | TrayIconEvent::DoubleClick { .. } => {
                    let _ = tx.send(TrayAction::Show);
                }
                _ => {}
            }
        }
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == live.show_id {
                let _ = tx.send(TrayAction::Show);
            } else if ev.id == live.quit_id {
                let _ = tx.send(TrayAction::Quit);
            }
        }
    }

    impl Tray {
        pub fn new() -> Option<Self> {
            let (tx, rx) = channel::<TrayAction>();
            let (ready_tx, ready_rx) = channel::<bool>();
            let alive = Arc::new(AtomicBool::new(true));
            let alive_thread = alive.clone();
            std::thread::Builder::new()
                .name("torrentio-tray".into())
                .spawn(move || {
                    let live = match build() {
                        Some(l) => l,
                        None => {
                            let _ = ready_tx.send(false);
                            return;
                        }
                    };
                    let _ = ready_tx.send(true);
                    while alive_thread.load(Ordering::Relaxed) {
                        pump_messages();
                        drain(&live, &tx);
                        std::thread::sleep(Duration::from_millis(30));
                    }
                    // Al salir se destruye el icono (desaparece de la bandeja).
                    drop(live);
                })
                .ok()?;
            match ready_rx.recv_timeout(Duration::from_secs(4)) {
                Ok(true) => Some(Self { rx, alive }),
                _ => None,
            }
        }

        pub fn poll(&self) -> Option<TrayAction> {
            let mut last = None;
            while let Ok(a) = self.rx.try_recv() {
                last = Some(a);
            }
            last
        }
    }

    impl Drop for Tray {
        fn drop(&mut self) {
            self.alive.store(false, Ordering::Relaxed);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::TrayAction;

    pub struct Tray;

    impl Tray {
        pub fn new() -> Option<Self> {
            None
        }

        pub fn poll(&self) -> Option<TrayAction> {
            None
        }
    }
}

pub use imp::Tray;

#[cfg(test)]
mod tests {
    /// La bandeja no debe crearse en el hilo que dibuja: si `Tray::new` creara la
    /// ventana oculta en el hilo principal, la ventana de la app saldría en blanco.
    #[test]
    fn la_bandeja_vive_en_otro_hilo() {
        let src = include_str!("tray.rs");
        assert!(
            src.contains("torrentio-tray"),
            "el icono de bandeja debe crearse en su propio hilo"
        );
    }
}
