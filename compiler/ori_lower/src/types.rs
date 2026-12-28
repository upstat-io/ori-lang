//! What Rust's types and functions are in the graph.

use ori_graph::{Number, TypeKind};
use rustc_abi::ExternAbi;
use rustc_data_structures::fx::{FxHashMap, StdEntry as Entry};
use rustc_hir::def::DefKind;
use rustc_middle::ty::print::{with_no_trimmed_paths, with_no_visible_paths};
use rustc_middle::ty::{self, GenericArgsRef, Instance, InstanceKind, Ty, TyCtxt, TypingEnv, Unnormalized};
use rustc_span::def_id::DefId;
use rustc_symbol_mangling::symbol_name_from_attrs;

use crate::bounds::can_be_called;

/// What a type is in the graph.
pub struct Shape<'tcx> {
    pub kind: TypeKind,
    /// In bytes.
    pub size: u32,
    /// The type itself, if the graph cannot look into it.
    opaque: Option<Ty<'tcx>>,
}

impl Shape<'_> {
    /// For a type that the graph cannot look into: how it is written in Rust, with the full path to where it is defined.
    pub fn name(&self) -> String {
        // By which path others can use it takes a walk through all libraries to find out.
        let defined = |ty: Ty<'_>| with_no_visible_paths!(with_no_trimmed_paths!(ty.to_string()));
        self.opaque.map(defined).unwrap_or_default()
    }
}

/// What sort of number the values of a type are, or are held as. A graph has none with more than 64 bits.
#[inline]
pub fn number<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<Number> {
    let size = |bits: Option<u64>| bits.unwrap_or_else(|| tcx.data_layout.pointer_size().bits()) as u32 / 8;
    let (kind, size) = match *ty.kind() {
        ty::Bool => (TypeKind::Bool, 1),
        ty::Char => (TypeKind::Char, 4),
        ty::Int(of) => (TypeKind::Int, size(of.bit_width())),
        ty::Uint(of) => (TypeKind::Uint, size(of.bit_width())),
        _ => return None,
    };
    (size <= 8).then_some(Number { kind, size })
}

/// What a type other than that of a function is in the graph. Fails with what is not supported about it.
pub fn shape<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Result<Shape<'tcx>, String> {
    if let Some(Number { kind, size }) = number(tcx, ty) {
        return Ok(Shape { kind, size, opaque: None });
    }
    let (kind, size, opaque) = match *ty.kind() {
        ty::Never => (TypeKind::Never, 0, None),
        ty::Tuple(parts) if parts.is_empty() => (TypeKind::Tuple, 0, None),
        ty::Ref(_, to, _) | ty::RawPtr(to, _) if to.is_sized(tcx, TypingEnv::fully_monomorphized()) => {
            (TypeKind::Opaque, tcx.data_layout.pointer_size().bytes() as u32, Some(ty))
        }
        // The front end has said what is wrong with it. There may be more to find in the code around.
        ty::Error(_) => (TypeKind::Opaque, 0, Some(ty)),
        // Their names say where they stand, with the path of the file.
        ty::Closure(..) => return Err("closures".into()),
        ty::Coroutine(id, _) if let Some(kind) = tcx.coroutine_kind(id) => return Err(kind.to_plural_string()),
        _ => return Err(format!("values of type `{}`", with_no_trimmed_paths!(ty.to_string()))),
    };
    Ok(Shape { kind, size, opaque })
}

/// What functions are called that nobody can ever call.
pub const NEVER_CALLED: &str = "functions with bounds that can never hold";

/// A function as its callers see it.
#[derive(Clone, Copy)]
pub struct Function<'tcx> {
    pub instance: Instance<'tcx>,
    pub parameters: &'tcx [Ty<'tcx>],
    pub result: Ty<'tcx>,
}

/// What the linker calls a function.
pub fn symbol<'tcx>(tcx: TyCtxt<'tcx>, function: Instance<'tcx>) -> &'tcx str {
    as_it_is(tcx.symbol_name(function).name)
}

/// The same, if the program has given the function this name itself. Any other name is made up from types, and there may
/// be none in a program with mistakes.
pub fn given_symbol<'tcx>(tcx: TyCtxt<'tcx>, function: Instance<'tcx>) -> Option<String> {
    symbol_name_from_attrs(tcx, function.def).map(|name| as_it_is(&name).to_owned())
}

/// The first character can say that the rest is to be taken as it is, which it always is here.
fn as_it_is(name: &str) -> &str {
    name.strip_prefix('\u{1}').unwrap_or(name)
}

