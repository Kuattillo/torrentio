#!/usr/bin/env python3
"""Genera el icono de la app y el set de iconos de la UI (PNG con alfa)."""
import math, os
from PIL import Image, ImageDraw, ImageFilter, ImageFont

OUT = os.path.join(os.path.dirname(__file__), "..", "assets")
ICONS = os.path.join(OUT, "icons")
os.makedirs(ICONS, exist_ok=True)

S = 4                 # supersampling: diseño en rejilla 24 -> 96 px
N = 24
FONT_BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"

# paleta
BLUE   = (59, 130, 246, 255)
GREEN  = (34, 197, 94, 255)
GREEN2 = (16, 185, 129, 255)
AMBER  = (245, 158, 11, 255)
RED    = (239, 68, 68, 255)
CYAN   = (6, 182, 212, 255)
SKY    = (56, 189, 248, 255)
PURPLE = (168, 85, 247, 255)
ORANGE = (251, 146, 60, 255)
TEAL   = (20, 184, 166, 255)
SLATE  = (148, 163, 184, 255)
INK    = (15, 23, 42, 255)
WHITE  = (255, 255, 255, 255)
DARK   = (8, 15, 28, 255)


def canvas():
    img = Image.new("RGBA", (N * S, N * S), (0, 0, 0, 0))
    return img, ImageDraw.Draw(img)


def sc(*v):
    return [x * S for x in v]


def rr(d, box, r, fill, outline=None, width=0):
    d.rounded_rectangle(sc(*box), radius=r * S, fill=fill, outline=outline, width=int(width * S))


def ell(d, box, fill=None, outline=None, width=0):
    d.ellipse(sc(*box), fill=fill, outline=outline, width=int(width * S))


def ln(d, pts, color, w=1.8, caps=True):
    p = [(x * S, y * S) for x, y in pts]
    d.line(p, fill=color, width=max(1, int(w * S)), joint="curve")
    if caps:
        r = w * S / 2
        for x, y in (p[0], p[-1]):
            d.ellipse([x - r, y - r, x + r, y + r], fill=color)


def poly(d, pts, fill):
    d.polygon([(x * S, y * S) for x, y in pts], fill=fill)


def save(img, name):
    img = img.resize((N * 4, N * 4), Image.LANCZOS)
    img.save(os.path.join(ICONS, name + ".png"))


# ---------- iconos ----------
def i_add():
    img, d = canvas()
    ell(d, (2.5, 2.5, 21.5, 21.5), GREEN)
    ln(d, [(12, 6.6), (12, 17.4)], DARK, 2.4)
    ln(d, [(6.6, 12), (17.4, 12)], DARK, 2.4)
    return img

def i_magnet():
    img, d = canvas()
    d.arc(sc(5, 4, 19, 18), 180, 360, fill=RED, width=int(3.2 * S))
    rr(d, (5, 11, 8.4, 17), 1.6, RED)
    rr(d, (15.6, 11, 19, 17), 1.6, RED)
    rr(d, (5, 16.2, 8.4, 19.5), 1.6, SLATE)
    rr(d, (15.6, 16.2, 19, 19.5), 1.6, SLATE)
    return img

def i_link():
    img, d = canvas()
    ln(d, [(9.6, 14.4), (14.4, 9.6)], SKY, 1.9)
    d.arc(sc(2.6, 8.6, 12.6, 18.6), 20, 250, fill=SKY, width=int(2.1 * S))
    d.arc(sc(11.4, 5.4, 21.4, 15.4), 200, 430, fill=SKY, width=int(2.1 * S))
    return img

def i_play():
    img, d = canvas()
    ell(d, (2.5, 2.5, 21.5, 21.5), GREEN)
    poly(d, [(9.8, 7.9), (17.1, 12), (9.8, 16.1)], DARK)
    return img

def i_pause():
    img, d = canvas()
    ell(d, (2.5, 2.5, 21.5, 21.5), AMBER)
    rr(d, (8.6, 7.6, 11.2, 16.4), 0.9, DARK)
    rr(d, (12.8, 7.6, 15.4, 16.4), 0.9, DARK)
    return img

