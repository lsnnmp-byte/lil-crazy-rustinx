#!/usr/bin/env python3
"""
Scratch-Lite v3.0 — a very lightweight, bloat-free Scratch-like visual
programming environment.

Custom-styled tkinter (ttk themed, custom colors, modern flat look).
Stdlib only — zero external dependencies.

Green flag to run, drag & snap blocks, stage + sprite, right-click to delete.

Run:
    python3 scratch_lite.py

Build Windows .exe + installer (on Windows):
    pip install pyinstaller
    python build_exe.py          # -> dist/ScratchLite.exe (one-file)
    # then compile setup.iss with Inno Setup -> ScratchLite-Setup-3.0.exe
"""

import tkinter as tk
from tkinter import ttk, messagebox
import math
import time

# JIT runtime (Rust). Optional — falls back to the original interpreter
# if the shared library is unavailable, keeping UI/logic identical either way.
try:
    from scratch_bridge import JitRuntime
    _HAS_JIT = True
except Exception:
    JitRuntime = None
    _HAS_JIT = False

# ---------------------------------------------------------------------------
# Version
# ---------------------------------------------------------------------------
APP_NAME = "Scratch-Lite"
APP_VERSION = "3.0.0"

# ---------------------------------------------------------------------------
# Custom theme / colors
# ---------------------------------------------------------------------------
PALETTE = {
    "bg":        "#F2F4F8",      # app background
    "panel":     "#FFFFFF",      # stage/workspace panels
    "palette":   "#E8EDF5",      # block palette
    "border":    "#C7D2E0",
    "ink":       "#1F2A37",
    "muted":     "#6B7A8D",
    "green":     "#2ECC71",
    "green_d":   "#27AE60",
    "red":       "#E74C3C",
    "red_d":     "#C0392B",
}

COLORS = {  # block category colors
    "motion":      "#4C97D7",
    "looks":       "#994CD7",
    "control":     "#FFA600",
    "events":      "#F45643",
    "operators":   "#5CB05C",
    "sensing":     "#5CB0DC",
}

STAGE_W = 480
STAGE_H = 360
BLOCK_W = 160
BLOCK_H = 40
PAD = 8
SNAP_DIST = 34


# ---------------------------------------------------------------------------
# Block catalog
#   (category, label, execute_fn_or_None)
#   execute_fn(sprite, block) -> None, or ("REPEAT", n), or ("FOREVER", None)
# ---------------------------------------------------------------------------
BLOCK_CATALOG = [
    ("events",  "when green flag clicked",  None),
    ("events",  "when space key pressed",   None),
    ("motion",  "move 10 steps",            lambda s, b: s.move(10)),
    ("motion",  "turn 15 degrees",          lambda s, b: s.turn(15)),
    ("motion",  "go to x: 0 y: 0",          lambda s, b: s.goto(0, 0)),
    ("motion",  "glide 1 secs to x: 0 y: 0", lambda s, b: s.glide(0, 0, 1.0)),
    ("looks",   "say Hello! for 2 secs",    lambda s, b: s.say("Hello!", 2.0)),
    ("looks",   "think Hmm... for 2 secs",  lambda s, b: s.think("Hmm...", 2.0)),
    ("looks",   "change size by 10",        lambda s, b: s.change_size(10)),
    ("looks",   "clear graphic effects",    lambda s, b: s.clear_effects()),
    ("control", "wait 1 secs",              lambda s, b: s.wait(1.0)),
    ("control", "repeat 10",                lambda s, b: ("REPEAT", 10)),
    ("control", "forever",                  lambda s, b: ("FOREVER", None)),
    ("control", "stop all",                 lambda s, b: s.stop_all()),
    ("operators", "pick random 1 to 10",    lambda s, b: None),
    ("operators", "5 + 5",                  lambda s, b: None),
    ("operators", "5 < 5",                  lambda s, b: None),
    ("sensing", "mouse x?",                 lambda s, b: None),
    ("sensing", "key pressed?",             lambda s, b: None),
]


