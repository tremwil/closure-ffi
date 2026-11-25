#[repr(C, align(4))]
pub struct Thunk {
    // mov rN, {closure}
    mov_closure_reg: u8,
    closure: [u8; 4],
    // mov eax, {thunk}
    mov_thunk: u8,
    thunk: [u8; 4],
    // jmp eax,
    jmp_thunk: [u8; 2],
}

impl Thunk {}

/// x64 general purpose registers.
///
/// Their integer value is equal to their encoding, with the highest bit being REX.R.
#[repr(u8)]
#[allow(unused)]
#[derive(Debug, Clone, Copy)]
enum Gpr {
    Rax = 0,
    Rcx = 1,
    Rdx = 2,
    Rbx = 3,
    Rsp = 4,
    Rbp = 5,
    Rsi = 6,
    Rdi = 7,
    R8 = 8,
    R9 = 9,
    R10 = 10,
    R11 = 11,
    R12 = 12,
    R13 = 13,
    R14 = 14,
    R15 = 15,
}