def i_stop():
    img, d = canvas()
    rr(d, (3, 3, 21, 21), 5, RED)
    rr(d, (8.6, 8.6, 15.4, 15.4), 1.4, DARK)
    return img

def i_trash():
    img, d = canvas()
    ln(d, [(5.5, 7.4), (18.5, 7.4)], RED, 2.0)
    rr(d, (9.4, 4.2, 14.6, 6.2), 0.8, RED)
    ln(d, [(7, 8.6), (8.1, 19.6)], RED, 2.0)
    ln(d, [(17, 8.6), (15.9, 19.6)], RED, 2.0)
    ln(d, [(8.1, 19.6), (15.9, 19.6)], RED, 2.0)
    ln(d, [(10.6, 10.8), (10.9, 17.4)], DARK, 1.3)
    ln(d, [(13.4, 10.8), (13.1, 17.4)], DARK, 1.3)
    return img

def i_columns():
    img, d = canvas()
    rr(d, (3, 4.4, 21, 19.6), 3, (255, 255, 255, 0), SKY, 1.9)
    ln(d, [(10, 5.2), (10, 18.8)], SKY, 1.7)
    ln(d, [(15, 5.2), (15, 18.8)], SKY, 1.7)
    return img

def i_gear():
    img, d = canvas()
    cx = cy = 12
    for i in range(8):
        a = math.radians(i * 45)
        ln(d, [(cx + 6.1 * math.cos(a), cy + 6.1 * math.sin(a)),
               (cx + 9.2 * math.cos(a), cy + 9.2 * math.sin(a))], SLATE, 3.0)
    ell(d, (5.4, 5.4, 18.6, 18.6), None, SLATE, 2.2)
    ell(d, (9.4, 9.4, 14.6, 14.6), SLATE)
    return img

def i_search():
    img, d = canvas()
    ell(d, (3.6, 3.6, 15.4, 15.4), None, SLATE, 2.2)
    ln(d, [(14.4, 14.4), (20, 20)], SLATE, 2.4)
    return img

def i_sun():
    img, d = canvas()
    ell(d, (7.6, 7.6, 16.4, 16.4), AMBER)
    for i in range(8):
        a = math.radians(i * 45)
        ln(d, [(12 + 8.2 * math.cos(a), 12 + 8.2 * math.sin(a)),
               (12 + 10.6 * math.cos(a), 12 + 10.6 * math.sin(a))], AMBER, 1.7)
    return img

def i_moon():
    img, d = canvas()
    ell(d, (4, 3.6, 20, 19.6), (129, 140, 248, 255))
    ell(d, (8.6, 1.4, 24.6, 17.4), (0, 0, 0, 0))  # recorte
    return img

def i_type():
    img, d = canvas()
    f = ImageFont.truetype(FONT_BOLD, int(13.5 * S))
    d.text((12 * S, 12 * S), "Aa", font=f, fill=(244, 114, 182, 255), anchor="mm")
    return img

def i_refresh():
    img, d = canvas()
    d.arc(sc(4, 4, 20, 20), 40, 320, fill=CYAN, width=int(2.2 * S))
    poly(d, [(17.4, 3.4), (20.6, 8.2), (15.0, 8.2)], CYAN)
    return img

def i_check():
    img, d = canvas()
    ell(d, (2.5, 2.5, 21.5, 21.5), GREEN2)
    ln(d, [(7.4, 12.3), (10.7, 15.6), (16.8, 8.8)], DARK, 2.3)
    return img

def i_recheck():
    img, d = canvas()
    d.arc(sc(4, 4, 20, 20), 90, 340, fill=PURPLE, width=int(2.2 * S))
    poly(d, [(15.4, 3.2), (20.4, 6.2), (15.4, 8.6)], PURPLE)
    ell(d, (9.4, 9.4, 14.6, 14.6), PURPLE)
    return img

def i_moving():
    img, d = canvas()
    poly(d, [(3, 8.2), (9.4, 8.2), (11.2, 10.6), (21, 10.6), (21, 19.4), (3, 19.4)], ORANGE)
    ln(d, [(15.6, 4.2), (15.6, 10.6)], INK, 1.8)
    poly(d, [(12.8, 8.0), (18.4, 8.0), (15.6, 11.4)], INK)
    return img

