//! Traits that `closure-ffi` uses to power its functionality.

use alloc::boxed::Box;

use crate::{
    arch::AllocatedThunk,
    jit_alloc::{self, JitAlloc},
    macros::variadic_generic,
};

/// Dummy trait implemented by every type.
///
/// As such, its trait object vtable only contains the drop impl for the type. Used to type erase
/// the closure type in [`BareFn`](crate::BareFn) and friends.
pub trait Any {}
impl<T: ?Sized> Any for T {}

/// Trait to construct a [`Box<dyn Trait>`] from a type implementing
/// [`Unsize<dyn Trait>`](core::marker::Unsize).
///
/// Since [`Unsize<T>`](core::marker::Unsize) is gated behind the `unsize` nightly feature,
/// on stable Rust this trait is only implemented for:
/// - [`dyn Any + '_`](Any)
/// - [`dyn Send + '_`](Send)
/// - [`dyn Sync + '_`](Sync)
/// - `dyn Send + Sync + '_`
///
/// Enable the `unstable` feature to support all possible coercions.
///
/// # Safety
/// - `T` must be some trait object type `dyn Trait + Markers + 'a`, where `Markers` are optional
///   marker traits (e.g. [`Send`] and [`Sync`]).
/// - Given the same `T` as above, implementers must also implement `Trait`, `Markers` and outlive
///   `'a`.
pub unsafe trait ToBoxedDyn<T: ?Sized> {
    /// Constructs a [`Box<T>`] from `Self`, coercing into the unsized type.
    fn to_boxed_unsize(value: Self) -> Box<T>;
}

#[cfg(not(feature = "unstable"))]
unsafe impl<'a, T: 'a> ToBoxedDyn<dyn Any + 'a> for T {
    fn to_boxed_unsize(value: Self) -> Box<dyn Any + 'a> {
        Box::new(value)
    }
}

#[cfg(not(feature = "unstable"))]
unsafe impl<'a, T: Send + 'a> ToBoxedDyn<dyn Send + 'a> for T {
    fn to_boxed_unsize(value: Self) -> Box<dyn Send + 'a> {
        Box::new(value)
    }
}

#[cfg(not(feature = "unstable"))]
unsafe impl<'a, T: Sync + 'a> ToBoxedDyn<dyn Sync + 'a> for T {
    fn to_boxed_unsize(value: Self) -> Box<dyn Sync + 'a> {
        Box::new(value)
    }
}

#[cfg(not(feature = "unstable"))]
unsafe impl<'a, T: Send + Sync + 'a> ToBoxedDyn<dyn Send + Sync + 'a> for T {
    fn to_boxed_unsize(value: Self) -> Box<dyn Send + Sync + 'a> {
        Box::new(value)
    }
}

#[cfg(feature = "unstable")]
// SAFETY:
// - we restrict T to be a `dyn Trait`, not just any DST,
// - the `Unsize` impl guarantees implementation of `T` by `U`
unsafe impl<T: ?Sized, U: core::marker::Unsize<T>> ToBoxedDyn<T> for U
where
    T: core::ptr::Pointee<Metadata = core::ptr::DynMetadata<T>>,
{
    fn to_boxed_unsize(value: Self) -> Box<T> {
        Box::<U>::new(value)
    }
}

#[cfg(any(doc, not(feature = "tuple_trait")))]
mod tuple_trait {
    /// Marker trait implemented for argument tuples.
    ///
    /// Without the nightly `tuple_trait` feature, this is actually implemented for *all* T.
    /// With the nightly `tuple_trait` feature, it is an alias of [`core::marker::Tuple`].
    #[cfg_attr(docsrs, doc(cfg(all())))]
    pub trait Tuple: Sized {}

    impl<T> Tuple for T {}
}

#[cfg(all(not(doc), feature = "tuple_trait"))]
pub use core::marker::Tuple;

#[cfg(any(doc, not(feature = "tuple_trait")))]
#[doc(inline)]
pub use tuple_trait::Tuple;

