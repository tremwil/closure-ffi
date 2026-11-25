use core::{
    alloc::Layout,
    arch::naked_asm,
    marker::{PhantomData, PhantomPinned},
    mem::MaybeUninit,
};

pub const THUNK_ALIGN: usize = align_of::<ThunkReg>();

#[repr(C, align(16))]
pub struct ThunkReg {
    // ldr xN, {closure}
    ldr_closure: u32,
    // ldr x16, {thunk}
    ldr_thunk: u32,
    // br x16
    br_thunk: u32,
    // .balign 8
    pad: u32,
    // .8byte thunk
    thunk: *const (),
    // .8byte closure
    closure: *const (),
}

#[repr(C, align(16))]
pub struct ThunkStack {
    // ldr x16, {pc + thunk_data}
    ldr_thunk_info: u32,
    // ldr x17, {thunk}
    ldr_thunk: u32,
    // br x17
    br_thunk: u32,
    // .balign 8
    pad_0c: u32,
    // .8byte thunk
    thunk: *const (),
    // thunk_data:
    // .8byte closure
    closure: *const (),
    // .8byte stack_offset
    stack_offset: u64,
    // explicit trailing padding
    pad_28: usize,
}

#[derive(Debug)]
#[allow(unused)]
enum ArgSlot {
    Reg(usize),
    Stack(usize),
}

// simple upper bound for the amount of stack a function taking n arguments
// may use.
const fn max_arg_stack_use(n: usize) -> usize {
    // the argument that can occupy the most stack space is a 4-element HFA/HVA
    // of 128-bit fundamental types, which has 64 bytes.
    //
    // the argument that can fill up the most registers is also a 4-element HFA/HVA,
    // using up 4 floating point registers.
    //
    // Hence we need at least 2 args to use all registers and spill everything on
    // the stack.
    n.saturating_sub(2) * 64
}

fn next_arg_slot<R, A, B, C, D, E, F, G, H>() -> ArgSlot {
    const MAX_STACK: usize = max_arg_stack_use(8) + 16;

    extern "C" fn setter<R, A, B, C, D, E, F, G, H>(
        _: MaybeUninit<A>,
        _: MaybeUninit<B>,
        _: MaybeUninit<C>,
        _: MaybeUninit<D>,
        _: MaybeUninit<E>,
        _: MaybeUninit<F>,
        _: MaybeUninit<G>,
        _: MaybeUninit<H>,
        arg: usize,
        out: &mut usize,
    ) -> MaybeUninit<R> {
        *out = arg;
        MaybeUninit::uninit()
    }

    #[unsafe(naked)]
    extern "C" fn probe_reg<R, A, B, C, D, E, F, G, H>(
        _: MaybeUninit<A>,
        _: MaybeUninit<B>,
        _: MaybeUninit<C>,
        _: MaybeUninit<D>,
        _: MaybeUninit<E>,
        _: MaybeUninit<F>,
        _: MaybeUninit<G>,
        _: MaybeUninit<H>,
        gpr: usize,
        out: &mut usize,
    ) -> MaybeUninit<R> {
        naked_asm!(
            "cbnz x0, 2f",
            "mov x0, #1",
            "2:",
            "cbnz x1, 2f",
            "mov x1, #2",
            "2:",
            "cbnz x2, 2f",
            "mov x2, #3",
            "2:",
            "cbnz x3, 2f",
            "mov x3, #4",
            "2:",
            "cbnz x4, 2f",
            "mov x4, #5",
            "2:",
            "cbnz x5, 2f",
            "mov x5, #6",
            "2:",
            "cbnz x6, 2f",
            "mov x6, #7",
            "2:",
            "cbnz x7, 2f",
            "mov x7, #8",
            "2:",
            "b {setter}",
            setter = sym setter::<R, A, B, C, D, E, F, G, H>
        )
    }

    #[unsafe(naked)]
    extern "C" fn probe_stack<R, A, B, C, D, E, F, G, H>(
        _: MaybeUninit<A>,
        _: MaybeUninit<B>,
        _: MaybeUninit<C>,
        _: MaybeUninit<D>,
        _: MaybeUninit<E>,
        _: MaybeUninit<F>,
        _: MaybeUninit<G>,
        _: MaybeUninit<H>,
        gpr: usize,
        out: &mut usize,
        _stack: &mut MaybeUninit<[u8; MAX_STACK]>,
    ) -> MaybeUninit<R> {
        naked_asm!(
            // allocate a new stack frame, saving og sp in x9
            "mov x9, sp",
            "stp x29, x30, [sp, #-64]!",
            "mov x29, sp",
            "sub sp, sp, #{stack_probe}",
            // shift stack down, setting zero entries to offset
            "mov x10, #{stack_probe}",
            "cbz x10, 10f",
            "8:",
            "sub x10, x10, #8",
            "ldr x11, [x9, x10]",
            "cbnz x11, 9f",
            "add x11, x10, #8",
            "9:",
            "str x11, [sp, x10]",
            "cbnz x10, 8b",
            "10:",
            "bl {setter}",
            // pop stack frame
            "add sp, sp, #{stack_probe}",
            "ldp x29, x30, [sp], #64",
            "ret",
            stack_probe = const { MAX_STACK },
            setter = sym setter::<R, A, B, C, D, E, F, G, H>
        )
    }

    // Ensure we allocate at least as much stack as can
    // be read by the probe.
    let mut stack = MaybeUninit::uninit();
    let mut result = 0;

    probe_reg::<R, A, B, C, D, E, F, G, H>(
        MaybeUninit::uninit(),
        MaybeUninit::uninit(),
        MaybeUninit::uninit(),
        MaybeUninit::uninit(),
        MaybeUninit::uninit(),
        MaybeUninit::uninit(),
        MaybeUninit::uninit(),
        MaybeUninit::uninit(),
        0,
        &mut result,
        // this is not actually accessed, but since the naked function is
        // opaque to rustc it prevents the stack allocation from
        // being optimized away
        &mut stack,
    );

    match result {
        ..8 => ArgSlot::Reg(result),
        _ => ArgSlot::Stack(result - 8),
    }
}

#[unsafe(no_mangle)]
fn test_stack_48() -> ArgSlot {
    next_arg_slot::<
        // ret
        u64,
        // all grps
        [u64; 2],
        [u64; 2],
        [u64; 2],
        [u64; 2],
        // all fp regs
        [f32; 4],
        [f32; 4],
        // on stack
        [f64; 4], // 32 bytes
        [f32; 3], // 12 bytes
    >()
}

#[unsafe(no_mangle)]
fn test_reg_x6() -> ArgSlot {
    next_arg_slot::<
        // ret
        u64,
        // gprs 0-5 (inclusive)
        [u64; 2],
        [u64; 2],
        [u64; 3], // by pointer
        [u64; 4], // by pointer
        // all fp regs
        [f32; 4],
        [f32; 4],
        // on stack
        [f64; 4], // 32 bytes
        [f64; 3], // 32 bytes
    >()
}

#[unsafe(no_mangle)]
fn test_reg_x0() -> ArgSlot {
    next_arg_slot::<
        // ret
        u64,
        // all fp regs
        [f64; 4],
        [f64; 4],
        // on stack (6x32 = 196 bytes)
        // note: rust doesn't seem to handle HVAs properly, it treats small
        // SIMD vectors as non-fundamental and therefore a 2-element HFA.
        [f64; 4],
        [f64; 4],
        [f64; 4],
        [f64; 4],
        [f64; 4],
        [f64; 4],
    >()
}
