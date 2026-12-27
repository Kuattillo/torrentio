//! Icono en la bandeja del sistema (Windows) y su menú.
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
    use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct Tray {
        _icon: TrayIcon,
        show_id: MenuId,
        quit_id: MenuId,
    }

    /// PNG de 256 px embebido, decodificado a RGBA para el icono de la bandeja.
    fn icon() -> Option<Icon> {
        let bytes = include_bytes!("../assets/icon/icon-256.png");
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        Icon::from_rgba(img.as_raw().clone(), img.width(), img.height()).ok()
    }

    impl Tray {
        pub fn new() -> Option<Self> {
            let menu = Menu::new();
            let show = MenuItem::new("Abrir Torrentio", true, None);
            let quit = MenuItem::new("Salir", true, None);
            menu.append(&show).ok()?;
            menu.append(&quit).ok()?;

            let mut builder = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("Torrentio — cliente de qBittorrent")
                .with_menu_on_left_click(false);
            if let Some(i) = icon() {
                builder = builder.with_icon(i);
            }
            let icon = builder.build().ok()?;
            Some(Self {
                _icon: icon,
                show_id: show.id().clone(),
                quit_id: quit.id().clone(),
            })
        }

        pub fn poll(&self) -> Option<TrayAction> {
            let mut action = None;
            while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
                match ev {
                    TrayIconEvent::Click {
                        button: tray_icon::MouseButton::Left,
                        button_state: tray_icon::MouseButtonState::Up,
                        ..
                    }
                    | TrayIconEvent::DoubleClick { .. } => action = Some(TrayAction::Show),
                    _ => {}
                }
            }
            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                if ev.id == self.show_id {
                    action = Some(TrayAction::Show);
                } else if ev.id == self.quit_id {
                    action = Some(TrayAction::Quit);
                }
            }
            action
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