/// Trait implemented by unsafe function pointers which can be called with arguments `Args`.
///
/// # Safety
/// - The trait *must not* be implemented on a type that is not `#[repr(transparent)]` with a
///   function pointer, i.e. has a different size/alignment.
///
/// - When implemented on a non-function pointer type that is `#[repr(transparent)]` to a function
///   pointer, `Args` and [`Ret`](Self::Ret) must be consistent with the function pointer.
pub unsafe trait CallWith<Args: Tuple>: FnPtr {
    /// The return type of the function.
    type Ret;

    /// Calls self.
    ///
    /// # Safety
    /// The same function-specific safety invariants must be upheld as when calling it directly.
    unsafe fn call(self, args: Args) -> Self::Ret;
}

/// Trait implemented by unsafe function pointer types of up to 12 arguments.
///
/// # Limitations
/// The trait cannot be automatically implemented for higher-kinded (i.e. `for <'a> fn`) bare
/// functions. For these, use the [`bare_hrtb!`](crate::bare_hrtb) macro to create a transparent
/// wrapper type which implements the trait.
///
/// # Safety
/// - The trait *must not* be implemented on a type that is not `#[repr(transparent)]` with a
///   function pointer, i.e. has a different size/alignment.
///
/// - When implemented on a non-function pointer type that is `#[repr(transparent)]` to a function
///   pointer, ([`CC`][`BareFn::CC`] must be consistent with the function pointer.
pub unsafe trait FnPtr: Sized + Copy + Send + Sync {
    /// Marker type for the bare function's calling convention.
    ///
    /// This is *required* to be a ZST without invariants; in particular it must be safe to create
    /// an instance via [`core::mem::zeroed`] or a reference via [`core::ptr::dangling`].
    type CC: Default + Copy + Send + Sync;

    /// Creates `Self` from an untyped pointer.
    ///
    /// # Safety
    /// The untyped pointer must point to a valid instance of `Self`.
    unsafe fn from_ptr(ptr: *const ()) -> Self;

    /// Casts `self` to an untyped pointer.
    fn to_ptr(self) -> *const ();
}

trait Sealed {}

/// Sealed trait representing the three Rust closure traits. Implemented my marker types
/// [`fn_kind::FnOnce`], [`fn_kind::FnMut`] and [`fn_kind::Fn`].
#[allow(private_bounds)]
pub trait FnKind: Sealed {}

/// Marker types representing the Rust closure traits.
pub mod fn_kind {
    /// Marker type representing a [`FnOnce`](core::ops::FnOnce).
    pub struct FnOnce;
    /// Marker type representing a [`FnMut`](core::ops::FnMut).
    pub struct FnMut;
    /// Marker type representing a [`Fn`](core::ops::Fn).
    pub struct Fn;

    impl super::Sealed for FnOnce {}
    impl super::FnKind for FnOnce {}
    impl super::Sealed for FnMut {}
    impl super::FnKind for FnMut {}
    impl super::Sealed for Fn {}
    impl super::FnKind for Fn {}
}

/// Trait alias (up to the maximum number of arguments implemented by this crate) for a Rust
/// closures with self type determined by `K`.
///
/// The purpose of this trait is to implement thunk generation traits on all three types of closures
/// at once, rather than being used directly.
pub trait FnRaw<Args: Tuple, K: FnKind> {
    type Output;

    /// Invoke the closure.
    ///
    /// # Safety
    /// - If `K` is [`fn_kind::FnOnce`], `f` must be owned. It is consumed by the call and must
    ///   never be used again.
    /// - If `K` is [`fn_kind::FnMut`], `f` must be mutably borrowed and valid for writes.
    /// - If `K` is [`fn_kind::Fn`], `f` must be immutably borrowed and valid for reads.
    unsafe fn call_raw(f: *mut Self, args: Args) -> Self::Output;
}

