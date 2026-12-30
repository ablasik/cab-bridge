//! What the lists of the profile editor share.

use crate::i18n::{self, Value};

/// The open entry of a list once the one at `gone` is taken out.
pub fn after_removal(open: Option<usize>, gone: usize) -> Option<usize> {
    open.filter(|at| *at != gone)
        .map(|at| at - usize::from(at > gone))
}

/// The first index that nothing uses.
pub fn free_index(used: impl Iterator<Item = u8>) -> u8 {
    let used: Vec<u8> = used.collect();
    (0..u8::MAX).find(|i| !used.contains(i)).unwrap_or(u8::MAX)
}

/// The hint of a topic field.
pub fn example(topic: &str) -> String {
    i18n::format("e.g. {topic}", &[Value::new("topic", topic)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_finds_a_free_index_and_keeps_its_open_entry() {
        assert_eq!(free_index([0, 2].into_iter()), 1);
        assert_eq!(
            [0, 1, 2].map(|gone| after_removal(Some(1), gone)),
            [Some(0), None, Some(1)]
        );
    }
}
