# Torrentio · v0.8.0

Cliente de escritorio para la WebUI de **qBittorrent**, escrito en Rust con egui.
Un solo `.exe` de Windows, sin WebView2 ni navegador incrustado.

![icono](assets/icon/icon-256.png)

## Características

- **Varias instancias** a la vez, incluidas detrás de proxy inverso con subruta
  (`https://nas.local/qbt/`) y autenticación básica para el proxy.
- **Sondeo incremental** con `sync/maindata?rid=`, no recarga la lista completa cada ciclo.
  Intervalo configurable por instancia (0,5–60 s).
- **Tema claro y oscuro** (o el del sistema), 7 colores de acento, tipografía y tamaño
  configurables en caliente (11–18 px) usando las fuentes instaladas en Windows.
- **Tabla de torrents** con columnas ocultables, reordenables arrastrando y
  redimensionables; ordenación por clic en cabecera. Columna de **estado**
  independiente y columna de progreso con barra en relieve (brillo superior y
  sombra) que vira de azul a verde, con el porcentaje siempre legible.
  Los iconos de estado se pueden desactivar en Ajustes → Apariencia.
- **Filtros laterales** equivalentes a la WebUI: 14 estados (incluidos los subfiltros de
  estancado por bajada/subida y cola), categorías, etiquetas y trackers.
- **Clientes soportados**: qBittorrent (WebUI v2), Transmission (RPC), Deluge
  (WebUI), rTorrent/ruTorrent (XML-RPC), µTorrent (WebUI) y Synology Download
  Station. Cada instancia elige el suyo; las acciones que un cliente no permite se
  avisan en el registro en vez de fallar en silencio.
- **Notificaciones** del sistema al terminar una descarga (desactivable).
- **Atajos**: Ctrl+I añade el magnet del portapapeles y Ctrl+O abre un `.torrent`
  con el diálogo nativo.
- **Arrancar minimizado** en la bandeja.
- **Búsqueda difusa** («deb13» encuentra «Debian 13.2 netinst»).
- **Certificado TLS propio (PEM)** por instancia, además de la casilla para aceptar
  certificados no válidos.
- **Aviso de actualización**: consulta las releases del repositorio de GitHub que
  indiques en Ajustes → Sistema.
- **Columnas autoajustables**: reparten el ancho al redimensionar la ventana
  (Nombre siempre la más ancha, sin barra horizontal). Se puede desactivar en
  Ajustes → Apariencia o arrastrando un separador.
- **Caja de selección**: arrastra con el ratón sobre la lista y quedan
  seleccionados los torrents que cubre; Ctrl+clic quita (o añade) uno, y un clic
  en una zona vacía anula la selección.
- **Barra lateral plegable**: las secciones (Estados, Categorías, Etiquetas,
  Trackers) se despliegan y se pliegan pulsando su cabecera.
- **Estilos visuales** elegibles en Ajustes → Apariencia, con vista previa:
  iconos (colorido, monocromo, neón, pastel), barra de progreso (relieve, plano,
  bloques, rayado, neón, fina), minibarra de velocidad en Bajada/Subida
  (desactivada, fondo, subrayado, lateral) y mini gráfico (líneas, área, barras).
- **Asistente de primera ejecución**: al arrancar sin instancias, elige el cliente,
  configura la URL y las credenciales, prueba la conexión y guarda.
- **Logos de tracker** en la barra lateral, en la pestaña Trackers y en la nueva
  columna **Tracker** (activable como las demás). Si un tracker no tiene logo se
  dibuja una insignia con su inicial y un color estable.
- **Columnas**: todas se redimensionan (también Nombre, que solo es automático
  hasta que la arrastras), los anchos se guardan por instancia y el juego por
  defecto cabe sin barra horizontal; la cabecera acompaña al desplazamiento.
- **Guardado a prueba de fallos**: el archivo se escribe, se relee y se verifica;
  si la carpeta no es escribible (programa en una ruta protegida o ZIP sin extraer)
  se usa `%APPDATA%\Torrentio`, y Ajustes → Sistema enseña la ruta real, la fecha
  del último guardado y un botón **Guardar ahora**. Deja `config.json.bak`.
- **Asociaciones** (Ajustes → Sistema): vincula `.torrent` y `magnet:` con
  Torrentio por usuario de Windows, sin administrador, y con acceso directo a
  «Aplicaciones predeterminadas». Instancia única: abrir un `.torrent` con
  Torrentio ya en marcha no abre otra ventana, lo carga en el diálogo.
- **Arrastrar y soltar**: suelta uno o varios `.torrent` sobre la ventana y se
  cargan en el diálogo de añadir (con aviso visual mientras arrastras).
