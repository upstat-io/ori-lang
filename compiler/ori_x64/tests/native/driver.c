// Calls compiled functions one after another and prints what each of them does. It breaks everything that a function has
// no right to rely on, and checks what a function has to leave as it was.

#include <setjmp.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>

struct run {
    void *function;
    uint64_t arguments[8];
};

extern const struct run runs[];
extern const unsigned long run_count;

static sigjmp_buf back;

// Fills every register that a call may change with something else.
#define BREAK_LOST_REGISTERS                                                                                           \
    __asm__ volatile("mov $-1, %%rax\n mov $-2, %%rcx\n mov $-3, %%rdx\n mov $-4, %%rsi\n mov $-5, %%rdi\n"            \
                     "mov $-6, %%r8\n mov $-7, %%r9\n mov $-8, %%r10\n mov $-9, %%r11\n"                               \
                     ::: "rax", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11", "cc", "memory")

static void check_stack(void *frame) {
    // The frame begins 16 bytes below the stack pointer's place before the call, which has to be a multiple of 16.
    if ((uintptr_t)frame % 16 != 0) {
        printf(" crooked-stack");
    }
}

__attribute__((noinline)) void log(uint64_t value) {
    check_stack(__builtin_frame_address(0));
    printf(" %u", (uint32_t)value);
    BREAK_LOST_REGISTERS;
}

__attribute__((noinline)) uint64_t mix(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f,
                                       uint64_t g, uint64_t h) {
    check_stack(__builtin_frame_address(0));
    volatile uint64_t mixed = a + 3 * b + 5 * c + 7 * d + 11 * e + 13 * f + 17 * g + 19 * h;
    BREAK_LOST_REGISTERS;
    return mixed;
}

// Returns what it gets, with bits set that a caller who asked for a small number has no use for.
__attribute__((noinline)) uint64_t dirty(uint64_t value) {
    check_stack(__builtin_frame_address(0));
    BREAK_LOST_REGISTERS;
    return value | 0xFFFFFFFFABCD0000;
}

void exit(int status) {
    (void)status;
    siglongjmp(back, 1);
}

static void on_signal(int number) {
    siglongjmp(back, number);
}

// Calls a function with eight arguments. Returns what it returns, and in `is_broken` whether it has changed a register
// that it has to leave as it was.
uint64_t call(void *function, const uint64_t *arguments, uint64_t *is_broken);
__asm__("call:\n"
        "  push %rbx\n  push %rbp\n  push %r12\n  push %r13\n  push %r14\n  push %r15\n"
        "  push %rdx\n"
        "  mov %rdi, %rax\n"
        "  mov %rsi, %r11\n"
        "  push 56(%r11)\n  push 48(%r11)\n"
        "  mov 0(%r11), %rdi\n  mov 8(%r11), %rsi\n  mov 16(%r11), %rdx\n"
        "  mov 24(%r11), %rcx\n  mov 32(%r11), %r8\n  mov 40(%r11), %r9\n"
        "  mov $0x11111111, %rbx\n  mov $0x22222222, %rbp\n  mov $0x33333333, %r12\n"
        "  mov $0x44444444, %r13\n  mov $0x55555555, %r14\n  mov $0x66666666, %r15\n"
        "  call *%rax\n"
        "  add $16, %rsp\n"
        "  pop %rdx\n"
        "  movq $1, (%rdx)\n"
        "  cmp $0x11111111, %rbx\n  jne 1f\n  cmp $0x22222222, %rbp\n  jne 1f\n"
        "  cmp $0x33333333, %r12\n  jne 1f\n  cmp $0x44444444, %r13\n  jne 1f\n"
        "  cmp $0x55555555, %r14\n  jne 1f\n  cmp $0x66666666, %r15\n  jne 1f\n"
        "  movq $0, (%rdx)\n"
        "1:\n"
        "  pop %r15\n  pop %r14\n  pop %r13\n  pop %r12\n  pop %rbp\n  pop %rbx\n"
        "  ret\n");

int main(void) {
    struct sigaction action = {.sa_handler = on_signal, .sa_flags = SA_NODEFER};
    sigaction(SIGILL, &action, 0);
    sigaction(SIGFPE, &action, 0);
    sigaction(SIGSEGV, &action, 0);
    sigaction(SIGBUS, &action, 0);
    for (volatile unsigned long at = 0; at < run_count; at++) {
        int how = sigsetjmp(back, 1);
        if (how == 0) {
            uint64_t is_broken = 0;
            uint64_t result = call(runs[at].function, runs[at].arguments, &is_broken);
            printf(" result %lu%s\n", result, is_broken ? " broken-registers" : "");
        } else if (how == 1) {
            printf(" exit\n");
        } else {
            printf(" signal %d\n", how);
        }
    }
    return 0;
}
