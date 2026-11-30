# `.nf` — Nano Format app package

The `.nf` format is a simple, userspace-installable app package for retro_os.
It complements the kernel-loaded `.ruapp` format: `.nf` apps are installed by
the `pkg` package manager from a retro_os package repository and run in
userspace via the syscall interface.

## Binary layout

```
offset  size  field
0       4     magic     = "NFAP" (0x4E 0x46 0x41 0x50)
4       2     version   = 1
6       4     entry_offset   (bytes from start of payload to entry point)
10      4     payload_size   (bytes of app code after this header)
14      32    name      (null-padded UTF-8, e.g. "browser")
46      64    description (null-padded UTF-8)
110     32    repo_url  (null-padded UTF-8, source repository)
142     32    checksum  (hex SHA256 of payload, lowercase)
174     N     payload   (raw app bytes, loaded to 0x30000000)
```

Total header size = 174 bytes.

## Userspace contract

Same as `.ruapp`:
- Loaded at linear address `0x30000000`
- Entry point = `0x30000000 + entry_offset`
- `rsp` set to `0x30001000` by the loader
- Syscalls via `int 0x80`

## Syscalls (int 0x80) — v1.0

| eax | syscall | args |
|-----|---------|------|
| 0   | put_char | ebx = char |
| 1   | put_str  | ebx = ptr to NUL string |
| 2   | clear_screen | — |
| 3   | draw_rect | ebx=x, ecx=y, edx=(w<<16)\|h |
| 4   | exit | — |
| 5   | net_send | ebx=ptr, ecx=len, edx=port |
| 6   | net_recv | ebx=ptr, ecx=len, edx=port |

## Building an `.nf` app

```bash
nasm -f bin apps/myapp.asm -o myapp.bin
./tools/mknf.sh myapp.bin myapp "A cool app" 0 apps/myapp.nf
```

Then publish to a repo and users install with:
```bash
pkg install myapp
```
