use core::{
    arch::{asm, naked_asm},
    mem::MaybeUninit,
};

use crate::{
    arch::AllocatedThunk,
    jit_alloc::{self, JitAlloc},
    macros::variadic_generic,
    traits::{FnKind, FnRaw, FnRawThunk},
};

pub const THUNK_ALIGN: usize = align_of::<RegThunk>();

/// x86 general purpose registers.
///
/// Their integer value is equal to their encoding.
#[repr(u8)]
#[allow(unused)]
#[derive(Debug, Clone, Copy)]
enum Gpr {
    Eax = 0,
    Ecx = 1,
    Edx = 2,
    Ebx = 3,
    Esp = 4,
    Ebp = 5,
    Esi = 6,
    Edi = 7,
}

#[repr(C, align(16))]
pub struct RegThunk {
    // mov rN, {closure}
    mov_closure_reg: u8,
    closure: [u8; 4],
    // mov eax, {thunk}
    mov_thunk: u8,
    thunk: [u8; 4],
    // jmp eax
    jmp_thunk: [u8; 2],
}
