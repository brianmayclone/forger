/* Small helpers that the compiler of Microsoft brings along and the library of
   NVIDIA expects, written anew for this project. */
#include <windows.h>
#include <stdlib.h>
#include <stdint.h>

int fltused_here __asm__("_fltused") = 0x9875;
uintptr_t cookie_here __asm__("__security_cookie") = 0x2B992DDFA232ull;

EXCEPTION_DISPOSITION __GSHandlerCheck(void *r, void *f, void *c, void *d) {
    (void)r; (void)f; (void)c; (void)d;
    return ExceptionContinueSearch;
}
extern EXCEPTION_DISPOSITION __CxxFrameHandler3(void *, void *, void *, void *);
EXCEPTION_DISPOSITION __GSHandlerCheck_EH(void *r, void *f, void *c, void *d) { return __CxxFrameHandler3(r, f, c, d); }

#if defined(__aarch64__)
/* Both move the stack themselves and may use only x16 and x17. */
__asm__(".text\n.globl __security_push_cookie\n__security_push_cookie:\n"
        "sub sp, sp, #16\n adrp x17, __security_cookie\n ldr x17, [x17, :lo12:__security_cookie]\n"
        "mov x16, sp\n sub x17, x16, x17\n str x17, [sp, #8]\n ret\n"
        ".globl __security_pop_cookie\n__security_pop_cookie:\n"
        "adrp x17, __security_cookie\n ldr x17, [x17, :lo12:__security_cookie]\n"
        "mov x16, sp\n sub x17, x16, x17\n ldr x16, [sp, #8]\n cmp x16, x17\n b.ne 1f\n add sp, sp, #16\n ret\n1: brk #0xF003\n");
#else
__attribute__((naked)) void check_here(uintptr_t c) __asm__("__security_check_cookie");
__attribute__((naked)) void check_here(uintptr_t c) {
    __asm__("cmpq __security_cookie(%rip), %rcx\n jne 1f\n ret\n1: movl $2, %ecx\n int $0x29\n");
}
#endif

/* Statics inside of functions: made once, by one thread. */
static SRWLOCK lock = SRWLOCK_INIT;
static CONDITION_VARIABLE done = CONDITION_VARIABLE_INIT;
static int epoch = INT_MIN;
__thread int _Init_thread_epoch = INT_MIN;
void _Init_thread_header(int *once) {
    AcquireSRWLockExclusive(&lock);
    if (*once == 0) *once = -1;
    else {
        while (*once == -1) SleepConditionVariableSRW(&done, &lock, INFINITE, 0);
        if (*once == 0) *once = -1; else _Init_thread_epoch = epoch;
    }
    ReleaseSRWLockExclusive(&lock);
}
void _Init_thread_footer(int *once) {
    AcquireSRWLockExclusive(&lock);
    *once = ++epoch;
    _Init_thread_epoch = epoch;
    ReleaseSRWLockExclusive(&lock);
    WakeAllConditionVariable(&done);
}
__thread char guard_here __asm__("__tls_guard") = 1;
void __dyn_tls_on_demand_init(void) {}

void *new_here(size_t n) __asm__("??2@YAPEAX_K@Z");
void *new_here(size_t n) { void *p = malloc(n ? n : 1); if (!p) abort(); return p; }
void drop1(void *p) __asm__("??3@YAXPEAX@Z");
void drop1(void *p) { free(p); }
void drop2(void *p, size_t n) __asm__("??3@YAXPEAX_K@Z");
void drop2(void *p, size_t n) { (void)n; free(p); }
void bad1(const char *w) __asm__("?_Xlength_error@std@@YAXPEBD@Z");
void bad1(const char *w) { (void)w; abort(); }
void bad2(void) __asm__("?_Xbad_alloc@std@@YAXXZ");
void bad2(void) { abort(); }
void *type_info_here[2] __asm__("??_7type_info@@6B@");
