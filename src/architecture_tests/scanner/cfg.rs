//! Which items are test-only, judged from their `cfg` attributes.

pub(in crate::architecture_tests) fn test_only(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("cfg")
            && cfg_without_tests(&attr.parse_args::<syn::Meta>().expect("valid cfg predicate"))
                == Some(false)
    })
}

// Unknown features and target predicates remain unknown: only an expression
// proven false with `test = false` can remove production from the check.
fn cfg_without_tests(predicate: &syn::Meta) -> Option<bool> {
    match predicate {
        syn::Meta::Path(path) if path.is_ident("test") => Some(false),
        syn::Meta::List(list) if list.path.is_ident("not") => {
            let nested = list
                .parse_args::<syn::Meta>()
                .expect("one cfg(not) predicate");
            cfg_without_tests(&nested).map(|enabled| !enabled)
        }
        syn::Meta::List(list) if list.path.is_ident("all") || list.path.is_ident("any") => {
            let predicates = list
                .parse_args_with(
                    syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
                )
                .expect("valid cfg predicates");
            let states: Vec<_> = predicates.iter().map(cfg_without_tests).collect();
            let decisive = list.path.is_ident("any");
            if states.contains(&Some(decisive)) {
                Some(decisive)
            } else if states.iter().all(Option::is_some) {
                Some(!decisive)
            } else {
                None
            }
        }
        _ => None,
    }
}

macro_rules! visit_production {
    ($($method:ident($node:ident)),* $(,)?) => {
        $(fn $method(&mut self, node: &'ast syn::$node) {
            if !test_only(&node.attrs) {
                visit::$method(self, node);
            }
        })*
    };
}

pub(super) use visit_production;
