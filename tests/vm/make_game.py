"""A made-up stand-in for DDLC: three Ren'Py 3.0 archives with blank pictures. No game files."""
import os, pickle, struct, sys, zlib

def png():
    chunk = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(bytes(5))) + chunk(b"IEND", b"")

def rpa(path, files):
    key, header, data, index = 0x1234, 34, b"", {}
    for name, body in files.items():
        index[name] = [((header + len(data)) ^ key, len(body) ^ key, b"")]
        data += body
    with open(path, "wb") as f:
        f.write(b"RPA-3.0 %016x %08x\n" % (header + len(data), key) + data + zlib.compress(pickle.dumps(index, 2)))

game = os.path.join(sys.argv[1], "game")
os.makedirs(game, exist_ok=True)
font = open(r"C:\Windows\Fonts\arial.ttf", "rb").read()
rpa(os.path.join(game, "images.rpa"), {**{f"images/{c}/1l.png": png() for c in ("monika", "yuri", "natsuki", "sayori")},
                               **{f"gui/{n}.png": png() for n in ("textbox", "frame", "namebox", "button/choice_idle_background", "button/choice_hover_background")}})
rpa(os.path.join(game, "audio.rpa"), {"bgm/1.ogg": b"x", "sfx/select.ogg": b"x"})
rpa(os.path.join(game, "fonts.rpa"), {"gui/font/Aller_Rg.ttf": font})