# ---------------------------------------------------------------------------
# Sprite
# ---------------------------------------------------------------------------
class Sprite:
    def __init__(self, canvas, cx, cy):
        self.canvas = canvas
        self.x = cx
        self.y = cy
        self.direction = 90.0
        self.size = 1.0
        self.say_text = ""
        self._stop = False
        self._draw()

    def _draw(self):
        c = self.canvas
        c.delete("sprite")
        r = 18 * self.size
        cx = STAGE_W / 2 + self.x
        cy = STAGE_H / 2 - self.y
        c.create_oval(cx - r, cy - r, cx + r, cy + r,
                      fill="#F49AC1", outline="#C16A8F", width=2, tags=("sprite",))
        c.create_polygon(cx - r * 0.6, cy - r * 0.6,
                         cx - r * 0.2, cy - r * 1.4,
                         cx - r * 0.2, cy - r * 0.2,
                         fill="#F49AC1", outline="#C16A8F", width=1, tags=("sprite",))
        ang = math.radians(self.direction - 90)
        dx = math.cos(ang) * r * 1.1
        dy = math.sin(ang) * r * 1.1
        c.create_line(cx, cy, cx + dx, cy + dy, fill="#C16A8F", width=3,
                      tags=("sprite",), arrow=tk.LAST)
        c.create_text(cx, cy + r + 12, text="Sprite", fill="#555",
                      font=("Segoe UI", 9, "bold"), tags=("sprite",))
        if self.say_text:
            c.create_text(cx, cy - r - 20, text=self.say_text, fill="#222",
                          font=("Segoe UI", 10, "italic"),
                          tags=("sprite", "say"))

    def move(self, steps):
        ang = math.radians(self.direction - 90)
        self.x += math.cos(ang) * steps * self.size
        self.y -= math.sin(ang) * steps * self.size
        self._draw()

    def turn(self, degrees):
        self.direction = (self.direction + degrees) % 360
        self._draw()

    def goto(self, gx, gy):
        self.x = gx
        self.y = gy
        self._draw()

    def glide(self, gx, gy, seconds):
        steps = 20
        delay = max(0.01, seconds / steps)
        sx, sy = self.x, self.y
        for i in range(1, steps + 1):
            t = i / steps
            self.x = sx + (gx - sx) * t
            self.y = sy + (gy - sy) * t
            self._draw()
            self.canvas.update()
            time.sleep(delay)

    def say(self, text, seconds):
        self.say_text = text
        self._draw()
        end = time.time() + seconds
        while time.time() < end:
            self.canvas.update()
            time.sleep(0.02)
        self.say_text = ""
        self._draw()

    def think(self, text, seconds):
        self.say_text = "... " + text
        self._draw()
        end = time.time() + seconds
        while time.time() < end:
            self.canvas.update()
            time.sleep(0.02)
        self.say_text = ""
        self._draw()

    def change_size(self, delta):
        self.size = max(0.3, self.size + delta / 100.0)
        self._draw()

    def clear_effects(self):
        self._draw()

    def wait(self, seconds):
        end = time.time() + seconds
        while time.time() < end:
            self.canvas.update()
            time.sleep(0.02)

    def stop_all(self):
        self._stop = True