- **Bandeja del sistema**: cerrar la ventana no cierra la app; queda junto al reloj
  con su menú «Abrir Torrentio / Salir». Si la bandeja no está disponible, se
  minimiza a la barra de tareas. Se puede desactivar en Ajustes → Apariencia.
- **Menú contextual completo** sobre uno o varios torrents: pausar/reanudar,
  forzar, recheck, reanunciar, prioridad de cola, categoría, etiquetas, ubicación,
  límites de velocidad y de compartición, renombrar, descarga secuencial, gestión
  automática, super seeding, copiar magnet/infohash/nombre/ruta, abrir carpeta y
  eliminar con o sin archivos. Multi-selección con Ctrl y Mayús.
- **Panel de detalles** con pestañas: propiedades, trackers, pares (con bandera
  del país de cada IP) y archivos. El panel mantiene su tamaño y el torrent
  mostrado al cambiar de selección.
- **Añadir torrents** por magnet, URL, archivo `.torrent` o arrastrándolo a la ventana.
- **Límites globales** y modo de velocidad alternativa desde la barra inferior.
- **Registro** de actividad y errores de la API.
- Iconos de color en todas las acciones, del diseño propio del programa.

## Modos de uso

### Portable
Descomprime el ZIP donde quieras y ejecuta `Torrentio.exe`. La configuración se
guarda en `config\` junto al ejecutable si existe un fichero `portable.txt` o si
arrancas con `Torrentio.exe --portable`.

### Instalado
Ejecuta el instalador o `installer\install.ps1`. La configuración vive en
`%APPDATA%\Torrentio`.

## Credenciales

La contraseña de cada instancia se cifra con **DPAPI** (`CryptProtectData`), ligada
al usuario y al equipo de Windows. Nunca se guarda en claro en `config.json`.

Si la WebUI tiene activado «Bypass authentication for clients in whitelisted IP
subnets», deja **usuario y contraseña vacíos**: el cliente no intenta login y llama
a la API directamente. Si además hay credenciales guardadas pero la API responde sin
sesión, el cliente cae solo a modo anónimo en lugar de fallar.

## Compatibilidad

Probado contra la API WebUI v2 (qBittorrent 4.6.x y 5.x). Requiere que la WebUI esté
habilitada. Si usas HTTPS con certificado autofirmado, activa la casilla
«Aceptar certificado TLS no válido» en los ajustes de la instancia.

## Compilar

```bash
# Linux
cargo build --release

# Windows (desde Linux, con LLVM-MinGW)
rustup target add x86_64-pc-windows-gnu
export PATH=/ruta/a/llvm-mingw/bin:$PATH
export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
cargo build --release --target x86_64-pc-windows-gnu
```

## Pruebas

```bash
cargo test
```

23 pruebas en tres grupos:
- unitarias: formateo, fechas, SHA-1/infohash, cifrado de credenciales, configuración;
- integración contra un **servidor qBittorrent simulado**: login con SID, sync
  incremental, reautenticación tras 403, comandos y detalles;
- render sin ventana (egui headless): se dibujan frames completos con tabla,
  filtros, panel de detalles, diálogos, tema claro y lista vacía para detectar
  pánicos de layout.

## Instalación

- **Portable**: descomprime y ejecuta. Lleva `portable.txt` para guardar la
  configuración en `config\` junto al ejecutable.
- **Instalador sin privilegios**: `installer\install.ps1` copia a
  `%LOCALAPPDATA%\Programs\Torrentio`, crea acceso en el menú Inicio y registra
  la desinstalación en «Aplicaciones».
- **Instalador clásico**: `installer\torrentio.iss` para Inno Setup 6 (`iscc
  torrentio.iss` en Windows).

## Estado

Implementado: todo lo anterior.
Pendiente para siguientes versiones: bandeja del sistema con velocidades y
notificaciones al completar, pestañas Buscar (plugins) y RSS.

## Licencia

MIT.

## Solución de problemas

- La app escribe `arranque.log` en su carpeta de datos (junto a `config.json`) con
  los hitos de inicio; si algo va lento o falla al abrir, ese archivo dice dónde.
- La app usa **wgpu** (Vulkan / DirectX 12) para dibujar. Con OpenGL (glow) la
  ventana salía en blanco de forma intermitente en Windows 11 con GPU NVIDIA.
  `TORRENTIO_GLOW=1` fuerza OpenGL; `TORRENTIO_NO_TRAY=1` prescinde del icono de
  bandeja. En `arranque.log` queda anotado el renderizador y la GPU en uso.
- Un `config.json` con BOM (lo añaden algunos editores) ya no se da por roto.
