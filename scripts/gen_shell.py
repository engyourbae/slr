#!/usr/bin/env python3
"""Mengubah markup index.html lama menjadi komponen Leptos (src/ui/shell.rs).
Dipakai sekali untuk menjamin struktur DOM, class, dan id identik 1:1.
Setelah ini src/ui/shell.rs adalah sumber kebenaran (diedit tangan). Jalankan ulang hanya bila ingin regenerasi.
Pemakaian: python3 scripts/gen_shell.py ../SyncLutio-main/index.html > src/ui/shell.rs"""
import sys, re
from html.parser import HTMLParser

VOID = {"input", "br", "img", "hr", "meta", "link"}

class Node:
    def __init__(self, tag, attrs):
        self.tag, self.attrs, self.kids = tag, attrs, []   # kids: Node | str

class P(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.root = Node("#root", [])
        self.st = [self.root]
    def handle_starttag(self, tag, attrs):
        n = Node(tag, attrs); self.st[-1].kids.append(n)
        if tag not in VOID: self.st.append(n)
    def handle_startendtag(self, tag, attrs):
        self.st[-1].kids.append(Node(tag, attrs))
    def handle_endtag(self, tag):
        if tag in VOID: return
        for i in range(len(self.st) - 1, 0, -1):
            if self.st[i].tag == tag:
                del self.st[i:]; break
    def handle_data(self, d):
        self.st[-1].kids.append(d)

src = open(sys.argv[1], encoding="utf-8").read()
body = src[src.index("<body>") + 6: src.rindex("</body>")]
p = P(); p.feed(body)

def esc(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'

def ser(n):
    """Serialisasi anak svg menjadi string HTML (untuk inner_html)."""
    if isinstance(n, str): return n.replace("&", "&amp;").replace("<", "&lt;")
    a = "".join(f' {CASE.get(k, k)}="{(v or "").replace(chr(34), "&quot;")}"' for k, v in n.attrs)
    if not n.kids: return f"<{n.tag}{a}/>"
    return f"<{n.tag}{a}>" + "".join(ser(k) for k in n.kids) + f"</{n.tag}>"

def rawstr(s):
    h = "#"
    while ('"' + h) in s: h += "#"
    return f'r{h}"{s}"{h}'

BOOL = {"hidden", "multiple", "muted", "playsinline", "disabled", "checked"}
CASE = {"viewbox": "viewBox", "preserveaspectratio": "preserveAspectRatio"}  # html.parser menurunkan huruf atribut

# override reaktif: id -> {attr: ekspresi Rust}; handler: id -> [potongan atribut]
OVR = {
    "view-home": {"hidden": "move || route.get() != Route::Home"},
    "view-wait": {"hidden": "move || route.get() != Route::Wait"},
    "view-room": {"hidden": "move || route.get() != Route::Room"},
    "foot-safe": {"hidden": "move || route.get() != Route::Home"},
    "btn-leave-top": {"hidden": "move || route.get() != Route::Room"},
    "tab-host": {"aria-selected": 'move || (tab.get() == Tab::Host).to_string()'},
    "tab-join": {"aria-selected": 'move || (tab.get() == Tab::Join).to_string()'},
    "pane-host": {"hidden": "move || tab.get() != Tab::Host"},
    "pane-join": {"hidden": "move || tab.get() != Tab::Join"},
}
ON = {
    "tab-host": ["on:click=move |_| tab.set(Tab::Host)"],
    "tab-join": ["on:click=move |_| tab.set(Tab::Join)"],
}
TEXT = {"ver": 'concat!("v", env!("CARGO_PKG_VERSION"))'}

def emit(n, ind):
    pad = "    " * ind
    if isinstance(n, str):
        t = re.sub(r"\s+", " ", n)
        if not t.strip(): return []
        return [pad + esc(t)]
    attrs = dict(n.attrs)
    nid = attrs.get("id")
    parts = []
    ov = OVR.get(nid, {})
    done = set()
    for k, v in n.attrs:
        k = CASE.get(k, k)
        if k in ov:
            parts.append(f"{k}={ov[k]}"); done.add(k); continue
        if k in BOOL and v is None:
            parts.append(f"{k}=true"); continue
        parts.append(f'{k}={esc(v if v is not None else "")}')
    for k, e in ov.items():
        if k not in done: parts.append(f"{k}={e}")
    parts += ON.get(nid, [])
    tag = n.tag
    head = f"<{tag}" + ("".join(" " + x for x in parts))
    if tag == "svg":
        inner = "".join(ser(k) for k in n.kids)
        return [pad + head + f" inner_html={rawstr(inner)}/>"]
    if nid in TEXT:
        return [pad + head + ">", pad + "    {" + TEXT[nid] + "}", pad + f"</{tag}>"]
    kids = [l for k in n.kids for l in emit(k, ind + 1)]
    if tag in VOID or not kids:
        return [pad + head + "/>"] if (tag in VOID or not kids) else []
    return [pad + head + ">"] + kids + [pad + f"</{tag}>"]

top = [k for k in p.root.kids if isinstance(k, Node)]
def by(pred): return [k for k in top if pred(k)]
def cls(k): return dict(k.attrs).get("class", "")
def idof(k): return dict(k.attrs).get("id", "")

skip = by(lambda k: k.tag == "a" and cls(k) == "skip")[0]
header = by(lambda k: k.tag == "header")[0]
main = by(lambda k: k.tag == "main")[0]
footer = by(lambda k: k.tag == "footer")[0]
dialogs = by(lambda k: k.tag == "dialog")
toasts = by(lambda k: idof(k) == "toasts")[0]
sections = {idof(k): k for k in main.kids if isinstance(k, Node) and k.tag == "section"}

def comp(name, nodes, doc):
    body = [l for k in nodes for l in emit(k, 2)]
    out = [f"/// {doc}", "#[component]", "#[allow(unused_variables)]", f"pub fn {name}() -> impl IntoView {{",
           "    let route = expect_context::<RwSignal<Route>>();",
           "    let tab = expect_context::<RwSignal<Tab>>();",
           "    view! {"] + body + ["    }", "}", ""]
    return "\n".join(out)

o = ["//! DIHASILKAN dari index.html lama oleh scripts/gen_shell.py, lalu diedit tangan.",
     "//! Struktur DOM, class, dan id sengaja 1:1 dengan versi JS supaya css/app.css bekerja tanpa diubah.",
     "use leptos::*;",
     "use crate::ui::state::{Route, Tab};", ""]
o.append(comp("SkipLink", [skip], "Tautan lewati ke konten."))
o.append(comp("Header", [header], "Bilah atas: merek, pill status, Pasang, Keluar, Pengaturan."))
o.append(comp("SkelView", [sections["skel"]], "Skeleton awal (tampil sampai app-ready)."))
o.append(comp("HomeView", [sections["view-home"]], "Beranda: hero, Mulai (tab), Kenapa aman (accordion)."))
o.append(comp("WaitView", [sections["view-wait"]], "Layar menunggu / menyambung dengan skeleton ruang."))
o.append(comp("RoomView", [sections["view-room"]], "Ruang: kode, QR, perangkat, kirim, riwayat."))
o.append(comp("Footer", [footer], "Kaki halaman."))
names = []
for d in dialogs:
    nm = "Dlg" + "".join(w.capitalize() for w in idof(d).split("-")[1:])
    names.append(nm)
    o.append(comp(nm, [d], f"Dialog #{idof(d)}."))
o.append(comp("Toasts", [toasts], "Wadah toast di tengah layar."))
o.append("/// Semua dialog berurutan seperti di HTML lama.")
o.append("#[component]\npub fn Dialogs() -> impl IntoView {\n    view! {\n" + "\n".join(f"        <{n}/>" for n in names) + "\n    }\n}\n")
print("\n".join(o))
