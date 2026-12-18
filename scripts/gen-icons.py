#!/usr/bin/env python3
"""flux icon generator: 16×16, single-colour (gpui supplies the colour). UI glyphs use a 1.5
stroke with round caps and joins; file types are recognisable glyphs (filled or stroked).

Source of the icon set: edit icons here, then
    python3 scripts/gen-icons.py crates/flux-app/assets/icons
Interface icons go there; a new one also needs a variant in `icons!`
(`crates/flux-app/src/base/icons.rs`). File types (`file-…`, but `file-plus`) belong to Flux's own set
of file icons, the bundled plugin `plugins/icons` (stage 8.3): they go to `plugins/icons/icons/`
without the `file-` prefix (or to the folder given second), and `icon-themes/flux.toml` there maps
files to them. To see the whole set: `swift scripts/icon-sheet.swift crates/flux-app/assets/icons
sheet.png [filter]` (64 px plus 16/32 px as in the tree). Rules: the wiki note "Iconography"."""
import sys, os

OUT = sys.argv[1]
# File types: Flux's own set of file icons, the bundled plugin.
FILE_TYPES = sys.argv[2] if len(sys.argv) > 2 else os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "..", "plugins", "icons", "icons")
S = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">'
F = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="#000">'
B = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">'

# Document outline with a folded corner: shared by file, file-code, file-text, file-plus,
# find-in-files.
DOC = '<path d="M9.25 1.75H4.75a1.5 1.5 0 0 0-1.5 1.5v9.5a1.5 1.5 0 0 0 1.5 1.5h6.5a1.5 1.5 0 0 0 1.5-1.5V5.25z"/><path d="M9.25 1.75v2.5a1 1 0 0 0 1 1h2.5"/>'

def knockout(shape, cut, sw="1.4"):
    """A filled shape with letters or signs cut out by a stroke (mask)."""
    return (B + '<defs><mask id="k" maskUnits="userSpaceOnUse" x="0" y="0" width="16" height="16">'
            '<rect width="16" height="16" fill="#fff"/>'
            f'<g fill="none" stroke="#000" stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round">{cut}</g>'
            f'</mask></defs><g mask="url(#k)" fill="#000">{shape}</g>')


def spark_silhouette():
    """The flux logo in one colour: six ribbon rays of different lengths with rounded tips and a
    dot in the middle — the same geometry as the colour logo (`scripts/gen-logo.py`, table `RAYS`;
    change them together), scaled 100 → 16."""
    import math
    k = 0.16
    spec = [(-96, 45), (-37, 35), (14, 42), (70, 33), (122, 44), (178, 36)]
    out = []
    for ang, length in spec:
        ax = (math.cos(math.radians(ang)), math.sin(math.radians(ang)))
        nx = (-ax[1], ax[0])
        L, base, tip = length * k, 17 * k, 9 * k
        p = lambda d, s: (8 + ax[0] * d + nx[0] * s, 8 + ax[1] * d + nx[1] * s)
        f = lambda q: f"{q[0]:.2f} {q[1]:.2f}"
        r = tip / 2
        out.append(f'<path d="M{f(p(0, base / 2))} L{f(p(L - r, r))} A{r:.2f} {r:.2f} 0 0 0 {f(p(L - r, -r))} L{f(p(0, -base / 2))}Z"/>')
    return "".join(out) + '<circle cx="8" cy="8" r="1.3"/>'

