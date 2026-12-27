#!/usr/bin/env python3
"""Descarga el favicon de los trackers conocidos y genera src/tracker_logos.rs.

Uso:
    python3 tools/fetch_tracker_logos.py [host ...]

Sin argumentos usa la lista integrada (trackers públicos habituales + los privados
del servidor del autor). Se guardan a 32x32 PNG en assets/trackers/.
"""
import os, re, ssl, sys, urllib.request, concurrent.futures
from PIL import Image
import io

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
OUT = os.path.join(ROOT, "assets", "trackers")
os.makedirs(OUT, exist_ok=True)

DEFAULT_HOSTS = [
    # Públicos habituales
    "opentrackr.org",
    "openbittorrent.com",
    "opentracker.net",
    "bittorrent.com",
    "internetwarriors.net",
    "torrent.eu.org",
    "gbitt.info",
    "nyaa.si",
    "rutracker.org",
    "linuxtrackers.net",
    "tracker.files.fm",
    # Privados del usuario
    "hd-olimpo.club",
    "hdzero.org",
    "puntotorrent.com",
    "torrentland.li",
    "emu-warez.com",
    "xbytesv2.li",
    "teamos.xyz",
]

UA = (
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
    "(KHTML, like Gecko) Chrome/131.0 Safari/537.36"
)
# Primero se valida el certificado; solo si falla (trackers con certificado
# propio o caducado) se reintenta sin validar. Solo se descarga un favicon.
CTX_VERIFY = ssl.create_default_context()
CTX_LAX = ssl.create_default_context()
CTX_LAX.check_hostname = False
CTX_LAX.verify_mode = ssl.CERT_NONE

CANDIDATES = [
    "/favicon.ico",
    "/favicon.png",
    "/apple-touch-icon.png",
    "/apple-touch-icon-precomposed.png",
]


def get(url, ctx):
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "image/*,*/*"})
    with urllib.request.urlopen(req, timeout=12, context=ctx) as r:
        data = r.read(400_000)
        ctype = r.headers.get("Content-Type", "")
        return data, ctype


def to_png(data):
    img = Image.open(io.BytesIO(data)).convert("RGBA")
    # Recorta a cuadrado y reduce a 32 px
    w, h = img.size
    s = min(w, h)
    img = img.crop(((w - s) // 2, (h - s) // 2, (w - s) // 2 + s, (h - s) // 2 + s))
    img = img.resize((32, 32), Image.LANCZOS)
    buf = io.BytesIO()
    img.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def fetch(host):
    dst = os.path.join(OUT, f"{host}.png")
    if os.path.exists(dst) and os.path.getsize(dst) > 100:
        return host, True, "cache"
    for scheme, ctx in (("https", CTX_VERIFY), ("https", CTX_LAX), ("http", CTX_VERIFY)):
        for path in CANDIDATES:
            url = f"{scheme}://{host}{path}"
            try:
                data, ctype = get(url, ctx)
                if len(data) < 60 or "html" in ctype.lower():
                    continue
                png = to_png(data)
                open(dst, "wb").write(png)
                return host, True, f"{len(png)} B  <- {url}"
            except Exception:
                continue
    return host, False, "sin favicon"


def main():
    hosts = sys.argv[1:] or DEFAULT_HOSTS
    results = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as ex:
        for host, ok, info in ex.map(fetch, hosts):
            print(f"{'OK ' if ok else '-- '} {host:24} {info}")
            if ok:
                results.append(host)

    # Generar el módulo Rust
    results.sort()
    lines = [
        "// Generado por tools/fetch_tracker_logos.py — no editar a mano.",
        "",
        "/// Logos de tracker embebidos (PNG 32x32).",
        "pub const TRACKER_LOGOS: &[(&str, &[u8])] = &[",
    ]
    for h in results:
        lines.append(f'    ("{h}", include_bytes!("../assets/trackers/{h}.png")),')
    lines += [
        "];",
        "",
        "/// Busca el logo de un host de tracker. Acepta subdominios:",
        "/// `tracker.hdzero.org` casa con `hdzero.org`.",
        "pub fn bytes(host: &str) -> Option<&'static [u8]> {",
        "    let h = host.trim().trim_start_matches(\"www.\").to_ascii_lowercase();",
        "    if h.is_empty() {",
        "        return None;",
        "    }",
        "    for (name, data) in TRACKER_LOGOS {",
        "        if *name == h {",
        "            return Some(data);",
        "        }",
        "    }",
        "    for (name, data) in TRACKER_LOGOS {",
        "        if h.ends_with(&format!(\".{name}\")) {",
        "            return Some(data);",
        "        }",
        "    }",
        "    None",
        "}",
        "",
        "#[cfg(test)]",
        "mod tests {",
        "    use super::*;",
        "",
        "    #[test]",
        "    fn encuentra_por_host_y_subdominio() {",
        "        assert!(TRACKER_LOGOS.iter().all(|(_, b)| !b.is_empty()));",
        "        for (name, _) in TRACKER_LOGOS {",
        "            assert!(bytes(name).is_some());",
        "            assert!(bytes(&format!(\"tracker.{name}\")).is_some());",
        "        }",
        "        assert!(bytes(\"no-existe.example\").is_none());",
        "    }",
        "}",
        "",
    ]
    open(os.path.join(ROOT, "src", "tracker_logos.rs"), "w").write("\n".join(lines))
    print(f"\n{len(results)} logos -> src/tracker_logos.rs")


if __name__ == "__main__":
    main()
