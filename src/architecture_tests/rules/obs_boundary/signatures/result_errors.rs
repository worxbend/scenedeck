//! `Result` errors a signature outside `obs` is allowed to name.

use syn::spanned::Spanned;

use super::Offence;

/// Record a `Result` error that is not `AppError` or `ObsRequestError`.
pub(super) fn note(ty: &syn::Type, offences: &mut Vec<Offence>) {
    let mut errors = Vec::new();
    collect(ty, &mut errors);
    for error in errors {
        if !allowed(error) {
            offences.push(Offence {
                line: error.span().start().line,
                reason: "Result error is not AppError or ObsRequestError",
            });
        }
    }
}

fn allowed(ty: &syn::Type) -> bool {
    let mut current = ty;
    loop {
        current = match current {
            syn::Type::Reference(reference) => &reference.elem,
            syn::Type::Paren(paren) => &paren.elem,
            syn::Type::Group(group) => &group.elem,
            _ => break,
        };
    }
    let syn::Type::Path(path) = current else {
        return false;
    };
    let Some(segment) = path.path.segments.last() else {
        return false;
    };
    matches!(segment.arguments, syn::PathArguments::None)
        && (segment.ident == "AppError" || segment.ident == "ObsRequestError")
}

fn collect<'a>(ty: &'a syn::Type, errors: &mut Vec<&'a syn::Type>) {
    match ty {
        syn::Type::Path(path) => {
            if result_has_no_error_type(path) {
                errors.push(ty);
            }
            collect_segment(&path.path, errors);
        }
        syn::Type::Tuple(tuple) => {
            for element in &tuple.elems {
                collect(element, errors);
            }
        }
        syn::Type::Reference(reference) => collect(&reference.elem, errors),
        syn::Type::Paren(paren) => collect(&paren.elem, errors),
        syn::Type::Group(group) => collect(&group.elem, errors),
        syn::Type::Slice(slice) => collect(&slice.elem, errors),
        syn::Type::Array(array) => collect(&array.elem, errors),
        syn::Type::Ptr(pointer) => collect(&pointer.elem, errors),
        syn::Type::ImplTrait(impl_trait) => collect_bounds(&impl_trait.bounds, errors),
        syn::Type::TraitObject(trait_object) => collect_bounds(&trait_object.bounds, errors),
        syn::Type::FnPtr(function) => {
            if let syn::ReturnType::Type(_, output) = &function.output {
                collect(output, errors);
            }
        }
        _ => {}
    }
}

fn collect_bounds<'a>(
    bounds: &'a syn::punctuated::Punctuated<syn::TypeParamBound, syn::token::Plus>,
    errors: &mut Vec<&'a syn::Type>,
) {
    for bound in bounds {
        if let syn::TypeParamBound::Trait(bound) = bound {
            collect_segment(&bound.path, errors);
        }
    }
}

fn result_has_no_error_type(path: &syn::TypePath) -> bool {
    let Some(segment) = path.path.segments.last() else {
        return false;
    };
    if segment.ident != "Result" {
        return false;
    }
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return true;
    };
    arguments
        .args
        .iter()
        .filter(|argument| {
            matches!(
                argument,
                syn::GenericArgument::Type(_) | syn::GenericArgument::AssocType(_)
            )
        })
        .nth(1)
        .is_none()
}

fn collect_segment<'a>(path: &'a syn::Path, errors: &mut Vec<&'a syn::Type>) {
    let Some(segment) = path.segments.last() else {
        return;
    };
    match &segment.arguments {
        syn::PathArguments::AngleBracketed(arguments) => {
            let mut type_args = Vec::new();
            for argument in &arguments.args {
                match argument {
                    syn::GenericArgument::Type(ty) => type_args.push(ty),
                    syn::GenericArgument::AssocType(binding) => type_args.push(&binding.ty),
                    syn::GenericArgument::Constraint(constraint) => {
                        collect_bounds(&constraint.bounds, errors);
                    }
                    _ => {}
                }
            }
            if segment.ident == "Result" {
                errors.extend(type_args.get(1).copied());
            }
            for ty in type_args {
                collect(ty, errors);
            }
        }
        syn::PathArguments::Parenthesized(arguments) => {
            if let syn::ReturnType::Type(_, ty) = &arguments.output {
                collect(ty, errors);
            }
        }
        syn::PathArguments::None => {}
    }
}