def i_queued():
    img, d = canvas()
    rr(d, (3.4, 5, 20.6, 8.2), 1.4, SKY)
    rr(d, (3.4, 10.4, 20.6, 13.6), 1.4, SKY)
    rr(d, (3.4, 15.8, 14.2, 19), 1.4, SKY)
    return img

def i_all():
    img, d = canvas()
    rr(d, (3.4, 3.4, 11, 11), 2, BLUE)
    rr(d, (13, 3.4, 20.6, 11), 2, (96, 165, 250, 170))
    rr(d, (3.4, 13, 11, 20.6), 2, (96, 165, 250, 170))
    rr(d, (13, 13, 20.6, 20.6), 2, (96, 165, 250, 100))
    return img

def i_down():
    img, d = canvas()
    ln(d, [(12, 4.2), (12, 15.6)], BLUE, 2.6)
    poly(d, [(6.6, 11.6), (17.4, 11.6), (12, 18.4)], BLUE)
    rr(d, (4, 20, 20, 21.6), 0.8, (59, 130, 246, 150))
    return img

def i_up():
    img, d = canvas()
    ln(d, [(12, 19.8), (12, 8.4)], GREEN, 2.6)
    poly(d, [(6.6, 12.4), (17.4, 12.4), (12, 5.6)], GREEN)
    rr(d, (4, 2.4, 20, 4.0), 0.8, (34, 197, 94, 150))
    return img

def i_active():
    img, d = canvas()
    ell(d, (2.5, 2.5, 21.5, 21.5), CYAN)
    ln(d, [(5.6, 12), (9.2, 12), (11.4, 7.6), (14.2, 16.4), (16.2, 12), (18.4, 12)], DARK, 1.9)
    return img

def i_inactive():
    img, d = canvas()
    ell(d, (2.5, 2.5, 21.5, 21.5), None, SLATE, 2.0)
    ln(d, [(7.6, 12), (16.4, 12)], SLATE, 2.2)
    return img

def i_stalled():
    img, d = canvas()
    poly(d, [(12, 3.4), (22, 20.6), (2, 20.6)], AMBER)
    ln(d, [(12, 8.6), (12, 14.4)], INK, 2.1)
    ell(d, (11.1, 16.2, 12.9, 18.0), INK)
    return img

def i_error():
    img, d = canvas()
    ell(d, (2.5, 2.5, 21.5, 21.5), RED)
    ln(d, [(8.6, 8.6), (15.4, 15.4)], DARK, 2.3)
    ln(d, [(15.4, 8.6), (8.6, 15.4)], DARK, 2.3)
    return img

def i_category():
    img, d = canvas()
    poly(d, [(2.6, 7.2), (9.4, 7.2), (11.3, 9.6), (21.4, 9.6), (21.4, 19.4), (2.6, 19.4)], ORANGE)
    poly(d, [(2.6, 7.2), (2.6, 5.0), (8.2, 5.0), (9.6, 6.6)], (251, 146, 60, 200))
    return img

def i_tag():
    img, d = canvas()
    poly(d, [(3.2, 12.4), (12.4, 3.2), (20.8, 3.2), (20.8, 11.6), (11.6, 20.8)], TEAL)
    ell(d, (15.2, 6.6, 18.0, 9.4), INK)
    return img

def i_tracker():
    img, d = canvas()
    ell(d, (3.6, 4.8, 20.4, 19.2), None, SKY, 1.7)
    ell(d, (9.6, 4.8, 14.4, 19.2), None, (56, 189, 248, 120), 1.2)
    ln(d, [(4.2, 12), (19.8, 12)], (56, 189, 248, 120), 1.2)
    return img

def i_disk():
    img, d = canvas()
    rr(d, (2.8, 6.2, 21.2, 17.8), 2.6, (255, 255, 255, 0), AMBER, 1.9)
    ln(d, [(6.4, 10), (12.4, 10)], AMBER, 1.6)
    ell(d, (15.4, 12.6, 18.0, 15.2), AMBER)
    return img