macro_rules! impl_fn_raw {
    (
        $num_args: tt,
        ($($id_tys:ident,)*),
        ($($tuple_idx:tt,)*),
        ($($args:ident: $tys:ty,)*),
    ) => {
        impl<R, F, $($id_tys,)*> FnRaw<($($tys,)*), fn_kind::FnOnce> for F
        where
            F: FnOnce($($tys,)*) -> R
        {
            type Output = R;

            #[inline(always)]
            #[allow(unused_variables)]
            unsafe fn call_raw(f: *mut Self, args: ($($tys,)*)) -> Self::Output {
                unsafe { f.read()($(args.$tuple_idx,)*) }
            }
        }

        impl<R, F, $($id_tys,)*> FnRaw<($($tys,)*), fn_kind::FnMut> for F
        where
            F: FnMut($($tys,)*) -> R
        {
            type Output = R;

            #[inline(always)]
            #[allow(unused_variables)]
            unsafe fn call_raw(f: *mut Self, args: ($($tys,)*)) -> Self::Output {
                unsafe { (&mut *f)($(args.$tuple_idx,)*) }
            }
        }

        impl<R, F, $($id_tys,)*> FnRaw<($($tys,)*), fn_kind::Fn> for F
        where
            F: Fn($($tys,)*) -> R
        {
            type Output = R;

            #[inline(always)]
            #[allow(unused_variables)]
            unsafe fn call_raw(f: *mut Self, args: ($($tys,)*)) -> Self::Output {
                unsafe { (&*f)($(args.$tuple_idx,)*) }
            }
        }
    };
}

variadic_generic!(impl_fn_raw!());

/// Trait that provides a bare function thunk for zero-sized closures, by conjuring a pointer to
/// them.
///
/// As with [`FnRawThunk`], it is implemented by `(CC, F)` tuples used to generate a bare function
/// thunk for a ZST closure `F`, where `CC` is a calling convention marker type.
///
/// # Safety
///
/// The trait must be implemented such that the function given by [`ZST_THUNK`](Self::ZST_THUNK)
/// follows the soundness contract described in its documentation (modulo any additional invariants
/// of the closure's body itself). This can be done by using [`core::ptr::dangling_mut`] to conjure
/// a pointer to the closure and invoking it through [`FnRaw<A, K>::call_raw`].
pub unsafe trait FnZstThunk<B: FnPtr, K: FnKind>: Sized {
    /// A bare-function code that invokes a ZST closure by conjuring a pointer to it.
    ///
    /// # Safety
    ///
    /// For this this function to be sound to call, the following must hold:
    /// - `Self` (by extension, the closure being conjured) must be a ZST;
    /// - An value/reference of the closure depending on `K` (e.g. owned value for
    ///   [`fn_kind::FnOnce`]) must be held during the call.
    /// - It must be sound to move this value/reference to the thread where the call is occurring,
    ///   which depends on the [`Send`] and [`Sync`]-ness of the closure.
    /// - If `K` is [`fn_kind::FnOnce`], the owned value must be unconditionally forgotten after the
    ///   call.
    ///
    /// The last three points ensure the conjuration of the ZST pointer cannot break any invariants
    /// specific to its type.
    const ZST_THUNK: B;
}

/// Trait implemented by `(CC, F)` tuples used to generate a bare function thunk for a
/// closure `F`, where `CC` is a calling convention marker type.
///
/// This trait is implemented through [`FnRaw<K>`] to allow writing a single implementation for
/// all closure types. Unless you are doing the same, it is preferable to use the [`FnOnceThunk`],
/// [`FnMutThunk`] and [`FnThunk`] aliases.
///
/// # Safety
/// This trait is internal to the library and is not meant to be directly implemented by downstream
/// crates.
///
/// # Why implement on tuples?
/// Implementing on (calling-convention, closure) tuples instead of only the closure is done for two
/// reasons:
/// - It allows type-inferring `B` from the calling convention and a closure with annotated
///   parameters, which is highly desirable for the constructor API of [`BareFn`](crate::BareFn) and
///   friends.
/// - The [`bare_hrtb`](crate::bare_hrtb) macro can be used by downstream crates to generate
///   implementations of this trait for specific higher-ranked bare functions. This is only possible
///   if a local type is present in both the trait generic parameters and the implementor. By
///   implementing on tuples, we can thus use a local type for the calling convention.
pub unsafe trait FnRawThunk<B: FnPtr, K: FnKind>: FnZstThunk<B, K> {
    /// ABI-specific implementation of [`jit_raw_thunk`](Self::jit_raw_thunk) for non-ZST closures.
    ///
    /// This also works for ZST closures, but avoid calling this directly as it is not optimal for
    /// them.
    fn jit_raw_sized_thunk<J: JitAlloc>(
        alloc: J,
        closure_ptr: *const (),
    ) -> jit_alloc::Result<AllocatedThunk<J>>;

