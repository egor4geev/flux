#!/usr/bin/env python3
"""How the window of Flux's disk image looks, written without Finder (CI has nobody to drag icons):

    scripts/dmg/layout.py <mounted volume> [--check]

The volume holds Flux.app, a shortcut to Applications, .background/background.tiff and
.VolumeIcon.icns already. Writes its .DS_Store — the window's size, large icons on their places,
the picture under them — and marks the volume as one with an icon of its own. `--check` reads a
.DS_Store back and prints what Finder will find in it.

A .DS_Store is a file of blocks with a B-tree of records in them; ours fits in one leaf. The picture
is named twice, as Finder does: by an alias record and by a bookmark.
"""

import ctypes
import os
import plistlib
import struct
import subprocess
import sys

# The window's inside in points; the title bar comes on top of it. The picture is larger than the
# window: a system with another title bar shows a little more or less of what is under the island.
WIDTH, HEIGHT, TITLE_BAR = 660, 400, 28
ICON, TEXT = 128, 13
PLACES = {"Flux.app": (172, 190), "Applications": (488, 190)}
# Whoever shows hidden files finds these below the picture.
HIDDEN = {".background": 100, ".VolumeIcon.icns": 230, ".DS_Store": 360, ".fseventsd": 490, ".Trashes": 620}
HIDDEN_ROW = 700
PICTURE = ".background/background.tiff"

# Seconds between 1904, where the Mac's old dates begin, and 1970.
MAC_EPOCH = 2082844800


def alias(volume, path):
    """An alias record (version 2) to `path`, a file in a folder of the mounted `volume`."""
    file, folder, root = os.stat(path), os.stat(os.path.dirname(path)), os.stat(volume)
    name, folder_name = os.path.basename(path), os.path.basename(os.path.dirname(path))
    label = os.path.basename(volume)
    born, volume_born = (int(s.st_birthtime) + MAC_EPOCH for s in (file, root))

    def pascal(text, size):
        data = text.encode()
        assert len(data) < size, text
        return bytes([len(data)]) + data.ljust(size - 1, b"\0")

    def tagged(tag, data):
        return struct.pack(">hh", tag, len(data)) + data + b"\0" * (len(data) % 2)

    def unicode(text):
        return struct.pack(">h", len(text)) + text.encode("utf-16-be")

    record = struct.pack(
        ">h28sI2shI64sII4s4shhI2s10s",
        0,  # a file
        pascal(label, 28),
        volume_born,
        b"H+",
        5,  # an ejectable disk
        folder.st_ino,
        pascal(name, 64),
        file.st_ino,
        born,
        b"\0" * 4,
        b"\0" * 4,
        -1,  # no steps up or down: the path is from the volume's root
        -1,
        0,
        b"\0" * 2,
        b"\0" * 10,
    )
    record += tagged(0, folder_name.encode())
    record += tagged(16, struct.pack(">Q", volume_born << 16)) + tagged(17, struct.pack(">Q", born << 16))
    record += tagged(1, struct.pack(">I", folder.st_ino))
    record += tagged(2, f"{label}:{folder_name}:\0{name}".encode())
    record += tagged(14, unicode(name)) + tagged(15, unicode(label))
    record += tagged(18, f"/{folder_name}/{name}".encode()) + tagged(19, volume.encode())
    record += struct.pack(">hh", -1, 0)
    return struct.pack(">4shh", b"\0" * 4, 8 + len(record), 2) + record


