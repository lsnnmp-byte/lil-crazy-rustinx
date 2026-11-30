# `.ruapp` — retro_os application package format

A `.ruapp` file is a binary package that the retro_os kernel loads and runs as a
userspace task. It is intentionally simple so it can be built with just `nasm`
and a shell script.

## Binary layout

```
offset  size  field
0       4     magic     = "RUAP" (0x52 0x55 0x41 0x50)
4       2     version   = 1
6       4     entry_offset   (bytes from start of payload to the entry point)
10      4     payload_size   (bytes of app code/data that follow this header)
14      32    name      (null-padded UTF-8, e.g. "shell")
46      N     payload   (raw app bytes, loaded to 0x30000000)
```

Total header size = 46 bytes.

## Userspace contract

- Apps are loaded at linear address `0x30000000`.
- The entry point is `0x30000000 + entry_offset`.
- On entry, `rsp` must be set by the kernel to `0x30001000` (the kernel does this).
- Apps run at CPL 3 (in a real build); in this skeleton they run in-ring and
  request services via `int 0x80`.

## Syscalls (int 0x80)

| eax | syscall | args |
|-----|---------|------|
| 0   | put_char | ebx = char |
| 1   | put_str  | ebx = ptr to NUL string |
| 2   | clear_screen | — |
| 3   | draw_rect | ebx=x, ecx=y, edx=w*65536+h |
| 4   | exit | — |

## Building an app

```bash
nasm -f bin apps/shell.asm -o apps/shell.bin
./tools/mkruapp.sh apps/shell.bin shell 0 apps/shell.ruapp
```

Then `build.sh` packs all `apps/*.ruapp` into a `RUFS` ramdisk image and appends
it to the floppy/ISO image after `kernel.bin`.
