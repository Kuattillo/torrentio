#!/usr/bin/env python3
"""Descarga las banderas (20x15 px) y genera src/flags.rs con los bytes embebidos."""
import os, sys, urllib.request, concurrent.futures

OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "flags")
os.makedirs(OUT, exist_ok=True)

CODES = """AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ
BR BS BT BV BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ
EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY
HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP KE KG KH KI KM KN KP KR KW KY KZ LA
LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY
MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS
RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TF TG TH TJ TK TL TM
TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS YE YT ZA ZM ZW""".split()

def fetch(code):
    path = os.path.join(OUT, f"{code.lower()}.png")
    if os.path.exists(path) and os.path.getsize(path) > 50:
        return code, True
    url = f"https://flagcdn.com/w40/{code.lower()}.png"
    try:
        with urllib.request.urlopen(url, timeout=15) as r:
            data = r.read()
        if len(data) > 50:
            open(path, "wb").write(data)
            return code, True
    except Exception as e:
        return code, False
    return code, False

ok = []
with concurrent.futures.ThreadPoolExecutor(max_workers=12) as ex:
    for code, success in ex.map(fetch, CODES):
        if success:
            ok.append(code)

ok.sort()
lines = [
    "// Generado por tools/fetch_flags.py — no editar a mano.",
    "macro_rules! flag_table {",
    "    ($($code:literal => $file:literal),* $(,)?) => {",
    "        pub static FLAGS: &[(&str, &[u8])] = &[$(",
    "            ($code, include_bytes!(concat!(\"../assets/flags/\", $file, \".png\"))),",
    "        )*];",
    "    };",
    "}",
    "flag_table! {",
]
for code in ok:
    lines.append(f'    "{code}" => "{code.lower()}",')
lines.append("}")
lines.append("")
lines.append("/// Código ISO-3166-1 alpha-2 en mayúsculas a partir del texto del API.")
lines.append("pub fn normalize(code: &str) -> Option<&'static str> {")
lines.append("    let up = code.trim().to_ascii_uppercase();")
lines.append("    FLAGS.iter().map(|(c, _)| *c).find(|c| *c == up.as_str())")
lines.append("}")
lines.append("")
open(os.path.join(os.path.dirname(__file__), "..", "src", "flags.rs"), "w").write("\n".join(lines))
print(f"banderas: {len(ok)} de {len(CODES)}")