def bookmark(path):
    """A bookmark of `path`, as the system makes it."""
    cf = ctypes.CDLL("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
    pointer, size = ctypes.c_void_p, ctypes.c_long
    url_of, data_of = cf.CFURLCreateFromFileSystemRepresentation, cf.CFURLCreateBookmarkData
    url_of.restype, url_of.argtypes = pointer, [pointer, ctypes.c_char_p, size, ctypes.c_bool]
    data_of.restype = pointer
    data_of.argtypes = [pointer, pointer, ctypes.c_ulong, pointer, pointer, pointer]
    cf.CFDataGetLength.restype, cf.CFDataGetLength.argtypes = size, [pointer]
    cf.CFDataGetBytePtr.restype, cf.CFDataGetBytePtr.argtypes = pointer, [pointer]
    raw = os.fsencode(path)
    data = data_of(None, url_of(None, raw, len(raw), False), 0, None, None, None)
    if not data:
        raise SystemExit(f"error: no bookmark of {path}")
    return ctypes.string_at(cf.CFDataGetBytePtr(data), cf.CFDataGetLength(data))


def records(volume):
    """What the .DS_Store says: `(file, what, type, value)`, in the order of the tree."""
    window = {
        "ContainerShowSidebar": False,
        "PreviewPaneVisibility": False,
        "ShowPathbar": False,
        "ShowSidebar": False,
        "ShowStatusBar": False,
        "ShowTabView": False,
        "ShowToolbar": False,
        "SidebarWidth": 0,
        "WindowBounds": f"{{{{200, 160}}, {{{WIDTH}, {HEIGHT + TITLE_BAR}}}}}",
    }
    picture = os.path.join(volume, PICTURE)
    icons = {
        "arrangeBy": "none",
        "backgroundColorBlue": 1.0,
        "backgroundColorGreen": 1.0,
        "backgroundColorRed": 1.0,
        "backgroundImageAlias": alias(volume, picture),
        "backgroundType": 2,
        "gridOffsetX": 0.0,
        "gridOffsetY": 0.0,
        "gridSpacing": 100.0,
        "iconSize": float(ICON),
        "labelOnBottom": True,
        "scrollPositionX": 0.0,
        "scrollPositionY": 0.0,
        "showIconPreview": False,
        "showItemInfo": False,
        "textSize": float(TEXT),
        "viewOptionsVersion": 1,
    }

    def blob(value):
        data = value if isinstance(value, bytes) else plistlib.dumps(value, fmt=plistlib.FMT_BINARY)
        return struct.pack(">I", len(data)) + data

    found = [
        (".", b"bwsp", b"blob", blob(window)),
        (".", b"icvl", b"type", b"icnv"),
        (".", b"icvp", b"blob", blob(icons)),
        (".", b"pBBk", b"blob", blob(bookmark(picture))),
        (".", b"vSrn", b"long", struct.pack(">I", 1)),
    ]
    places = dict(PLACES, **{name: (x, HIDDEN_ROW) for name, x in HIDDEN.items()})
    for name, (x, y) in places.items():
        found.append((name, b"Iloc", b"blob", blob(struct.pack(">IIIHH", x, y, 0xFFFFFFFF, 0xFFFF, 0))))
    return sorted(found, key=lambda record: (record[0].lower(), record[1]))


def ds_store(found):
    """The file: a header, then blocks. Places in it are counted from its fourth byte."""
    leaf = struct.pack(">II", 0, len(found))
    for name, what, kind, value in found:
        leaf += struct.pack(">I", len(name)) + name.encode("utf-16-be") + what + kind + value
    # The blocks are powers of two: the tree's description at 32, the allocator's own at 2048, the
    # leaf at 4096. What they leave is listed as free.
    page = 4096
    if len(leaf) > page:
        raise SystemExit(f"error: {len(leaf)} bytes of records don't fit in a page of {page}")
    tree = struct.pack(">IIIII", 2, 0, len(found), 1, page)
    blocks = [2048 | 11, 32 | 5, 4096 | 12]
    own = struct.pack(">II", len(blocks), 0)
    own += b"".join(struct.pack(">I", block) for block in blocks).ljust(256 * 4, b"\0")
    own += struct.pack(">IB4sI", 1, 4, b"DSDB", 1)
    for power in range(32):
        free = [1 << power] if 6 <= power <= 10 or 13 <= power <= 30 else []
        own += struct.pack(f">I{len(free)}I", len(free), *free)
    unknown = bytes.fromhex("0000100c 00000087 0000200b 00000000")
    head = struct.pack(">I4sIII", 1, b"Bud1", 2048, 2048, 2048) + unknown
    file = bytearray(4 + 4096 + page)
    file[: len(head)] = head
    for place, data in ((32, tree), (2048, own), (4096, leaf)):
        file[4 + place : 4 + place + len(data)] = data
    return bytes(file)


def read(data):
    """The records of a .DS_Store whose tree is one leaf: `{(file, what): value}`."""
    _, magic, own, _, _ = struct.unpack(">I4sIII", data[:20])
    assert magic == b"Bud1", "not a .DS_Store"
    block = lambda number: struct.unpack(">I", data[4 + own + 8 + number * 4 :][:4])[0] & ~31
    tree = struct.unpack(">I", data[4 + own + 8 + 256 * 4 + 9 :][:4])[0]
    leaf, levels, count = struct.unpack(">III", data[4 + block(tree) :][:12])
    assert levels == 0, "more than one leaf"
    at, found = 4 + block(leaf) + 8, {}
    for _ in range(count):
        length = struct.unpack(">I", data[at : at + 4])[0] * 2
        name = data[at + 4 : at + 4 + length].decode("utf-16-be")
        at += 4 + length
        what, kind = data[at : at + 4].decode(), data[at + 4 : at + 8]
        at += 8
        size = 4
        if kind == b"blob":
            size = struct.unpack(">I", data[at : at + 4])[0]
            at += 4
        value = data[at : at + size]
        found[name, what] = plistlib.loads(value) if value[:6] == b"bplist" else value
        at += size
    return found


def main():
    if len(sys.argv) not in (2, 3):
        raise SystemExit(__doc__)
    volume = os.path.realpath(sys.argv[1])
    store = os.path.join(volume, ".DS_Store")
    if sys.argv[2:] == ["--check"]:
        found = read(open(store, "rb").read())
        for (name, what), value in found.items():
            if what == "Iloc":
                value = struct.unpack(">II", value[:8])
            elif isinstance(value, bytes):
                value = f"{len(value)} bytes" if len(value) > 4 else value
            elif "backgroundImageAlias" in value:
                value = {k: v if not isinstance(v, bytes) else f"{len(v)} bytes" for k, v in value.items()}
            print(f"{name:18} {what} {value}")
        for name in PLACES:
            assert os.path.exists(os.path.join(volume, name)) and (name, "Iloc") in found, name
        assert os.path.isfile(os.path.join(volume, PICTURE)), PICTURE
        return
    with open(store, "wb") as file:
        file.write(ds_store(records(volume)))
    # "Has a custom icon" among the flags of the volume's root folder: Finder takes .VolumeIcon.icns.
    flags = "00" * 8 + "0400" + "00" * 22
    subprocess.run(["xattr", "-wx", "com.apple.FinderInfo", flags, volume], check=True)


if __name__ == "__main__":
    main()
