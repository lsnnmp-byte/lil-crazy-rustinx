#!/usr/bin/env python3
"""
Scratch-Lite v3.0 — lightweight, bloat-free Scratch-like visual
programming environment.

Original tkinter GUI + core logic unchanged. Execution backend swapped to a
small Rust bytecode VM via ctypes; falls back to the built-in Python
interpreter if the shared library is absent.

Single file, stdlib tkinter only, target well under 20 MB.

Run:
    python3 scratch_lite.py

Build Windows .exe (on Windows):
    pip install pyinstaller
    python build_exe.py
"""

import tkinter as tk
from tkinter import messagebox
import math
import time
import os
import ctypes

# ---------------------------------------------------------------------------
# Tkinter availability check
# ---------------------------------------------------------------------------
try:
    _tk_test = tk.Tk()
    _tk_test.withdraw()
    _tk_test.destroy()
except Exception as _tk_err:
    import sys
    print("ERROR: tkinter is not available.", file=sys.stderr)
    print("       Install Python with tcl/tk support (https://python.org)", file=sys.stderr)
    print("       Details:", _tk_err, file=sys.stderr)
    sys.exit(1)

# ---------------------------------------------------------------------------
# Version
# ---------------------------------------------------------------------------
APP_NAME = "Scratch-Lite"
APP_VERSION = "3.0.0"

# ---------------------------------------------------------------------------
# Lightweight custom colors / theme (stdlib tkinter, no external deps)
# ---------------------------------------------------------------------------
PALETTE = {
    "bg":        "#F2F4F8",
    "panel":     "#FFFFFF",
    "palette":   "#E8EDF5",
    "border":    "#C7D2E0",
    "ink":       "#1F2A37",
    "muted":     "#6B7A8D",
    "green":     "#2ECC71",
    "green_d":   "#27AE60",
    "red":       "#E74C3C",
    "red_d":     "#C0392B",
}

COLORS = {
    "motion":      "#4C97D7",
    "looks":       "#994CD7",
    "control":     "#FFA600",
    "events":      "#F45643",
    "operators":   "#5CB05C",
    "sensing":     "#5CB0DC",
}

STAGE_W = 460
STAGE_H = 320
BLOCK_W = 140
BLOCK_H = 34
PAD = 7
SNAP_DIST = 30

# ---------------------------------------------------------------------------
# Rust VM opcodes (mirror scratch_rt/src/lib.rs)
# ---------------------------------------------------------------------------
OP_MOVE = 1
OP_TURN = 2
OP_GOTO = 3
OP_SAY = 4
OP_WAIT = 5
OP_REPEAT = 6
OP_END = 7


# ---------------------------------------------------------------------------
# Optional Rust VM backend via ctypes
# ---------------------------------------------------------------------------
class RustVM:
    """Thin ctypes wrapper over libscratch_rt.so. Pure bytecode interpreter,
    no mmap/exec memory — safe and tiny."""

    def __init__(self):
        self.lib = None
        self._hosts = []
        self._code = None
        self._load()

    def _load(self):
        here = os.path.dirname(os.path.abspath(__file__))
        cands = [
            os.path.join(here, "scratch_rt", "target", "release", "libscratch_rt.so"),
            os.path.join(here, "libscratch_rt.so"),
            "libscratch_rt.so",
        ]
        path = next((c for c in cands if os.path.exists(c)), None)
        if path is None:
            return False
        self.lib = ctypes.CDLL(path)

        class Block(ctypes.Structure):
            _fields_ = [("opcode", ctypes.c_uint8), ("arg", ctypes.c_int64)]
        self._Block = Block

        self.lib.scratch_set_host.argtypes = [ctypes.c_uint8, ctypes.c_void_p]
        self.lib.scratch_set_host.restype = None
        self.lib.scratch_compile.argtypes = [ctypes.POINTER(Block), ctypes.c_size_t]
        self.lib.scratch_compile.restype = ctypes.c_void_p
        self.lib.scratch_run.argtypes = [ctypes.c_void_p]
        self.lib.scratch_run.restype = None
        self.lib.scratch_free.argtypes = [ctypes.c_void_p]
        self.lib.scratch_free.restype = None
        return True

    def register_hosts(self, callbacks):
        self._hosts = []
        for idx, cb in sorted(callbacks.items()):
            self._hosts.append(cb)
            self.lib.scratch_set_host(idx, cb)

    def compile(self, blocks):
        n = len(blocks)
        Arr = self._Block * n
        arr = Arr(*(self._Block(op, arg) for op, arg in blocks))
        code = self.lib.scratch_compile(arr, n)
        if not code:
            raise RuntimeError("Rust VM compile failed")
        self._code = code
        return code

    def run(self):
        if self._code:
            self.lib.scratch_run(self._code)

    def free(self):
        if self._code:
            self.lib.scratch_free(self._code)
            self._code = None