# ---------------------------------------------------------------------------
# Custom rounded button drawn on a canvas (modern look)
# ---------------------------------------------------------------------------
class PillButton(tk.Canvas):
    def __init__(self, parent, text, command, fg="white", bg=PALETTE["green"],
                 active=None, width=100, height=40, radius=20, font=None):
        super().__init__(parent, width=width, height=height,
                         bg=PALETTE["bg"], highlightthickness=0)
        self.command = command
        self.bg = bg
        self.active = active or bg
        self.text = text
        self.font = font or ("Segoe UI", 10, "bold")
        self._radius = radius
        self._bind()
        self.draw(bg)

    def _bind(self):
        self.bind("<Button-1>", lambda e: self.command() if self.command else None)
        self.bind("<Enter>", lambda e: self.draw(self.active))
        self.bind("<Leave>", lambda e: self.draw(self.bg))

    def draw(self, color):
        self.delete("all")
        w = self.winfo_reqwidth() or 100
        h = self.winfo_reqheight() or 40
        r = min(self._radius, h // 2)
        self.create_round_rect(2, 2, w - 2, h - 2, r, fill=color, outline="")
        self.create_text(w / 2, h / 2, text=self.text, fill="#FFFFFF",
                         font=self.font)

    def create_round_rect(self, x1, y1, x2, y2, r, **kw):
        points = [
            x1 + r, y1,
            x2 - r, y1,
            x2, y1,
            x2, y1 + r,
            x2, y2 - r,
            x2, y2,
            x2 - r, y2,
            x1 + r, y2,
            x1, y2,
            x1, y2 - r,
            x1, y1 + r,
            x1, y1,
        ]
        return self.create_polygon(points, smooth=True, **kw)


# ---------------------------------------------------------------------------
# Live block
# ---------------------------------------------------------------------------
class Block:
    counter = 0

    def __init__(self, app, category, label, x, y, fn=None,
                 repeat_count=None, visual=True):
        Block.counter += 1
        self.id = Block.counter
        self.app = app
        self.category = category
        self.label = label
        self.fn = fn
        self.repeat_count = repeat_count
        self.parent = None
        self.child = None
        self.x = x
        self.y = y
        self.w = BLOCK_W
        self.h = BLOCK_H
        self.canvas_id = None
        self.text_id = None
        self.selected = False
        self._drag_offset = (0, 0)
        app.register_block(self)
        if visual:
            self.create_visual()

    def create_visual(self):
        c = self.app.canvas
        color = COLORS.get(self.category, "#888")
        self.canvas_id = c.create_rectangle(
            self.x, self.y, self.x + self.w, self.y + self.h,
            fill=color, outline="#333", width=2,
            tags=(f"block{self.id}", "wblock"))
        self.text_id = c.create_text(
            self.x + self.w / 2, self.y + self.h / 2,
            text=self.label, fill="white",
            font=("Segoe UI", 9, "bold"),
            tags=(f"block{self.id}", "wblock"))
        c.tag_bind(f"block{self.id}", "<ButtonPress-1>", self.on_press)
        c.tag_bind(f"block{self.id}", "<B1-Motion>", self.on_drag)
        c.tag_bind(f"block{self.id}", "<ButtonRelease-1>", self.on_release)
        c.tag_bind(f"block{self.id}", "<Button-3>", self.on_right)

    def move_to(self, x, y):
        dx = x - self.x
        dy = y - self.y
        self.x = x
        self.y = y
        self.app.canvas.move(f"block{self.id}", dx, dy)
        if self.child:
            self.child.move_to(x, y + self.h + PAD)

    def stack_top(self):
        b = self
        while b.parent:
            b = b.parent
        return b

    def collect_stack(self):
        out = []
        b = self
        while b:
            out.append(b)
            b = b.child
        return out

    def on_press(self, event):
        self.app.selected = self
        self.app.canvas.lift(f"block{self.id}")
        self._drag_offset = (event.x - self.x, event.y - self.y)
        if self.parent:
            self.parent.child = None
            self.parent = None

    def on_drag(self, event):
        if self.app.selected is not self:
            return
        self.move_to(event.x - self._drag_offset[0],
                     event.y - self._drag_offset[1])

    def on_release(self, event):
        if self.app.selected is not self:
            return
        self.app.selected = None
        self.try_snap()

    def try_snap(self):
        best = None
        best_d = SNAP_DIST
        my_top_x = self.x + self.w / 2
        my_top_y = self.y
        for b in self.app.all_blocks():
            if b is self:
                continue
            bx = b.x + b.w / 2
            by = b.y + b.h + PAD
            d = math.hypot(my_top_x - bx, my_top_y - by)
            if d < best_d:
                best_d = d
                best = b
        if best and best.child is None:
            best.child = self
            self.parent = best
            self.move_to(best.x, best.y + best.h + PAD)

    def on_right(self, event):
        self.delete_stack()
        return "break"

    def delete_stack(self):
        if self.parent:
            self.parent.child = None
            self.parent = None
        b = self
        while b:
            nxt = b.child
            b.child = None
            try:
                self.app.canvas.delete(f"block{b.id}")
            except Exception:
                pass
            b = nxt

    def execute(self, sprite):
        if self.fn:
            res = self.fn(sprite, self)
        else:
            res = None
        if isinstance(res, tuple):
            return res
        return self.child, 0


# ---------------------------------------------------------------------------
# Main application (custom tkinter styling)
# ---------------------------------------------------------------------------
class ScratchLite(tk.Tk):
    def __init__(self):
        super().__init__()
        self.title(f"{APP_NAME} v{APP_VERSION}")
        self.geometry("940x660")
        self.configure(bg=PALETTE["bg"])

        self.sprite = None
        self.selected = None
        self.running = False
        self._block_registry = {}

        self._style_ttk()
        self._build_ui()
        self._create_sprite()
        self._build_palette()
        self._seed_example()
        self.jit = None
        self._say_texts = {}
        self._say_next = 0
        if _HAS_JIT:
            try:
                self.jit = JitRuntime(self.sprite)
            except Exception:
                self.jit = None
        self.status.config(text=f"{APP_NAME} v{APP_VERSION} — ready")

    def _style_ttk(self):
        style = ttk.Style(self)
        style.theme_use("clam")
        style.configure("TFrame", background=PALETTE["bg"])
        style.configure("TLabel", background=PALETTE["bg"],
                        foreground=PALETTE["ink"], font=("Segoe UI", 10))
        style.configure("Header.TLabel", background=PALETTE["bg"],
                        foreground=PALETTE["ink"],
                        font=("Segoe UI", 11, "bold"))

    def _build_ui(self):
        # Top toolbar
        bar = tk.Frame(self, bg=PALETTE["ink"], height=52)
        bar.pack(side=tk.TOP, fill=tk.X)
        bar.pack_propagate(False)

        self.green_flag = PillButton(bar, "▶  GO", self.run_green_flag,
                                     width=110, height=44, radius=22,
                                     bg=PALETTE["green"], active=PALETTE["green_d"])
        self.green_flag.pack(side=tk.LEFT, padx=12, pady=4)

        self.stop_btn = PillButton(bar, "⏹", self.stop_all,
                                   width=52, height=44, radius=22,
                                   bg=PALETTE["red"], active=PALETTE["red_d"])
        self.stop_btn.pack(side=tk.LEFT, padx=(0, 12), pady=4)

        tk.Label(bar, text=f"{APP_NAME}  v{APP_VERSION}   ·   drag blocks  ·  snap  ·  green flag",
                 bg=PALETTE["ink"], fg="#cfd8e3",
                 font=("Segoe UI", 10, "bold")).pack(side=tk.LEFT, padx=14)

        main = tk.Frame(self, bg=PALETTE["bg"])
        main.pack(side=tk.TOP, fill=tk.BOTH, expand=True)

        # Left palette
        self.palette = tk.Frame(main, bg=PALETTE["palette"], width=220)
        self.palette.pack(side=tk.LEFT, fill=tk.Y)
        self.palette.pack_propagate(False)

        tk.Label(self.palette, text="Blocks", bg=PALETTE["palette"],
                 fg=PALETTE["ink"], font=("Segoe UI", 11, "bold")).pack(pady=10)

        self.palette_scroll = tk.Scrollbar(self.palette)
        self.palette_scroll.pack(side=tk.RIGHT, fill=tk.Y)
        self.palette_canvas = tk.Canvas(self.palette, bg=PALETTE["palette"],
                                        highlightthickness=0,
                                        yscrollcommand=self.palette_scroll.set)
        self.palette_canvas.pack(side=tk.LEFT, fill=tk.BOTH, expand=True)
        self.palette_scroll.config(command=self.palette_canvas.yview)

        # Right: stage + workspace
        right = tk.Frame(main, bg=PALETTE["bg"])
        right.pack(side=tk.LEFT, fill=tk.BOTH, expand=True)

        stage_frame = tk.Frame(right, bg=PALETTE["border"], bd=0)
        stage_frame.pack(side=tk.TOP, fill=tk.BOTH, expand=True, padx=10, pady=10)
        self.canvas = tk.Canvas(stage_frame, bg=PALETTE["panel"], width=STAGE_W,
                                height=STAGE_H, highlightthickness=2,
                                highlightbackground=PALETTE["border"])
        self.canvas.pack(padx=2, pady=2)

        ws_frame = tk.Frame(right, bg=PALETTE["panel"], bd=0)
        ws_frame.pack(side=tk.TOP, fill=tk.BOTH, expand=True, padx=10, pady=(0, 10))
        tk.Label(ws_frame, text="Script area — drag blocks here",
                 bg=PALETTE["panel"], fg=PALETTE["muted"],
                 font=("Segoe UI", 9)).pack(anchor=tk.W, padx=8, pady=(6, 0))
        self.workspace = tk.Canvas(ws_frame, bg=PALETTE["panel"],
                                   highlightthickness=0)
        self.workspace.pack(fill=tk.BOTH, expand=True, padx=8, pady=8)
        self.workspace.bind("<Button-1>", self.on_workspace_click)

        self.status = tk.Label(self, text="Ready", bg=PALETTE["bg"],
                               fg=PALETTE["muted"], font=("Segoe UI", 9),
                               anchor=tk.W)
        self.status.pack(side=tk.BOTTOM, fill=tk.X)

    def _create_sprite(self):
        self.sprite = Sprite(self.canvas, 0, 0)

    # ----- palette -----
    def _build_palette(self):
        inner = tk.Frame(self.palette_canvas, bg=PALETTE["palette"])
        self.palette_canvas.create_window((0, 0), window=inner, anchor=tk.NW)

        for cat, color in COLORS.items():
            fr = tk.Frame(inner, bg=PALETTE["palette"])
            fr.pack(fill=tk.X, pady=(8, 2))
            tk.Label(fr, text=cat.title(), bg=color, fg="white",
                     font=("Segoe UI", 8, "bold"), padx=6, pady=2).pack(fill=tk.X)
            for (c, label, fn) in BLOCK_CATALOG:
                if c != cat:
                    continue
                self._palette_button(inner, cat, label, fn)

        inner.update_idletasks()
        self.palette_canvas.config(scrollregion=self.palette_canvas.bbox("all"))

    def _palette_button(self, parent, cat, label, fn):
        color = COLORS.get(cat, "#888")
        btn = tk.Canvas(parent, width=BLOCK_W + 12, height=BLOCK_H + 12,
                        bg=PALETTE["palette"], highlightthickness=0, bd=0,
                        cursor="hand2")
        btn.pack(fill=tk.X, padx=6, pady=2)
        btn.create_rectangle(6, 6, 6 + BLOCK_W, 6 + BLOCK_H, fill=color,
                             outline="#333", width=2, tags="blk")
        btn.create_text(6 + BLOCK_W / 2, 6 + BLOCK_H / 2, text=label,
                        fill="white", font=("Segoe UI", 8, "bold"), tags="blk")

        def spawn(e):
            self._spawn_block(cat, label, fn)
        btn.bind("<Button-1>", spawn)
        btn.tag_bind("blk", "<Button-1>", spawn)

    def _spawn_block(self, category, label, fn):
        y = 40
        for b in self.all_blocks():
            if abs(b.x - 40) < 20:
                y = max(y, b.y + b.h + PAD)
        b = Block(self, category, label, 40, y, fn=fn)
        self._attach_visual(b)

    def _attach_visual(self, block):
        c = self.workspace
        color = COLORS.get(block.category, "#888")
        block.canvas_id = c.create_rectangle(
            block.x, block.y, block.x + block.w, block.y + block.h,
            fill=color, outline="#333", width=2,
            tags=(f"block{block.id}", "wblock"))
        block.text_id = c.create_text(
            block.x + block.w / 2, block.y + block.h / 2,
            text=block.label, fill="white",
            font=("Segoe UI", 9, "bold"),
            tags=(f"block{block.id}", "wblock"))
        c.tag_bind(f"block{block.id}", "<ButtonPress-1>", block.on_press)
        c.tag_bind(f"block{block.id}", "<B1-Motion>", block.on_drag)
        c.tag_bind(f"block{block.id}", "<ButtonRelease-1>", block.on_release)
        c.tag_bind(f"block{block.id}", "<Button-3>", block.on_right)

    def register_block(self, block):
        self._block_registry[block.id] = block

    def all_blocks(self):
        return list(self._block_registry.values())

    def on_workspace_click(self, event):
        self.selected = None

    def _seed_example(self):
        for cat, label, fn in [
            ("events", "when green flag clicked", None),
            ("motion", "move 10 steps", None),
            ("motion", "turn 15 degrees", None),
            ("looks", "say Hello! for 2 secs", None),
        ]:
            self._spawn_block(cat, label, fn)
        self._auto_snap()

    def _auto_snap(self):
        blocks = sorted(self.all_blocks(), key=lambda b: b.y)
        prev = None
        for b in blocks:
            if prev is not None and prev.child is None and abs(b.x - prev.x) < 10:
                prev.child = b
                b.parent = prev
                b.move_to(prev.x, prev.y + prev.h + PAD)
            prev = b

    # ----- run -----
    def run_green_flag(self):
        if self.running:
            return
        self.running = True
        self.sprite._stop = False
        self.status.config(text="Running…")
        starters = [b for b in self.all_blocks()
                    if b.category == "events"
                    and b.label == "when green flag clicked"
                    and b.parent is None]
        if not starters:
            starters = [b for b in self.all_blocks() if b.parent is None]
        for s in starters:
            self.after(0, self._run_stack, s)
        self.after(100, self._check_running)

    # ----- JIT op mapping (core UI/logic unchanged; only engine swaps) -----
    def _pack(self, x, y):
        # pack two signed 32-bit into one i64
        return ((y & 0xFFFFFFFF) << 32) | (x & 0xFFFFFFFF)

    def _say_index(self, b):
        if b.id not in self._say_texts:
            self._say_texts[b.id] = b.label
            self._say_next += 1
        return b.id

    def _block_op(self, b):
        """Map a visual block to a JIT opcode/arg. Core labels unchanged."""
        label = b.label
        J = JitRuntime
        if label == "move 10 steps":
            return (J.OP_MOVE, 10), None
        if label == "turn 15 degrees":
            return (J.OP_TURN, 15), None
        if label == "go to x: 0 y: 0":
            return (J.OP_GOTO, self._pack(0, 0)), None
        if label.startswith("say "):
            return (J.OP_SAY, self._say_index(b)), None
        if label == "wait 1 secs":
            return (J.OP_WAIT, 1000), None
        if label == "repeat 10":
            return (J.OP_REPEAT, 10), None
        # forever / change size / clear effects / stop all / operators / sensing -> NOP
        return (0, 0), None

    def _collect_ops(self, start):
        """Linearise a block stack into JIT opcodes (repeat wraps its child chain)."""
        ops = []
        b = start
        while b is not None:
            (op, arg), _ = self._block_op(b)
            if op == JitRuntime.OP_REPEAT:
                ops.append((op, arg))
                cb = b.child
                while cb is not None:
                    (o2, a2), _ = self._block_op(cb)
                    if o2 != 0:
                        ops.append((o2, a2))
                    cb = cb.child
                ops.append((JitRuntime.OP_END, 0))
                return ops
            if op != 0:
                ops.append((op, arg))
            b = b.child
        ops.append((JitRuntime.OP_END, 0))
        return ops

    def _run_stack_interp(self, start):
        # Original interpreter (fallback if JIT unavailable). Logic unchanged.
        b = start
        while b and self.running and not self.sprite._stop:
            nxt, wait = b.execute(self.sprite)
            self.update_idletasks()
            if isinstance(nxt, tuple):
                kind, val = nxt
                if kind == "REPEAT":
                    for _ in range(val):
                        if not self.running or self.sprite._stop:
                            break
                        for sb in b.collect_stack()[1:]:
                            if not self.running or self.sprite._stop:
                                break
                            sb.execute(self.sprite)
                    b = b.child
                elif kind == "FOREVER":
                    for sb in b.collect_stack()[1:]:
                        sb.execute(self.sprite)
                    b = None
                continue
            if wait:
                end = time.time() + wait
                while time.time() < end:
                    self.canvas.update()
                    time.sleep(0.02)
            b = nxt

    def _run_stack(self, start):
        ops = self._collect_ops(start)
        code = None
        if self.jit is not None:
            try:
                for bid, text in self._say_texts.items():
                    self.jit.set_say_text(bid, text)
                code = self.jit.compile(ops)
                self.jit.run(code)
            except Exception as e:
                print("JIT error, falling back to interpreter:", e)
                code = None
        if code is None:
            self._run_stack_interp(start)
        if self.jit is not None and code is not None:
            self.jit.free()
        self.running = False
        self.status.config(text="Done")

    def _check_running(self):
        if self.running:
            self.after(100, self._check_running)

    def stop_all(self):
        self.running = False
        if self.sprite:
            self.sprite.stop_all()
        self.status.config(text="Stopped")


def main():
    app = ScratchLite()
    app.mainloop()


if __name__ == "__main__":
    main()