/// The function that a type stands for, with its generic arguments. Every function has a type of its own.
pub fn named<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<(DefId, GenericArgsRef<'tcx>)> {
    match *ty.kind() {
        ty::FnDef(id, args) => Some((id, tcx.instantiate_bound_regions_with_erased(args))),
        _ => None,
    }
}

/// The functions that a function calls. It takes a while to find out which one a call leads to, and that is asked at
/// least twice of each: whether it is supported, and what it is in the graph.
#[derive(Default)]
pub struct Callees<'tcx> {
    known: FxHashMap<(DefId, GenericArgsRef<'tcx>), Function<'tcx>>,
}

impl<'tcx> Callees<'tcx> {
    /// Forgets what a function calls.
    pub fn restart(&mut self) {
        self.known.clear();
    }

    /// The function that is called when `id` is called with these generic arguments. Fails with what is not supported
    /// about it.
    pub fn find(&mut self, tcx: TyCtxt<'tcx>, id: DefId, args: GenericArgsRef<'tcx>) -> Result<Function<'tcx>, String> {
        match self.known.entry((id, args)) {
            Entry::Occupied(known) => Ok(*known.get()),
            Entry::Vacant(place) => callee(tcx, id, args).map(|function| *place.insert(function)),
        }
    }
}

fn callee<'tcx>(tcx: TyCtxt<'tcx>, id: DefId, args: GenericArgsRef<'tcx>) -> Result<Function<'tcx>, String> {
    if !matches!(tcx.def_kind(id), DefKind::Fn | DefKind::AssocFn) {
        return Err("structs and enums".into());
    }
    let instance = match Instance::try_resolve(tcx, TypingEnv::fully_monomorphized(), id, args) {
        Ok(Some(instance)) => instance,
        // The function around it is bound to something that does not hold, so it cannot be called itself.
        Ok(None) => {
            return Err(format!("calling `{}`, which nothing implements,", tcx.def_path_str_with_args(id, args)));
        }
        // The front end has said what is wrong with the implementation. How to call it is known from the trait.
        Err(_) => return declared(tcx, Instance::new_raw(id, args)),
    };
    let name = || with_no_trimmed_paths!(tcx.def_path_str(instance.def_id()));
    if tcx.intrinsic(instance.def_id()).is_some() {
        return Err(format!("the intrinsic `{}`", name()));
    }
    let InstanceKind::Item(id) = instance.def else {
        return Err(format!("calling `{}` in this way", name()));
    };
    match tcx.is_foreign_item(id) {
        // One of the crate itself is asked where it is defined.
        true if !can_be_called(tcx, id) => return Err(NEVER_CALLED.into()),
        false if !id.is_local() => return Err(format!("functions of other crates, such as `{}`", name())),
        _ => {}
    }
    function(tcx, instance)
}

/// A function of this crate or one from elsewhere that it declares. Fails with what is not supported about it.
pub fn function<'tcx>(tcx: TyCtxt<'tcx>, instance: Instance<'tcx>) -> Result<Function<'tcx>, String> {
    if instance.args.non_erasable_generics().next().is_some() {
        return Err(generic(tcx, instance.def_id()).into());
    }
    declared(tcx, instance)
}

/// What a function is called whose code depends on the types that it is used with.
pub fn generic(tcx: TyCtxt<'_>, id: DefId) -> &'static str {
    // It depends on `Self`, also where nothing else about it is generic.
    if tcx.trait_of_assoc(id).is_some() { "methods with a body in a trait" } else { "generic functions" }
}

fn declared<'tcx>(tcx: TyCtxt<'tcx>, instance: Instance<'tcx>) -> Result<Function<'tcx>, String> {
    let signature = tcx.fn_sig(instance.def_id()).instantiate(tcx, instance.args).skip_norm_wip();
    let signature = Unnormalized::new_wip(tcx.instantiate_bound_regions_with_erased(signature));
    // The function may ask for something that does not hold, and then it can never be called.
    let signature = tcx
        .try_normalize_erasing_regions(TypingEnv::fully_monomorphized(), signature)
        .map_err(|unknown| format!("types that nothing defines, such as `{}`,", unknown.get_type_for_failure()))?;
    if signature.c_variadic() {
        return Err("functions that take any number of arguments".into());
    }
    // For numbers and pointers these are all the same on the one target there is.
    let (ExternAbi::Rust | ExternAbi::C { .. } | ExternAbi::System { .. } | ExternAbi::SysV64 { .. }) = signature.abi()
    else {
        return Err(format!("the calling convention {}", signature.abi()));
    };
    for ty in signature.inputs_and_output {
        shape(tcx, ty)?;
    }
    Ok(Function { instance, parameters: signature.inputs(), result: signature.output() })
}