def i_dht():
    img, d = canvas()
    ln(d, [(10.4, 10.4), (6.4, 7.6), ], PURPLE, 1.2)
    ln(d, [(13.6, 10.4), (17.6, 7.6)], PURPLE, 1.2)
    ln(d, [(10.4, 13.6), (6.4, 16.4)], PURPLE, 1.2)
    ln(d, [(13.6, 13.6), (17.6, 16.4)], PURPLE, 1.2)
    for c in [(12, 12), (5, 6.6), (19, 6.6), (5, 18), (19, 18)]:
        ell(d, (c[0] - 2.1, c[1] - 2.1, c[0] + 2.1, c[1] + 2.1), PURPLE)
    return img

def i_net():
    img, d = canvas()
    ell(d, (3.2, 3.2, 20.8, 20.8), None, SKY, 1.7)
    ell(d, (7.2, 3.2, 16.8, 20.8), None, (56, 189, 248, 150), 1.2)
    ln(d, [(3.6, 12), (20.4, 12)], (56, 189, 248, 150), 1.2)
    return img

def i_speed_down():
    img, d = canvas()
    ln(d, [(12, 3.6), (12, 14.8)], BLUE, 2.4)
    poly(d, [(7, 11.4), (17, 11.4), (12, 17.6)], BLUE)
    rr(d, (4, 19.4, 20, 21), 0.8, (59, 130, 246, 120))
    return img

def i_speed_up():
    img, d = canvas()
    ln(d, [(12, 20.4), (12, 9.2)], GREEN, 2.4)
    poly(d, [(7, 12.6), (17, 12.6), (12, 6.4)], GREEN)
    rr(d, (4, 3, 20, 4.6), 0.8, (34, 197, 94, 120))
    return img

def i_folder():
    img, d = canvas()
    poly(d, [(2.6, 6.6), (9.6, 6.6), (11.5, 9.0), (21.4, 9.0), (21.4, 19.4), (2.6, 19.4)], (250, 204, 21, 255))
    return img

def i_copy():
    img, d = canvas()
    rr(d, (3.4, 3.4, 14.6, 14.6), 2.4, (255, 255, 255, 0), SKY, 1.9)
    rr(d, (9.4, 9.4, 20.6, 20.6), 2.4, (56, 189, 248, 40), SKY, 1.9)
    return img

def i_force():
    img, d = canvas()
    poly(d, [(5.2, 6.0), (13.4, 12), (5.2, 18.0)], (250, 204, 21, 255))
    poly(d, [(12.0, 6.0), (20.2, 12), (12.0, 18.0)], (250, 204, 21, 255))
    return img

def i_seq():
    img, d = canvas()
    for i, x in enumerate([5.4, 10.4, 15.4, 20.0]):
        rr(d, (x - 1.6, 4.6, x + 1.6, 19.4), 1.2, (250, 204, 21, 255 - i * 40))
    return img

def i_limit():
    img, d = canvas()
    ell(d, (2.6, 2.6, 21.4, 21.4), None, AMBER, 1.8)
    ln(d, [(8.4, 8.4), (15.6, 15.6)], AMBER, 2.0)
    ln(d, [(12, 12), (17.2, 6.8)], AMBER, 2.0)
    return img

def i_alt():
    img, d = canvas()
    ell(d, (2.6, 11.4, 11.4, 20.2), (56, 189, 248, 220))
    ell(d, (12.6, 3.8, 21.4, 12.6), (250, 204, 21, 255))
    return img

def i_server():
    img, d = canvas()
    rr(d, (2.8, 4.2, 21.2, 10.6), 1.8, (255, 255, 255, 0), SLATE, 1.7)
    rr(d, (2.8, 13.4, 21.2, 19.8), 1.8, (255, 255, 255, 0), SLATE, 1.7)
    ell(d, (6.0, 6.6, 7.8, 8.4), GREEN)
    ell(d, (6.0, 15.8, 7.8, 17.6), GREEN)
    return img