# ---------------------------------------------------------------------------
# Sprite (core logic unchanged)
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
# Live block (core logic unchanged: drag, snap, delete)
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
# Main application (original tkinter GUI, Rust VM backend)
# ---------------------------------------------------------------------------
class ScratchLite(tk.Tk):
    def __init__(self):
        super().__init__()
        self.title(f"{APP_NAME} v{APP_VERSION}")
        self.geometry("900x620")
        self.configure(bg=PALETTE["bg"])

        self.sprite = None
        self.selected = None
        self.running = False
        self._block_registry = {}
        self.vm = None
        self._say_texts = {}

        self._build_ui()
        self._create_sprite()
        self._build_palette()
        self._seed_example()
        self._try_vm()
        self.status.config(text=f"{APP_NAME} v{APP_VERSION} — ready")

    def _try_vm(self):
        try:
            self.vm = RustVM()
        except Exception:
            self.vm = None

    # ----- UI -----
    def _build_ui(self):
        bar = tk.Frame(self, bg=PALETTE["ink"], height=52)
        bar.pack(side=tk.TOP, fill=tk.X)
        bar.pack_propagate(False)

        self.green_flag = tk.Canvas(bar, width=44, height=44, bg=PALETTE["ink"],
                                    highlightthickness=0)
        self.green_flag.pack(side=tk.LEFT, padx=8, pady=2)
        self._draw_green_flag()
        self.green_flag.bind("<Button-1>", lambda e: self.run_green_flag())

        self.stop_btn = tk.Canvas(bar, width=44, height=44, bg=PALETTE["ink"],
                                  highlightthickness=0)
        self.stop_btn.pack(side=tk.LEFT, padx=2, pady=2)
        self._draw_stop()
        self.stop_btn.bind("<Button-1>", lambda e: self.stop_all())

        tk.Label(bar, text=f"{APP_NAME}  v{APP_VERSION}   ·   drag blocks  ·  snap  ·  green flag",
                 bg=PALETTE["ink"], fg="#cfd8e3",
                 font=("Segoe UI", 10, "bold")).pack(side=tk.LEFT, padx=14)

        main = tk.Frame(self, bg=PALETTE["bg"])
        main.pack(side=tk.TOP, fill=tk.BOTH, expand=True)

        # Left palette
        self.palette = tk.Frame(main, bg=PALETTE["palette"], width=200)
        self.palette.pack(side=tk.LEFT, fill=tk.Y)
        self.palette.pack_propagate(False)

        tk.Label(self.palette, text="Blocks", bg=PALETTE["palette"],
                 font=("Segoe UI", 10, "bold")).pack(pady=8)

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
        stage_frame.pack(side=tk.TOP, fill=tk.BOTH, expand=True, padx=8, pady=8)
        self.canvas = tk.Canvas(stage_frame, bg=PALETTE["panel"], width=STAGE_W,
                                height=STAGE_H, highlightthickness=2,
                                highlightbackground=PALETTE["border"])
        self.canvas.pack(padx=2, pady=2)

        ws_frame = tk.Frame(right, bg=PALETTE["panel"], bd=0)
        ws_frame.pack(side=tk.TOP, fill=tk.BOTH, expand=True, padx=8, pady=(0, 8))
        tk.Label(ws_frame, text="Script area — drag blocks here",
                 bg=PALETTE["panel"], fg=PALETTE["muted"],
                 font=("Segoe UI", 9)).pack(anchor=tk.W, padx=6, pady=(4, 0))
        self.workspace = tk.Canvas(ws_frame, bg=PALETTE["panel"],
                                   highlightthickness=0)
        self.workspace.pack(fill=tk.BOTH, expand=True, padx=6, pady=6)
        self.workspace.bind("<Button-1>", self.on_workspace_click)

        self.status = tk.Label(self, text="Ready", bg=PALETTE["bg"],
                               fg=PALETTE["muted"], font=("Segoe UI", 9),
                               anchor=tk.W)
        self.status.pack(side=tk.BOTTOM, fill=tk.X)

    def _draw_green_flag(self):
        c = self.green_flag
        c.delete("all")
        c.create_oval(4, 4, 40, 40, fill=PALETTE["green"],
                      outline=PALETTE["green_d"], width=2)
        c.create_polygon(16, 10, 30, 20, 16, 30, fill=PALETTE["green_d"], outline="")
        c.create_text(22, 38, text="GO", fill="white",
                      font=("Segoe UI", 7, "bold"))

    def _draw_stop(self):
        c = self.stop_btn
        c.delete("all")
        c.create_rectangle(8, 8, 36, 36, fill=PALETTE["red"],
                           outline=PALETTE["red_d"], width=2)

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

    # ----- op mapping (core labels unchanged) -----
    def _pack(self, x, y):
        return ((y & 0xFFFFFFFF) << 32) | (x & 0xFFFFFFFF)

    def _block_op(self, b):
        label = b.label
        if label == "move 10 steps":
            return (OP_MOVE, 10)
        if label == "turn 15 degrees":
            return (OP_TURN, 15)
        if label == "go to x: 0 y: 0":
            return (OP_GOTO, self._pack(0, 0))
        if label.startswith("say "):
            if b.id not in self._say_texts:
                self._say_texts[b.id] = b.label
            return (OP_SAY, b.id)
        if label == "wait 1 secs":
            return (OP_WAIT, 1000)
        if label == "repeat 10":
            return (OP_REPEAT, 10)
        return (0, 0)

    def _collect_ops(self, start):
        ops = []
        b = start
        while b is not None:
            op, arg = self._block_op(b)
            if op == OP_REPEAT:
                count = arg
                cb = b.child
                inner = []
                while cb is not None:
                    o2, a2 = self._block_op(cb)
                    if o2 != 0:
                        inner.append((o2, a2))
                    cb = cb.child
                for _ in range(count):
                    ops.extend(inner)
                return ops
            if op != 0:
                ops.append((op, arg))
            b = b.child
        return ops

    def _run_stack_interp(self, start):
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

        if self.vm is not None:
            try:
                self._run_vm(starters)
                self.running = False
                self.status.config(text="Done")
                return
            except Exception as e:
                print("VM error, falling back:", e)
                self.vm.free()
                self.vm = None

        for s in starters:
            self.after(0, self._run_stack_interp, s)
        self.after(100, self._check_running)

    def _run_vm(self, starters):
        ops = []
        for s in starters:
            ops.extend(self._collect_ops(s))
        ops.append((OP_END, 0))

        CFUN = ctypes.CFUNCTYPE(None, ctypes.c_int64)
        hosts = {}

        @CFUN
        def h_move(steps):
            self.sprite.move(steps)
        hosts[0] = h_move

        @CFUN
        def h_turn(deg):
            self.sprite.turn(deg)
        hosts[1] = h_turn

        @CFUN
        def h_goto(packed):
            x = packed & 0xFFFFFFFF
            y = (packed >> 32) & 0xFFFFFFFF
            if x >= 0x80000000:
                x -= 0x100000000
            if y >= 0x80000000:
                y -= 0x100000000
            self.sprite.goto(x, y)
        hosts[2] = h_goto

        @CFUN
        def h_say(idx):
            self.sprite.say(self._say_texts.get(int(idx), ""), 2.0)
        hosts[3] = h_say

        @CFUN
        def h_wait(ms):
            self.sprite.wait(ms / 1000.0)
        hosts[4] = h_wait

        self.vm.register_hosts(hosts)
        code = self.vm.compile(ops)
        self.vm.run()
        self.vm.free()

    def _check_running(self):
        if self.running:
            self.after(100, self._check_running)

    def stop_all(self):
        self.running = False
        if self.sprite:
            self.sprite.stop_all()
        self.status.config(text="Stopped")


# ---------------------------------------------------------------------------
# Block catalog (core labels unchanged)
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


def main():
    app = ScratchLite()
    app.mainloop()


if __name__ == "__main__":
    main()