    /// Given the just-in-time executable memory allocator `J` and a pointer to the closure being
    /// thunked, generate machine code to invoke it.
    ///
    /// The default implementation provides an optimization for ZST closures via [`FnZstThunk`].
    /// This skips JIT allocation and makes thunk generation zero-cost.
    #[inline(always)]
    fn jit_raw_thunk<J: JitAlloc>(
        alloc: J,
        closure_ptr: *const (),
    ) -> jit_alloc::Result<AllocatedThunk<J>> {
        if const { size_of::<Self>() == 0 } {
            Ok(AllocatedThunk::new_zst_in(
                alloc,
                Self::ZST_THUNK.to_ptr().cast(),
            ))
        }
        else {
            Self::jit_raw_sized_thunk(alloc, closure_ptr)
        }
    }
}

/// Trait alias for [`FnRawThunk<B, FnOnce>`].
///
/// # Safety
/// This trait is internal to the library and is not meant to be directly implemented by downstream
/// crates.
pub unsafe trait FnOnceThunk<B: FnPtr>: FnRawThunk<B, fn_kind::FnOnce> {
    /// Given the just-in-time executable memory allocator `J` and a pointer to the closure being
    /// thunked, generate machine code to invoke it.
    #[inline(always)]
    fn jit_once_thunk<J: JitAlloc>(
        alloc: J,
        closure_ptr: *const (),
    ) -> jit_alloc::Result<AllocatedThunk<J>> {
        <Self as FnRawThunk<B, fn_kind::FnOnce>>::jit_raw_thunk(alloc, closure_ptr)
    }
}

unsafe impl<B: FnPtr, T: FnRawThunk<B, fn_kind::FnOnce>> FnOnceThunk<B> for T {}

/// Trait alias for [`FnRawThunk<B, FnMut>`].
///
/// # Safety
/// This trait is internal to the library and is not meant to be directly implemented by downstream
/// crates.
pub unsafe trait FnMutThunk<B: FnPtr>:
    FnOnceThunk<B> + FnRawThunk<B, fn_kind::FnMut>
{
    /// Given the just-in-time executable memory allocator `J` and a pointer to the closure being
    /// thunked, generate machine code to invoke it.
    #[inline(always)]
    fn jit_mut_thunk<J: JitAlloc>(
        alloc: J,
        closure_ptr: *const (),
    ) -> jit_alloc::Result<AllocatedThunk<J>> {
        <Self as FnRawThunk<B, fn_kind::FnMut>>::jit_raw_thunk(alloc, closure_ptr)
    }
}

unsafe impl<B: FnPtr, T: FnOnceThunk<B> + FnRawThunk<B, fn_kind::FnMut>> FnMutThunk<B> for T {}

/// Trait alias for [`FnRawThunk<B, Fn>`].
///
/// # Safety
/// This trait is internal to the library and is not meant to be directly implemented by downstream
/// crates.
pub unsafe trait FnThunk<B: FnPtr>: FnMutThunk<B> + FnRawThunk<B, fn_kind::Fn> {
    /// Given the just-in-time executable memory allocator `J` and a pointer to the closure being
    /// thunked, generate machine code to invoke it.
    #[inline(always)]
    fn jit_thunk<J: JitAlloc>(
        alloc: J,
        closure_ptr: *const (),
    ) -> jit_alloc::Result<AllocatedThunk<J>> {
        <Self as FnRawThunk<B, fn_kind::Fn>>::jit_raw_thunk(alloc, closure_ptr)
    }
}

unsafe impl<B: FnPtr, T: FnMutThunk<B> + FnRawThunk<B, fn_kind::Fn>> FnThunk<B> for T {}