def i_key():
    img, d = canvas()
    ell(d, (3.0, 8.6, 10.2, 15.8), None, AMBER, 1.9)
    ln(d, [(9.6, 12.2), (20.8, 12.2)], AMBER, 1.9)
    ln(d, [(17.2, 12.2), (17.2, 15.4)], AMBER, 1.7)
    ln(d, [(20.2, 12.2), (20.2, 15.0)], AMBER, 1.7)
    return img

def i_lock():
    img, d = canvas()
    rr(d, (4.6, 10.4, 19.4, 20.4), 2.4, (250, 204, 21, 255))
    d.arc(sc(7.6, 4.0, 16.4, 13.6), 180, 360, fill=(250, 204, 21, 255), width=int(1.9 * S))
    ell(d, (10.9, 13.6, 13.1, 15.8), INK)
    return img

def i_info():
    img, d = canvas()
    ell(d, (2.6, 2.6, 21.4, 21.4), None, BLUE, 1.9)
    ell(d, (11.1, 6.2, 12.9, 8.0), BLUE)
    ln(d, [(12, 10.4), (12, 17.2)], BLUE, 2.2)
    return img

def i_peers():
    img, d = canvas()
    ell(d, (2.6, 6.4, 9.4, 13.2), PURPLE)
    ell(d, (14.6, 6.4, 21.4, 13.2), (168, 85, 247, 170))
    d.arc(sc(1.6, 12.4, 10.4, 21.2), 180, 360, fill=PURPLE, width=int(2.0 * S))
    d.arc(sc(13.6, 12.4, 22.4, 21.2), 180, 360, fill=(168, 85, 247, 170), width=int(2.0 * S))
    return img

def i_files():
    img, d = canvas()
    rr(d, (2.8, 6.4, 15.2, 21.2), 2.0, (255, 255, 255, 0), ORANGE, 1.7)
    rr(d, (8.8, 2.8, 21.2, 17.6), 2.0, (251, 146, 60, 45), ORANGE, 1.7)
    ln(d, [(12.4, 7.4), (17.6, 7.4)], ORANGE, 1.4)
    ln(d, [(12.4, 11.0), (17.6, 11.0)], ORANGE, 1.4)
    return img

def i_graph():
    img, d = canvas()
    ln(d, [(3.4, 20.2), (20.6, 20.2)], (148, 163, 184, 160), 1.4)
    ln(d, [(5.2, 16.4), (9.2, 12.4), (12.8, 15.0), (19.2, 6.4)], GREEN, 2.2)
    ell(d, (18.2, 5.4, 20.2, 7.4), GREEN)
    return img

def i_settings_dots():
    img, d = canvas()
    for y in (6.6, 12, 17.4):
        ell(d, (3.4, y - 1.8, 7.0, y + 1.8), SLATE)
        ln(d, [(9.2, y), (20.6, y)], SLATE, 1.8)
    return img

def i_close():
    img, d = canvas()
    ln(d, [(6.6, 6.6), (17.4, 17.4)], SLATE, 2.2)
    ln(d, [(17.4, 6.6), (6.6, 17.4)], SLATE, 2.2)
    return img

def i_plus():
    img, d = canvas()
    ln(d, [(12, 4.8), (12, 19.2)], GREEN, 2.4)
    ln(d, [(4.8, 12), (19.2, 12)], GREEN, 2.4)
    return img

def i_edit():
    img, d = canvas()
    ln(d, [(5.0, 19.0), (7.4, 13.2), (17.2, 3.4)], SKY, 2.0)
    poly(d, [(7.4, 13.2), (17.2, 3.4), (19.4, 5.6), (9.6, 15.4)], SKY)
    return img


