//! What Clippy has no lint for: a tuple as a type. Its fields have no names, so two numbers or two texts can change places
//! and nothing says so. Checked in signatures, fields, aliases, constants and annotated variables, not in tests.

use std::path::{Path, PathBuf};

use syn::spanned::Spanned as _;
use syn::visit::{self, Visit};

use crate::{Done, Error, root};

/// A tuple in the code.
struct Found {
    file: PathBuf,
    line: usize,
}

#[derive(Default)]
struct Tuples {
    lines: Vec<usize>,
}

fn only_for_tests(attributes: &[syn::Attribute]) -> bool {
    attributes.iter().any(|a| {
        let test = |tokens: &syn::MetaList| tokens.tokens.to_string() == "test";
        a.path().is_ident("test")
            || a.path().is_ident("cfg") && a.meta.require_list().is_ok_and(test)
    })
}

fn takes_apart(pattern: &syn::Pat) -> bool {
    matches!(pattern, syn::Pat::Type(typed) if matches!(*typed.pat, syn::Pat::Tuple(_)))
}

impl<'a> Visit<'a> for Tuples {
    fn visit_item_mod(&mut self, module: &'a syn::ItemMod) {
        if !only_for_tests(&module.attrs) {
            visit::visit_item_mod(self, module);
        }
    }

    fn visit_item_fn(&mut self, function: &'a syn::ItemFn) {
        if !only_for_tests(&function.attrs) {
            visit::visit_item_fn(self, function);
        }
    }

    /// A trait of another crate decides what its functions take and give.
    fn visit_item_impl(&mut self, implementation: &'a syn::ItemImpl) {
        if implementation.trait_.is_none() {
            return visit::visit_item_impl(self, implementation);
        }
        for item in &implementation.items {
            if let syn::ImplItem::Fn(function) = item {
                self.visit_block(&function.block);
            } else {
                self.visit_impl_item(item);
            }
        }
    }

    /// `let (a, b): (Vec<_>, Vec<_>) = ...` gives every part its name on the spot.
    fn visit_local(&mut self, local: &'a syn::Local) {
        if !takes_apart(&local.pat) {
            self.visit_pat(&local.pat);
        }
        if let Some(start) = &local.init {
            self.visit_local_init(start);
        }
    }

    fn visit_expr_closure(&mut self, closure: &'a syn::ExprClosure) {
        let named = closure.inputs.iter().filter(|input| !takes_apart(input));
        named.for_each(|input| self.visit_pat(input));
        self.visit_return_type(&closure.output);
        self.visit_expr(&closure.body);
    }

    fn visit_type_tuple(&mut self, tuple: &'a syn::TypeTuple) {
        if tuple.elems.len() > 1 {
            self.lines.push(tuple.span().start().line);
        }
        visit::visit_type_tuple(self, tuple);
    }
}

fn in_folder(folder: &Path, found: &mut Vec<Found>) -> Result<(), Error> {
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            in_folder(&path, found)?;
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if !name.ends_with(".rs") || name.ends_with("tests.rs") {
            continue;
        }
        let file = syn::parse_file(&std::fs::read_to_string(&path)?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let mut tuples = Tuples::default();
        tuples.visit_file(&file);
        found.extend(tuples.lines.into_iter().map(|line| Found {
            file: path.clone(),
            line,
        }));
    }
    Ok(())
}

pub fn check() -> Done {
    let mut found = vec![];
    for entry in std::fs::read_dir(root().join("crates"))? {
        let source = entry?.path().join("src");
        if source.exists() {
            in_folder(&source, &mut found)?;
        }
    }
    if found.is_empty() {
        println!("no tuple stands for a type");
        return Ok(());
    }
    for Found { file, line } in &found {
        let file = file.strip_prefix(root()).unwrap_or(file);
        eprintln!(
            "{}:{line}: a tuple as a type, give it a struct",
            file.display()
        );
    }
    Err(format!("{} tuples", found.len()).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tuple_is_found_but_not_in_a_test() {
        let code = "
            type Mass = (f64, f64);
            fn unit() -> Result<(), Error> { let a: Vec<(u8, u8)> = vec![]; }
            fn named() { let (a, b): (u8, u8) = (1, 2); }
            fn size((w, h): (u8, u8)) {}
            impl Device for Net { fn receive() -> (u8, u8) { let a: (u8, u8); } }
            #[cfg(test)]
            mod tests { fn pair() -> (u8, u8) { (1, 2) } }
        ";
        let mut tuples = Tuples::default();
        tuples.visit_file(&syn::parse_file(code).unwrap());
        assert_eq!(tuples.lines, [2, 3, 5, 6]);
    }
}
