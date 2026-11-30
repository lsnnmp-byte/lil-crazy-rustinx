"""ctypes bridge to the Rust JIT runtime (scratch_rt).

Loads libscratch_rt.so, registers host callbacks that drive the Sprite,
and compiles block programs to native x86-64 code. The tkinter UI/logic
in scratch_lite.py is unchanged — only the execution engine swaps to JIT.
"""

import ctypes
import os
import sys

_LIB = None
_BLOCK = None


def _load():
    global _LIB, _BLOCK
    if _LIB is not None:
        return _LIB
    here = os.path.dirname(os.path.abspath(__file__))
    candidates = [
        os.path.join(here, "scratch_rt", "target", "release", "libscratch_rt.so"),
        os.path.join(here, "libscratch_rt.so"),
        "libscratch_rt.so",
    ]
    path = next((c for c in candidates if os.path.exists(c)), None)
    if path is None:
        raise RuntimeError("libscratch_rt.so not found; build with `cargo build --release` in scratch_rt/")
    _LIB = ctypes.CDLL(path)

    class Block(ctypes.Structure):
        _fields_ = [("opcode", ctypes.c_uint8), ("arg", ctypes.c_int64)]
    _BLOCK = Block

    _LIB.scratch_set_host.argtypes = [ctypes.c_uint8, ctypes.c_void_p]
    _LIB.scratch_set_host.restype = None
    _LIB.scratch_compile.argtypes = [ctypes.POINTER(Block), ctypes.c_size_t]
    _LIB.scratch_compile.restype = ctypes.c_void_p
    _LIB.scratch_run.argtypes = [ctypes.c_void_p]
    _LIB.scratch_run.restype = None
    _LIB.scratch_free.argtypes = [ctypes.c_void_p]
    _LIB.scratch_free.restype = None
    return _LIB


class JitRuntime:
    """Compiles & runs a block program via the Rust JIT."""

    OP_MOVE = 1
    OP_TURN = 2
    OP_GOTO = 3
    OP_SAY = 4
    OP_WAIT = 5
    OP_REPEAT = 6
    OP_END = 7

    def __init__(self, sprite):
        self.lib = _load()
        self.sprite = sprite
        self._hosts = []
        self._code = None
        self._register_hosts()

    def _register_hosts(self):
        # idx 0: move(steps)
        @ctypes.CFUNCTYPE(None, ctypes.c_int64)
        def host_move(steps):
            self.sprite.move(steps)
        # idx 1: turn(deg)
        @ctypes.CFUNCTYPE(None, ctypes.c_int64)
        def host_turn(deg):
            self.sprite.turn(deg)
        # idx 2: goto(packed x,y)
        @ctypes.CFUNCTYPE(None, ctypes.c_int64)
        def host_goto(packed):
            x = packed & 0xFFFFFFFF
            y = (packed >> 32) & 0xFFFFFFFF
            # sign-extend
            if x >= 0x80000000:
                x -= 0x100000000
            if y >= 0x80000000:
                y -= 0x100000000
            self.sprite.goto(x, y)
        # idx 3: say(string index -> handled by caller setting text)
        @ctypes.CFUNCTYPE(None, ctypes.c_int64)
        def host_say(idx):
            self.sprite.say(self._say_texts.get(int(idx), ""), 2.0)
        # idx 4: wait(ms)
        @ctypes.CFUNCTYPE(None, ctypes.c_int64)
        def host_wait(ms):
            self.sprite.wait(ms / 1000.0)

        self._hosts = [host_move, host_turn, host_goto, host_say, host_wait]
        for i, f in enumerate(self._hosts):
            self.lib.scratch_set_host(i, f)
        self._say_texts = {}

    def compile(self, blocks):
        """blocks: list of (opcode, arg). Returns code ptr."""
        arr = (_BLOCK * len(blocks))(*(_BLOCK(op, arg) for op, arg in blocks))
        arr.append((_BLOCK(self.OP_END, 0))) if False else None
        # add terminator
        n = len(blocks)
        full = (_BLOCK * (n + 1))()
        for i, (op, arg) in enumerate(blocks):
            full[i] = _BLOCK(op, arg)
        full[n] = _BLOCK(self.OP_END, 0)
        code = self.lib.scratch_compile(full, n + 1)
        if not code:
            raise RuntimeError("JIT compile failed")
        self._code = code
        return code

    def run(self, code=None):
        if code is None:
            code = self._code
        if code:
            self.lib.scratch_run(code)

    def free(self):
        if self._code:
            self.lib.scratch_free(self._code)
            self._code = None

    def set_say_text(self, idx, text):
        self._say_texts[idx] = text
