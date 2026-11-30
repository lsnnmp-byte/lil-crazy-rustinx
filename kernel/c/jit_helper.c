/* jit_helper.c — Minimal C JIT helper for retro_os.
 *
 * Allocates executable memory (mmap with PROT_EXEC), copies a tiny trampoline
 * into it, and executes it. Demonstrates Rust <-> C <-> JIT interop.
 *
 * Built with: gcc -ffreestanding -nostdinc -m64 ...
 */

#include <stdint.h>
#include <stddef.h>

/* Freestanding: we must provide our own memcpy and any libc bits we use. */
static void *my_memcpy(void *dst, const void *src, size_t n) {
    unsigned char *d = (unsigned char *)dst;
    const unsigned char *s = (const unsigned char *)src;
    while (n--) *d++ = *s++;
    return dst;
}

/* Minimal trampoline: just returns 0x42.
   x86-64 machine code: mov eax, 0x42 ; ret */
static const unsigned char trampoline_code[] = { 0xb8, 0x42, 0x00, 0x00, 0x00, 0xc3 };

typedef uint64_t (*trampoline_fn)(void);

/* In a real OS we'd call the kernel's physical-frame allocator + mprotect.
   Here we use a static executable buffer to stay freestanding and simple. */
static __attribute__((aligned(4096), section(".text")))
unsigned char jit_code_page[4096];

uint64_t jit_run_trampoline(void) {
    /* "JIT compile": copy trampoline into an executable page. */
    my_memcpy(jit_code_page, trampoline_code, sizeof(trampoline_code));

    /* Flush instruction cache (x86: coherent, but be explicit). */
    asm volatile ("" ::: "memory");

    /* Execute the JIT-generated code. */
    trampoline_fn fn = (trampoline_fn)jit_code_page;
    return fn();
}