SET = {
    "add": i_add, "magnet": i_magnet, "link": i_link, "play": i_play, "pause": i_pause,
    "stop": i_stop, "trash": i_trash, "columns": i_columns, "gear": i_gear, "search": i_search,
    "sun": i_sun, "moon": i_moon, "type": i_type, "refresh": i_refresh, "check": i_check,
    "recheck": i_recheck, "moving": i_moving, "queued": i_queued, "all": i_all, "down": i_down,
    "up": i_up, "active": i_active, "inactive": i_inactive, "stalled": i_stalled, "error": i_error,
    "category": i_category, "tag": i_tag, "tracker": i_tracker, "disk": i_disk, "dht": i_dht,
    "net": i_net, "speed_down": i_speed_down, "speed_up": i_speed_up, "folder": i_folder,
    "copy": i_copy, "force": i_force, "seq": i_seq, "limit": i_limit, "alt": i_alt,
    "server": i_server, "key": i_key, "lock": i_lock, "info": i_info, "peers": i_peers,
    "files": i_files, "graph": i_graph, "settings": i_settings_dots, "close": i_close,
    "plus": i_plus, "edit": i_edit,
}

for name, fn in SET.items():
    save(fn(), name)
print("iconos:", len(SET))


# ---------- icono de la aplicación ----------
def app_icon(size=1024):
    base = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(base)
    r = int(size * 0.235)
    # fondo con degradado vertical
    grad = Image.new("RGB", (1, size))
    top, bot = (12, 20, 36), (22, 42, 64)
    for y in range(size):
        t = y / (size - 1)
        grad.putpixel((0, y), tuple(int(top[i] + (bot[i] - top[i]) * t) for i in range(3)))
    grad = grad.resize((size, size))
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, size - 1, size - 1], radius=r, fill=255)
    base.paste(grad, (0, 0), mask)

    d = ImageDraw.Draw(base)
    # borde interior sutil
    d.rounded_rectangle([size*0.012, size*0.012, size*0.988, size*0.988], radius=r,
                        outline=(255, 255, 255, 26), width=max(2, size // 256))

    # glifo: flecha de descarga + bandeja (una sola pieza, sin costuras)
    glyph = Image.new("L", (size, size), 0)
    g = ImageDraw.Draw(glyph)
    cx = size / 2
    half_stem = size * 0.052
    top = size * 0.225
    head_top = size * 0.545
    half_head = size * 0.185
    tip = size * 0.765
    g.polygon([(cx - half_stem, top), (cx + half_stem, top),
               (cx + half_stem, head_top), (cx + half_head, head_top),
               (cx, tip), (cx - half_head, head_top),
               (cx - half_stem, head_top)], fill=255)
    # tapa superior redondeada
    g.ellipse([cx - half_stem, top - half_stem, cx + half_stem, top + half_stem], fill=255)
    # bandeja
    tray_w = size * 0.50
    tray_h = size * 0.072
    g.rounded_rectangle([cx - tray_w/2, size*0.815, cx + tray_w/2, size*0.815 + tray_h],
                        radius=tray_h/2, fill=255)

    # degradado cian -> verde a través del glifo
    gl = Image.new("RGB", (1, size))
    c1, c2 = (34, 211, 238), (52, 211, 153)
    for y in range(size):
        t = y / (size - 1)
        gl.putpixel((0, y), tuple(int(c1[i] + (c2[i] - c1[i]) * t) for i in range(3)))
    gl = gl.resize((size, size))

    glow = glyph.filter(ImageFilter.GaussianBlur(size * 0.02)).point(lambda v: int(v * 0.45))
    glow_col = Image.new("RGBA", (size, size), (34, 211, 238, 0))
    glow_col.putalpha(glow.point(lambda v: int(v * 0.55)))
    base = Image.alpha_composite(base, glow_col)
    base.paste(gl, (0, 0), glyph)
    return base


big = app_icon(1024)
os.makedirs(os.path.join(OUT, "icon"), exist_ok=True)
big.resize((256, 256), Image.LANCZOS).save(os.path.join(OUT, "icon", "icon-256.png"))
big.resize((512, 512), Image.LANCZOS).save(os.path.join(OUT, "icon", "icon-512.png"))
# RGBA crudo para el icono de ventana en Windows (winit/tao)
raw = big.resize((256, 256), Image.LANCZOS).convert("RGBA").tobytes()
open(os.path.join(OUT, "icon", "icon-256.rgba"), "wb").write(raw)
# .ico multi-resolución
sizes = [(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)]
big.save(os.path.join(OUT, "icon", "torrentio.ico"), sizes=sizes)
print("app icon ok")