ICONS = {
  # ---------- Interface ----------
  "arrow-down": (S, '<path d="M8 2.75v10.5M3.75 9 8 13.25 12.25 9"/>'),
  "arrow-up": (S, '<path d="M8 13.25V2.75M3.75 7 8 2.75 12.25 7"/>'),
  "chevron-down": (S, '<path d="M4 6l4 4 4-4"/>'),
  "chevron-up": (S, '<path d="M4 10l4-4 4 4"/>'),
  "chevron-left": (S, '<path d="M10 4l-4 4 4 4"/>'),
  "chevron-right": (S, '<path d="M6 4l4 4-4 4"/>'),
  "close": (S, '<path d="M4 4l8 8M12 4l-8 8"/>'),
  "plus": (S, '<path d="M8 2.75v10.5M2.75 8h10.5"/>'),
  "file": (S, DOC),
  "file-plus": (S, DOC + '<path d="M8 7.75v4M6 9.75h4"/>'),
  "folder-plus": (S, '<path d="M1.75 4.25c0-.83.67-1.5 1.5-1.5h2.38c.4 0 .78.16 1.06.44L7.75 4.25h5c.83 0 1.5.67 1.5 1.5v6.5c0 .83-.67 1.5-1.5 1.5h-9.5c-.83 0-1.5-.67-1.5-1.5z"/><path d="M8 6.75v4.5M5.75 9h4.5"/>'),
  "project": (S, '<path d="M1.75 4.25c0-.83.67-1.5 1.5-1.5h2.38c.4 0 .78.16 1.06.44L7.75 4.25h5c.83 0 1.5.67 1.5 1.5v6.5c0 .83-.67 1.5-1.5 1.5h-9.5c-.83 0-1.5-.67-1.5-1.5z"/><path d="M1.75 6.75h12.5"/>'),
  "expand-all": (S, '<path d="M4.75 5.75 8 2.5l3.25 3.25M4.75 10.25 8 13.5l3.25-3.25M2.75 8h10.5"/>'),
  "collapse-all": (S, '<path d="M4.75 2.5 8 5.75l3.25-3.25M4.75 13.5 8 10.25l3.25 3.25M2.75 8h10.5"/>'),
  "search": (S, '<circle cx="7" cy="7" r="4.5"/><path d="M10.5 10.5l3.25 3.25"/>'),
  "find-in-files": (S, '<path d="M8.75 1.75h-4a1.5 1.5 0 0 0-1.5 1.5v9.5a1.5 1.5 0 0 0 1.5 1.5H6.5"/><path d="M8.75 1.75l4 4V6.5"/><circle cx="10" cy="10.25" r="2.5"/><path d="M11.85 12.1l1.9 1.9"/>'),
  "replace": (S, '<path d="M2.75 5.25h7a2.75 2.75 0 0 1 0 5.5h-5"/><path d="M6.75 8.25 4.25 10.75l2.5 2.5"/>'),
  "replace-all": (S, '<path d="M3.75 4.75h6.5a2.75 2.75 0 0 1 0 5.5H7.5"/><path d="M9.25 7.75 6.75 10.25l2.5 2.5M5.75 7.75 3.25 10.25l2.5 2.5"/>'),
  "case-sensitive": (S, '<path d="M1.75 12.25 4.5 4l2.75 8.25M2.65 9.5h3.7"/><circle cx="11.25" cy="10" r="2.25"/><path d="M13.5 7.75v4.5"/>'),
  # Voice / round-video speech-to-text button (`→A`): horizontal arrow pointing to capital A.
  "transcribe": (S, '<path d="M1.75 8h4.5M4.25 5.75 6.25 8 4.25 10.25M8.6 12.15 11.35 3.85l2.75 8.3M9.55 9.4h3.6"/>'),
  "whole-word": (S, '<circle cx="5" cy="8.25" r="2"/><path d="M7 6.25v4"/><path d="M9.25 3.5v6.75"/><circle cx="11.25" cy="8.25" r="2"/><path d="M1.75 11.75v1.5h12.5v-1.5"/>'),
  "regex": (S, '<path d="M11.25 2.5v6.5M8.4 4.1l5.7 3.3M14.1 4.1 8.4 7.4"/><rect x="2.5" y="10.25" width="3.25" height="3.25" rx=".75" fill="#000" stroke="none"/>'),
  "command": (S, '<path d="M6 6V4.25A1.75 1.75 0 1 0 4.25 6H6zm0 0h4m-4 0v4m4-4V4.25A1.75 1.75 0 1 1 11.75 6H10zm0 0v4m0 0h1.75A1.75 1.75 0 1 1 10 11.75V10zm0 0H6m0 0v1.75A1.75 1.75 0 1 1 4.25 10H6z"/>'),
  "sidebar": (S, '<rect x="1.75" y="2.75" width="12.5" height="10.5" rx="2"/><path d="M6.25 2.75v10.5M3.75 5.5h.5M3.75 7.75h.5"/>'),
  # Terminal splits: a window halved by a divider, side by side or one above another.
  "split-right": (S, '<rect x="1.75" y="2.75" width="12.5" height="10.5" rx="2"/><path d="M8 2.75v10.5"/>'),
  "split-down": (S, '<rect x="1.75" y="2.75" width="12.5" height="10.5" rx="2"/><path d="M1.75 8h12.5"/>'),
  # The Markdown editor's layouts (part 10.4), as JetBrains IDEs draw them: the text, the text and
  # its preview side by side, the preview (a rendered page: a heading bar and a picture).
  "layout-editor": (S, '<rect x="1.75" y="2.75" width="12.5" height="10.5" rx="2"/><path d="M4.5 6h5.5M4.5 8.5h7M4.5 11h4"/>'),
  "layout-split": (S, '<rect x="1.75" y="2.75" width="12.5" height="10.5" rx="2"/><path d="M8 2.75v10.5M4.25 6h1.5M4.25 8.5h1.5M4.25 11h1.5"/><path d="M10.25 6.25h1.75" stroke-width="2"/><path d="M10 11l.9-1.15.75.8.6-.6.75.95"/>'),
  "layout-preview": (S, '<rect x="1.75" y="2.75" width="12.5" height="10.5" rx="2"/><path d="M4.75 6h3" stroke-width="2"/><path d="M4.5 11l2.25-2.5 1.75 1.75 1.25-1.25 1.75 2"/><circle cx="11.25" cy="6" r=".9" fill="#000" stroke="none"/>'),
  "branch": (S, '<circle cx="4.75" cy="3.75" r="1.5"/><circle cx="4.75" cy="12.25" r="1.5"/><circle cx="11.25" cy="5.75" r="1.5"/><path d="M4.75 5.25v5.5M11.25 7.25c0 2.5-6.5 1.5-6.5 3.5"/>'),
  "clock": (S, '<circle cx="8" cy="8" r="6.25"/><path d="M8 4.75V8l2.25 1.5"/>'),
  # The field's panel of emoji, stickers and GIFs (FluxGram part 4).
  "smile": (S, '<circle cx="8" cy="8" r="6.25"/><path d="M5.5 9.5a3 3 0 0 0 5 0M6 6.25v.5M10 6.25v.5"/>'),
  "hash": (S, '<path d="M6.5 2.5 5.25 13.5M10.75 2.5 9.5 13.5M2.75 5.75h10.75M2.25 10.25H13"/>'),
  "warning": (S, '<path d="M7.13 2.5a1 1 0 0 1 1.74 0l5.55 9.75a1 1 0 0 1-.87 1.5H2.45a1 1 0 0 1-.87-1.5z"/><path d="M8 6.25v3"/><circle cx="8" cy="11.25" r=".4" fill="#000"/>'),
  "error": (S, '<circle cx="8" cy="8" r="6.25"/><path d="M5.75 5.75l4.5 4.5M10.25 5.75l-4.5 4.5"/>'),
  "info": (S, '<circle cx="8" cy="8" r="6.25"/><path d="M8 7.25v3.75"/><circle cx="8" cy="5" r=".4" fill="#000"/>'),
  # A light bulb: the context actions of ⌥↵ (quick fixes and intentions, as in JetBrains IDEs).
  "bulb": (S, '<path d="M5.75 11.25c0-1.6-2.5-2.6-2.5-5.25a4.75 4.75 0 0 1 9.5 0c0 2.65-2.5 3.65-2.5 5.25z"/><path d="M6.25 13.75h3.5"/>'),
  # Appearance and the catalog (stage 8.3): Settings → Appearance, light and dark themes, Install.
  "palette": (S, '<path d="M8 1.75a6.25 6.25 0 0 0 0 12.5c.85 0 1.45-.55 1.45-1.3 0-.4-.2-.7-.45-.95-.25-.3-.4-.55-.4-.95 0-.75.6-1.3 1.35-1.3h1.6A2.7 2.7 0 0 0 14.25 7c0-2.9-2.8-5.25-6.25-5.25z"/><circle cx="4.75" cy="7.6" r=".9" fill="#000" stroke="none"/><circle cx="6.5" cy="4.6" r=".9" fill="#000" stroke="none"/><circle cx="9.9" cy="4.75" r=".9" fill="#000" stroke="none"/>'),
  "sun": (S, '<circle cx="8" cy="8" r="2.75"/><path d="M8 1.5v1.25M8 13.25v1.25M1.5 8h1.25M13.25 8h1.25M3.4 3.4l.9.9M11.7 11.7l.9.9M3.4 12.6l.9-.9M11.7 4.3l.9-.9"/>'),
  "moon": (S, '<path d="M13.25 9.75A5.5 5.5 0 0 1 6.25 2.75a5.75 5.75 0 1 0 7 7z"/>'),
  "download": (S, '<path d="M8 2.25v7.5M4.75 6.5 8 9.75l3.25-3.25M2.75 10.75v1.5c0 .55.45 1 1 1h8.5c.55 0 1-.45 1-1v-1.5"/>'),
  "sparkle": (F, '<path d="M7 1.5c.42 3.15 1.35 4.08 4.5 4.5C8.35 6.42 7.42 7.35 7 10.5 6.58 7.35 5.65 6.42 2.5 6 5.65 5.58 6.58 4.65 7 1.5zM12 9c.24 1.75.75 2.26 2.5 2.5-1.75.24-2.26.75-2.5 2.5-.24-1.75-.75-2.26-2.5-2.5 1.75-.24 2.26-.75 2.5-2.5z"/>'),
  "settings": (S, '<path d="M6.85 1.75h2.3l.35 1.8 1.35.78 1.73-.6 1.15 2-1.38 1.2v1.54l1.38 1.2-1.15 2-1.73-.6-1.35.78-.35 1.8h-2.3l-.35-1.8-1.35-.78-1.73.6-1.15-2 1.38-1.2V6.73l-1.38-1.2 1.15-2 1.73.6 1.35-.78z"/><circle cx="8" cy="8" r="2"/>'),
  # Version control (stage 6).
  "commit": (S, '<circle cx="8" cy="8" r="2.5"/><path d="M1.75 8h3.75M10.5 8h3.75"/>'),
  "push": (S, '<path d="M8 13.25v-8M4.75 8.25 8 5l3.25 3.25M3.25 2.25h9.5"/>'),
  "rollback": (S, '<path d="M5.75 3.75 2.75 6.75l3 3M2.75 6.75h6.75a3.25 3.25 0 0 1 0 6.5H7"/>'),
  "diff": (S, '<path d="M2.75 5.25h10.5M10.5 2.5l2.75 2.75L10.5 8M13.25 10.75H2.75M5.5 8l-2.75 2.75L5.5 13.5"/>'),
  "refresh": (S, '<path d="M13.4 8a5.4 5.4 0 1 1-5.4-5.4c1.51 0 2.96.6 4.04 1.64L13.4 5.6M13.4 2.6v3h-3"/>'),
  # The Git window: the log's graph — a branch leaving the main line and merging back.
  "git-log": (S, '<circle cx="5" cy="3.5" r="1.75"/><circle cx="5" cy="12.5" r="1.75"/><circle cx="11" cy="8" r="1.75"/><path d="M5 5.25v5.5M6.5 4.4c2 .6 3.4 1.6 3.9 2.1M10.4 9.5c-.5.5-1.9 1.5-3.9 2.1"/>'),
  "history": (S, '<path d="M2.6 8a5.4 5.4 0 1 0 5.4-5.4 5.85 5.85 0 0 0-4.04 1.64L2.6 5.6M2.6 2.6v3h3M8 5v3l2.4 1.2"/>'),
  # Notifications (stage 7): the bell of the tool window, "Mark All as Read".
  # Plugins (stage 8): a plugin without its own icon, Settings → Plugins.
  "puzzle": (S, '<path d="M2.9 4.6h2.6a1.65 1.65 0 1 1 3.3 0h2.6v2.6a1.65 1.65 0 1 1 0 3.3v2.6h-8.5z"/>'),
  "bell": (S, '<path d="M4.25 6.5a3.75 3.75 0 0 1 7.5 0c0 2.6.75 4 1.5 4.75H2.75c.75-.75 1.5-2.15 1.5-4.75z"/><path d="M6.5 13.25a1.6 1.6 0 0 0 3 0"/>'),
  "check-all": (S, '<path d="M1.75 8.5 4.75 11.5l6-6.75M8.25 11 8.75 11.5l5.5-6.25"/>'),
  "check": (S, '<path d="M3.25 8.5 6.5 11.75l6.25-7"/>'),
  "minus": (S, '<path d="M3.75 8h8.5"/>'),
  "arrow-left": (S, '<path d="M13.25 8H2.75M7 3.75 2.75 8 7 12.25"/>'),
  "arrow-right": (S, '<path d="M2.75 8h10.5M9 3.75 13.25 8 9 12.25"/>'),
  "unified": (S, '<rect x="1.75" y="2.75" width="12.5" height="10.5" rx="2"/><path d="M4.75 6h6.5M4.75 8.5h6.5M4.75 11h3.5"/>'),
  "pencil": (S, '<path d="M11 2.75 13.25 5 6 12.25l-3.25.75.75-3.25zM9.5 4.25l2.25 2.25"/>'),
  "more": (F, '<circle cx="3.5" cy="8" r="1.25"/><circle cx="8" cy="8" r="1.25"/><circle cx="12.5" cy="8" r="1.25"/>'),
  # Git, part 6.2: branches, sync, stash, conflicts, notifications.
  "check-circle": (S, '<circle cx="8" cy="8" r="6.25"/><path d="M5.25 8.25 7.1 10.1l3.65-4"/>'),
  "star": (S, '<path d="M8 1.75 9.56 5.86 13.94 6.07 10.52 8.82 11.67 13.06 8 10.65 4.33 13.06 5.48 8.82 2.06 6.07 6.44 5.86z"/>'),
  "star-filled": (F, '<path d="M8 1.25 9.83 5.47 14.4 5.8 10.93 8.8 12.04 13.25 8 10.84 3.96 13.25 5.07 8.8 1.6 5.8 6.17 5.47z"/>'),
  "tag": (S, '<path d="M2.75 2.75h5.1l5.4 5.4a1.2 1.2 0 0 1 0 1.7l-3.4 3.4a1.2 1.2 0 0 1-1.7 0l-5.4-5.4z"/><circle cx="5.6" cy="5.6" r=".9" fill="#000"/>'),
  "stash": (S, '<path d="M2.25 9.25v3a1 1 0 0 0 1 1h9.5a1 1 0 0 0 1-1v-3"/><path d="M2.25 9.25h3l1 1.5h3.5l1-1.5h3"/><path d="M8 2.25v5M5.75 5 8 7.25 10.25 5"/>'),
  "merge": (S, '<circle cx="4.75" cy="3.75" r="1.5"/><circle cx="4.75" cy="12.25" r="1.5"/><circle cx="11.25" cy="10.25" r="1.5"/><path d="M4.75 5.25v5.5M11.25 8.75c0-2.5-6.5-1.5-6.5-3.5"/>'),
  "update": (S, '<path d="M12.25 3.75 4.5 11.5M4.25 6.25v5.5h5.5"/>'),
  "pull": (S, '<path d="M8 2.75v8M4.75 7.75 8 11l3.25-3.25M3.25 13.75h9.5"/>'),
  "trash": (S, '<path d="M2.75 4.25h10.5M6.25 4.25V3a.75.75 0 0 1 .75-.75h2a.75.75 0 0 1 .75.75v1.25M4.25 4.25l.6 8.6a1 1 0 0 0 1 .9h4.3a1 1 0 0 0 1-.9l.6-8.6M6.75 6.75v4.5M9.25 6.75v4.5"/>'),
  "terminal": (S, '<rect x="1.75" y="2.75" width="12.5" height="10.5" rx="2"/><path d="M4.75 6.25 6.75 8l-2 1.75M8.5 10h2.75"/>'),
  # Claude (stage 9): the chat's tool window, its controls and the rows of Claude's actions.
  # ChatGPT mark from the supplied 320-unit SVG, with the same inset as Gemini.
  "chatgpt": (F, '<g transform="translate(.75 .75) scale(.0453125)"><path d="m297.06 130.97c7.26-21.79 4.76-45.66-6.85-65.48-17.46-30.4-52.56-46.04-86.84-38.68-15.25-17.18-37.16-26.95-60.13-26.81-35.04-.08-66.13 22.48-76.91 55.82-22.51 4.61-41.94 18.7-53.31 38.67-17.59 30.32-13.58 68.54 9.92 94.54-7.26 21.79-4.76 45.66 6.85 65.48 17.46 30.4 52.56 46.04 86.84 38.68 15.24 17.18 37.16 26.95 60.13 26.8 35.06.09 66.16-22.49 76.94-55.86 22.51-4.61 41.94-18.7 53.31-38.67 17.57-30.32 13.55-68.51-9.94-94.51zm-120.28 168.11c-14.03.02-27.62-4.89-38.39-13.88.49-.26 1.34-.73 1.89-1.07l63.72-36.8c3.26-1.85 5.26-5.32 5.24-9.07v-89.83l26.93 15.55c.29.14.48.42.52.74v74.39c-.04 33.08-26.83 59.9-59.91 59.97zm-128.84-55.03c-7.03-12.14-9.56-26.37-7.15-40.18.47.28 1.3.79 1.89 1.13l63.72 36.8c3.23 1.89 7.23 1.89 10.47 0l77.79-44.92v31.1c.02.32-.13.63-.38.83l-64.41 37.19c-28.69 16.52-65.33 6.7-81.92-21.95zm-16.77-139.09c7-12.16 18.05-21.46 31.21-26.29 0 .55-.03 1.52-.03 2.2v73.61c-.02 3.74 1.98 7.21 5.23 9.06l77.79 44.91-26.93 15.55c-.27.18-.61.21-.91.08l-64.42-37.22c-28.63-16.58-38.45-53.21-21.95-81.89zm221.26 51.49-77.79-44.92 26.93-15.54c.27-.18.61-.21.91-.08l64.42 37.19c28.68 16.57 38.51 53.26 21.94 81.94-7.01 12.14-18.05 21.44-31.2 26.28v-75.81c.03-3.74-1.96-7.2-5.2-9.06zm26.8-40.34c-.47-.29-1.3-.79-1.89-1.13l-63.72-36.8c-3.23-1.89-7.23-1.89-10.47 0l-77.79 44.92v-31.1c-.02-.32.13-.63.38-.83l64.41-37.16c28.69-16.55 65.37-6.7 81.91 22 6.99 12.12 9.52 26.31 7.15 40.1zm-168.51 55.43-26.94-15.55c-.29-.14-.48-.42-.52-.74v-74.39c.02-33.12 26.89-59.96 60.01-59.94 14.01 0 27.57 4.92 38.34 13.88-.49.26-1.33.73-1.89 1.07l-63.72 36.8c-3.26 1.85-5.26 5.31-5.24 9.06l-.04 89.79zm14.63-31.54 34.65-20.01 34.65 20v40.01l-34.65 20-34.65-20z"/></g>'),
  # The Claude mark (the author's path, drawn on 100 units), scaled into the 16 px box.
  "claude": (F, '<g transform="translate(.6 .6) scale(.148)"><path d="m19.6 66.5 19.7-11 .3-1-.3-.5h-1l-3.3-.2-11.2-.3L14 53l-9.5-.5-2.4-.5L0 49l.2-1.5 2-1.3 2.9.2 6.3.5 9.5.6 6.9.4L38 49.1h1.6l.2-.7-.5-.4-.4-.4L29 41l-10.6-7-5.6-4.1-3-2-1.5-2-.6-4.2 2.7-3 3.7.3.9.2 3.7 2.9 8 6.1L37 36l1.5 1.2.6-.4.1-.3-.7-1.1L33 25l-6-10.4-2.7-4.3-.7-2.6c-.3-1-.4-2-.4-3l3-4.2L28 0l4.2.6L33.8 2l2.6 6 4.1 9.3L47 29.9l2 3.8 1 3.4.3 1h.7v-.5l.5-7.2 1-8.7 1-11.2.3-3.2 1.6-3.8 3-2L61 2.6l2 2.9-.3 1.8-1.1 7.7L59 27.1l-1.5 8.2h.9l1-1.1 4.1-5.4 6.9-8.6 3-3.5L77 13l2.3-1.8h4.3l3.1 4.7-1.4 4.9-4.4 5.6-3.7 4.7-5.3 7.1-3.2 5.7.3.4h.7l12-2.6 6.4-1.1 7.6-1.3 3.5 1.6.4 1.6-1.4 3.4-8.2 2-9.6 2-14.3 3.3-.2.1.2.3 6.4.6 2.8.2h6.8l12.6 1 3.3 2 1.9 2.7-.3 2-5.1 2.6-6.8-1.6-16-3.8-5.4-1.3h-.8v.4l4.6 4.5 8.3 7.5L89 80.1l.5 2.4-1.3 2-1.4-.2-9.2-7-3.6-3-8-6.8h-.5v.7l1.8 2.7 9.8 14.7.5 4.5-.7 1.4-2.6 1-2.7-.6-5.8-8-6-9-4.7-8.2-.5.4-2.9 30.2-1.3 1.5-3 1.2-2.5-2-1.4-3 1.4-6.2 1.6-8 1.3-6.4 1.2-7.9.7-2.6v-.2H49L43 72l-9 12.3-7.2 7.6-1.7.7-3-1.5.3-2.8L24 86l10-12.8 6-7.9 4-4.6-.1-.5h-.3L17.2 77.4l-4.7.6-2-2 .2-3 1-1 8-5.5Z"/></g>'),
  # Agents (multi-agent UI): dual-spark launchpad glyph, Gemini star, country shield.
  "agents": (S, '<path d="M6.5 2.2c.35 2.35 1.15 3.15 3.5 3.5-2.35.35-3.15 1.15-3.5 3.5-.35-2.35-1.15-3.15-3.5-3.5 2.35-.35 3.15-1.15 3.5-3.5Z"/><path d="M11.6 8.8c.22 1.4.7 1.88 2.1 2.1-1.4.22-1.88.7-2.1 2.1-.22-1.4-.7-1.88-2.1-2.1 1.4-.22 1.88-.7 2.1-2.1Z"/>'),
  # Official Google Gemini 2025 star path (65×65 viewBox), centered in the 16 px box.
  "gemini": (F, '<g transform="translate(.75 .75) scale(.223077)"><path d="M32.447 0c.68 0 1.273.465 1.439 1.125a38.904 38.904 0 001.999 5.905c2.152 5 5.105 9.376 8.854 13.125 3.751 3.75 8.126 6.703 13.125 8.855a38.98 38.98 0 005.906 1.999c.66.166 1.124.758 1.124 1.438 0 .68-.464 1.273-1.125 1.439a38.902 38.902 0 00-5.905 1.999c-5 2.152-9.375 5.105-13.125 8.854-3.749 3.751-6.702 8.126-8.854 13.125a38.973 38.973 0 00-2 5.906 1.485 1.485 0 01-1.438 1.124c-.68 0-1.272-.464-1.438-1.125a38.913 38.913 0 00-2-5.905c-2.151-5-5.103-9.375-8.854-13.125-3.75-3.749-8.125-6.702-13.125-8.854a38.973 38.973 0 00-5.905-2A1.485 1.485 0 010 32.448c0-.68.465-1.272 1.125-1.438a38.903 38.903 0 005.905-2c5-2.151 9.376-5.104 13.125-8.854 3.75-3.749 6.703-8.125 8.855-13.125a38.972 38.972 0 001.999-5.905A1.485 1.485 0 0132.447 0z"/></g>'),
  "shield": (S, '<path d="M8 2.2 13 4v3.8c0 3-2.1 5.1-5 6-2.9-.9-5-3-5-6V4l5-1.8Z"/>'),
  # The console (part «Пульт Claude»): a session moved to the archive.
  "archive": (S, '<rect x="1.75" y="2.75" width="12.5" height="3" rx="1"/><path d="M2.75 5.75v6.5c0 .55.45 1 1 1h8.5c.55 0 1-.45 1-1v-6.5M6.5 8.5h3"/>'),
  "stop": (F, '<rect x="3.5" y="3.5" width="9" height="9" rx="2"/>'),
  "copy": (S, '<rect x="5.25" y="5.25" width="8.5" height="8.5" rx="1.75"/><path d="M10.75 5.25V3.5a1.25 1.25 0 0 0-1.25-1.25H3.5A1.25 1.25 0 0 0 2.25 3.5v6a1.25 1.25 0 0 0 1.25 1.25h1.75"/>'),
  "paperclip": (S, '<path d="M13.25 7.5 8 12.75a3.18 3.18 0 0 1-4.5-4.5l5.5-5.5a2.12 2.12 0 0 1 3 3l-5.5 5.5a1.06 1.06 0 0 1-1.5-1.5L10 4.75"/>'),
  "at": (S, '<circle cx="8" cy="8" r="2.5"/><path d="M10.5 5.5v3.25a1.75 1.75 0 0 0 3.5 0V8a6 6 0 1 0-2.4 4.8"/>'),
  "globe": (S, '<circle cx="8" cy="8" r="6.25"/><path d="M1.75 8h12.5M8 1.75c1.8 1.7 2.7 3.8 2.7 6.25S9.8 12.55 8 14.25C6.2 12.55 5.3 10.45 5.3 8S6.2 3.45 8 1.75z"/>'),
  "agent": (S, '<rect x="2.75" y="5.25" width="10.5" height="8" rx="2"/><path d="M8 2.25v3M6.25 11.25h3.5"/><circle cx="6" cy="8.75" r=".75" fill="#000" stroke="none"/><circle cx="10" cy="8.75" r=".75" fill="#000" stroke="none"/>'),
  "checklist": (S, '<path d="M2.25 4.25 3.5 5.5l2.25-2.5M2.25 10.25 3.5 11.5l2.25-2.5M8.25 4.5h5.5M8.25 10.5h5.5"/>'),
  "question": (S, '<circle cx="8" cy="8" r="6.25"/><path d="M6.1 6.2a1.95 1.95 0 0 1 3.8.55c0 1.3-1.9 1.6-1.9 2.75"/><circle cx="8" cy="11.4" r=".8" fill="#000" stroke="none"/>'),
  "plan": (S, '<path d="M1.75 4.25 5.75 2.5l4.5 1.75 4-1.75v9.25l-4 1.75-4.5-1.75-4 1.75z"/><path d="M5.75 2.5v9.25M10.25 4.25v9.25"/>'),
  "plug": (S, '<path d="M5.75 1.75v3M10.25 1.75v3M3.75 4.75h8.5v2.5a4.25 4.25 0 0 1-8.5 0zM8 11.5v2.75"/>'),
  # Automations / Flows (ADR-045): workflow graph, semantic node types, and controls.
  "flows": (S, '<circle cx="3.5" cy="4.5" r="2"/><circle cx="12.5" cy="4.5" r="2"/><circle cx="12.5" cy="11.5" r="2"/><path d="M5.5 4.5h5"/><path d="M3.5 6.5v2.5a2.5 2.5 0 0 0 2.5 2.5h4.5"/>'),
  "board": (S, '<rect x="1.75" y="2.25" width="12.5" height="11.5" rx="2.25"/><path d="M6 2.25v11.5M10 2.25v11.5M3.4 5.1h1M7.5 5.1h1M7.5 7.6h1M11.6 5.1h1"/>'),
  "bolt": (S, '<path d="M8.8 2 3.8 8.8h4L7.2 14l5-6.8h-4L8.8 2Z"/>'),
  "chat": (S, '<path d="M3 4.2A2.2 2.2 0 0 1 5.2 2h5.6A2.2 2.2 0 0 1 13 4.2v4.6a2.2 2.2 0 0 1-2.2 2.2H6.6L3.6 13.5V11H5.2A2.2 2.2 0 0 1 3 8.8V4.2Z"/>'),
  "filter": (S, '<path d="M2.4 3.2h11.2L9.4 8.1v4.1l-2.8 1.2V8.1L2.4 3.2Z"/>'),
  "gauge": (S, '<path d="M2.6 11.4a5.8 5.8 0 1 1 10.8 0"/><path d="M8 10.2 10.8 6.4"/><circle cx="8" cy="10.4" r="1.2" fill="#000" stroke="none"/>'),
  "phone": (S, '<rect x="4.2" y="2" width="7.6" height="12" rx="1.6"/><path d="M7.2 11.6h1.6"/>'),
  "send": (S, '<path d="M14.25 1.75 1.75 6.9l4.6 1.95L14.25 1.75 8.35 13.9l-2-5.05"/><path d="M6.35 8.85 8.6 11"/>'),
  # The flux mark: a flow of three lines converging into the stem of an "f".
  "logo": (F, spark_silhouette()),
  "folder": (F, '<path d="M1.25 4.25c0-1.1.9-2 2-2h2.55c.53 0 1.04.21 1.41.59l.99.99c.14.14.33.22.53.22h4.02c1.1 0 2 .9 2 2v6.2c0 1.1-.9 2-2 2H3.25c-1.1 0-2-.9-2-2z"/>'),
  "folder-open": (F, '<path d="M1.25 4.25c0-1.1.9-2 2-2h2.55c.53 0 1.04.21 1.41.59l.99.99c.14.14.33.22.53.22h3.52c1.1 0 2 .9 2 2v.45H5.4c-.86 0-1.62.55-1.9 1.36l-1.73 5.1A2 2 0 0 1 1.25 12z"/><path d="M4.45 8.15c.14-.4.52-.65.94-.65h9.12c.68 0 1.16.67.95 1.32l-1.3 3.95c-.27.83-1.04 1.38-1.9 1.38H2.98c-.34 0-.58-.34-.47-.66z"/>'),

  # ---------- File types ----------
  "file-code": (S, DOC + '<path d="M6.75 8.25 5.25 9.75l1.5 1.5M9.25 8.25l1.5 1.5-1.5 1.5"/>'),
  "file-text": (S, DOC + '<path d="M5.75 8.25h4.5M5.75 10.75h3"/>'),
  # Rust: a gear with a cut-out "R".
  "file-rust": ("raw", knockout(
      '<path d="M7.1 1.1h1.8l.33 1.53 1.13.47 1.32-.86 1.27 1.27-.86 1.32.47 1.13 1.54.33v1.8l-1.54.33-.47 1.13.86 1.32-1.27 1.27-1.32-.86-1.13.47-.33 1.53H7.1l-.33-1.53-1.13-.47-1.32.86-1.27-1.27.86-1.32-.47-1.13L1.1 8.9V7.1l1.54-.33.47-1.13-.86-1.32 1.27-1.27 1.32.86 1.13-.47z"/>',
      '<path d="M6.1 11V5.1h2.4a1.6 1.6 0 0 1 0 3.2H6.1M8.3 8.3 10.1 11"/>', "1.45")),
  "file-typescript": ("raw", knockout(
      '<rect x="1.5" y="1.5" width="13" height="13" rx="2.75"/>',
      '<path d="M4.6 7.6h3.6M6.4 7.6v4.9M12.6 8.15c-.3-.4-.75-.6-1.3-.6-.75 0-1.3.45-1.3 1.05 0 .65.5.95 1.25 1.15.85.25 1.4.55 1.4 1.3 0 .75-.6 1.25-1.45 1.25-.6 0-1.15-.25-1.45-.7"/>')),
  "file-javascript": ("raw", knockout(
      '<rect x="1.5" y="1.5" width="13" height="13" rx="2.75"/>',
      '<path d="M7.35 7.6v3.55c0 .85-.45 1.35-1.2 1.35-.45 0-.85-.2-1.1-.55M12.6 8.15c-.3-.4-.75-.6-1.3-.6-.75 0-1.3.45-1.3 1.05 0 .65.5.95 1.25 1.15.85.25 1.4.55 1.4 1.3 0 .75-.6 1.25-1.45 1.25-.6 0-1.15-.25-1.45-.7"/>')),
  "file-react": ("raw", '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="#000" stroke-width="1.15"><ellipse cx="8" cy="8" rx="6.6" ry="2.5"/><ellipse cx="8" cy="8" rx="6.6" ry="2.5" transform="rotate(60 8 8)"/><ellipse cx="8" cy="8" rx="6.6" ry="2.5" transform="rotate(120 8 8)"/><circle cx="8" cy="8" r="1.35" fill="#000" stroke="none"/>'),
  "file-json": (S, '<path d="M5.5 2.25c-1.25 0-1.9.6-1.9 1.75v1.6c0 .95-.5 1.6-1.6 2.4 1.1.8 1.6 1.45 1.6 2.4V12c0 1.15.65 1.75 1.9 1.75M10.5 2.25c1.25 0 1.9.6 1.9 1.75v1.6c0 .95.5 1.6 1.6 2.4-1.1.8-1.6 1.45-1.6 2.4V12c0 1.15-.65 1.75-1.9 1.75"/><circle cx="8" cy="8" r=".85" fill="#000" stroke="none"/>'),
  "file-markdown": (S, '<rect x="1" y="3.25" width="14" height="9.5" rx="2" stroke-width="1.3"/><path d="M3.75 10.25v-4.5l2 2.25 2-2.25v4.5M11.5 5.75v4.5M9.75 8.75l1.75 1.75 1.75-1.75"/>'),
  "file-readme": (S, '<path d="M8 4.25c-1.25-1.1-3.25-1.5-5.75-1.25v9.5c2.5-.25 4.5.15 5.75 1.25 1.25-1.1 3.25-1.5 5.75-1.25V3C11.25 2.75 9.25 3.15 8 4.25zM8 4.25v9.25"/>'),
  "file-toml": (S, '<path d="M4.25 2.5h-2v11h2M11.75 2.5h2v11h-2M5.25 5.5h5.5M8 5.5v6"/>'),
  "file-yaml": (S, '<path d="M2.5 3.75h7M5.25 8h8.25M5.25 12.25h5.5"/><path d="M2.5 8h.25M2.5 12.25h.25"/>'),
  "file-python": ("raw", F + '<path fill-rule="evenodd" d="M7.85 1.25c-2.6 0-3.35 1.05-3.35 2.4V5.4h3.6v.6H3.15C1.9 6 1.25 6.95 1.25 8.6c0 1.7.75 2.6 1.9 2.6h1.2V9.6c0-1.25.95-2.2 2.2-2.2h3.4c1.05 0 1.85-.85 1.85-1.9V3.65c0-1.3-1.2-2.4-3.95-2.4zM6.35 2.4a.65.65 0 1 1 0 1.3.65.65 0 0 1 0-1.3z"/><path fill-rule="evenodd" d="M8.15 14.75c2.6 0 3.35-1.05 3.35-2.4V10.6H7.9V10h4.95c1.25 0 1.9-.95 1.9-2.6 0-1.7-.75-2.6-1.9-2.6h-1.2v1.6c0 1.25-.95 2.2-2.2 2.2H6.05c-1.05 0-1.85.85-1.85 1.9v1.85c0 1.3 1.2 2.4 3.95 2.4zM9.65 13.6a.65.65 0 1 1 0-1.3.65.65 0 0 1 0 1.3z"/>'),
  "file-go": (S, '<path d="M7.1 5.9A2.75 2.75 0 0 0 4.75 4.75a3.25 3.25 0 0 0 0 6.5c1.65 0 2.6-1.1 2.6-2.85H5.1"/><circle cx="11.6" cy="8" r="2.75"/>'),
  "file-shell": (S, '<path d="M2.75 4.25 6.5 8l-3.75 3.75M8.75 12h4.5"/>'),
  "file-swift": (F, '<path d="M13.95 10.6c.95-3.05-.6-6.5-3.75-8.4 1.45 2.15 1.85 4.6 1.05 6.6-2.2-1.45-4.95-3.65-6.9-5.85 1.2 1.85 2.65 3.45 4.15 4.75-2.15-1.15-4.4-2.65-6.2-4.3 2.3 3.3 5.5 6 8.55 7.45-2.45 1.3-5.9 1.15-9.05-.8 1.85 2.35 4.65 3.8 7.35 3.8 1.3 0 2.35-.35 3.2-1 .65-.05 1.2.2 1.6.8.1-.8-.25-1.55-1-2.05z"/>'),
  "file-c": (S, '<path d="M8 1.6 13.55 4.8v6.4L8 14.4 2.45 11.2V4.8z" stroke-width="1.3"/><path d="M10.1 6.35a2.65 2.65 0 1 0 0 3.3"/>'),
  "file-html": (S, '<path d="M4.75 4.5 1.5 8l3.25 3.5M11.25 4.5 14.5 8l-3.25 3.5M9.25 3 6.75 13"/>'),
  "file-css": (S, '<path d="M6.75 2.75 5.5 13.25M10.75 2.75 9.5 13.25M3 5.75h10.5M2.5 10.25H13"/>'),
  "file-lock": (S, '<rect x="3" y="7" width="10" height="7.25" rx="1.75"/><path d="M5.25 7V5a2.75 2.75 0 0 1 5.5 0v2"/><path d="M8 9.75v1.75"/>'),
  "file-git": ("raw", knockout(
      '<path d="M6.94 1.69a1.5 1.5 0 0 1 2.12 0l5.25 5.25a1.5 1.5 0 0 1 0 2.12l-5.25 5.25a1.5 1.5 0 0 1-2.12 0L1.69 9.06a1.5 1.5 0 0 1 0-2.12z"/>',
      '<path d="M5.4 4.4 8 7v4.1M8 7l2.6 2.6"/><circle cx="8" cy="11.1" r=".9" fill="#000"/><circle cx="10.6" cy="9.6" r=".9" fill="#000"/><circle cx="8" cy="7" r=".9" fill="#000"/>', "1.25")),
  "file-image": (S, '<rect x="1.75" y="2.75" width="12.5" height="10.5" rx="2"/><circle cx="5.75" cy="6.25" r="1.25"/><path d="M2.5 12.25 6.25 8.5l2.25 2.25 2-2.25 3.25 3.25"/>'),
  "file-config": (S, '<path d="M2.5 4h3.25M9.25 4h4.25M2.5 8h7.25M13.25 8h.25M2.5 12h1.25M7.25 12h6.25"/><circle cx="7.5" cy="4" r="1.6"/><circle cx="11.5" cy="8" r="1.6"/><circle cx="5.5" cy="12" r="1.6"/>'),
  "file-docker": (F, '<path d="M3.25 6.25h2v2h-2zM5.75 6.25h2v2h-2zM8.25 6.25h2v2h-2zM5.75 3.75h2v2h-2zM8.25 3.75h2v2h-2zM8.25 1.25h2v2h-2z"/><path d="M1.25 9h11.5c.7-1.05 1.85-1.4 2.75-1.05-.3 1-1.1 1.7-2.1 1.8-.95 2.6-3.35 4.5-6.9 4.5-3 0-4.75-1.85-5.25-5.25z"/>'),
  "file-license": (S, '<circle cx="8" cy="6.25" r="4"/><path d="M5.6 9.45 4.75 14.25 8 12.75l3.25 1.5-.85-4.8"/><path d="M6.5 6.25 7.5 7.25l2-2"/>'),
  "file-package": (S, '<path d="M8 1.6 13.75 4.6v6.8L8 14.4 2.25 11.4V4.6z"/><path d="M2.4 4.7 8 7.6l5.6-2.9M8 7.6v6.65M5.1 3.1l5.75 3"/>'),
  "file-archive": (S, DOC + '<path d="M6.5 2.6h1.25M7.75 4.1H9M6.5 5.6h1.25M7.75 7.1H9" stroke-width="1.25"/><rect x="6.6" y="8.75" width="2.8" height="3" rx=".8" stroke-width="1.25"/>'),
}

def is_file_type(name):
    """A file type's glyph: Flux's set of file icons, not the interface."""
    return name.startswith("file-") and name != "file-plus"


os.makedirs(OUT, exist_ok=True)
os.makedirs(FILE_TYPES, exist_ok=True)
for name, (style, body) in ICONS.items():
    if style == "raw":
        svg = body + "\n</svg>\n" if not body.rstrip().endswith("</svg>") else body
    else:
        svg = f"{style}\n{body}\n</svg>\n"
    path = (os.path.join(FILE_TYPES, name[len("file-"):] + ".svg") if is_file_type(name)
            else os.path.join(OUT, name + ".svg"))
    with open(path, "w") as f:
        f.write(svg)
# File types used to be interface icons: their old files go.
for stale in os.listdir(OUT):
    if stale.endswith(".svg") and is_file_type(stale[:-4]):
        os.remove(os.path.join(OUT, stale))
types = sum(1 for name in ICONS if is_file_type(name))
print(len(ICONS) - types, "interface icons,", types, "file types")
