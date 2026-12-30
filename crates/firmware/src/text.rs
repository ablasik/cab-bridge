//! Texts for the screen, where every letter is one byte.

use heapless::Vec;

/// The letters of a text as the screen knows them.
pub type Glyphs<const N: usize> = Vec<u8, N>;

/// On the screen a Polish letter is one byte: this value plus its place in the list.
pub const POLISH: u8 = 0x80;
pub const POLISH_LETTERS: [char; 18] = [
    'ą', 'ć', 'ę', 'ł', 'ń', 'ó', 'ś', 'ź', 'ż', 'Ą', 'Ć', 'Ę', 'Ł', 'Ń', 'Ó', 'Ś', 'Ź', 'Ż',
];

/// The byte of a letter on the screen. What it cannot show becomes '?'.
pub fn glyph(letter: char) -> u8 {
    if letter.is_ascii() {
        return u8::try_from(letter).unwrap_or(b'?');
    }
    let known = (POLISH..).zip(POLISH_LETTERS);
    known
        .into_iter()
        .find(|(_, polish)| *polish == letter)
        .map_or(b'?', |(glyph, _)| glyph)
}

/// A text for the screen, one byte for each letter, as long as it fits.
pub fn glyphs<const N: usize>(text: &str) -> Glyphs<N> {
    text.chars().take(N).map(glyph).collect()
}

/// The letter of a glyph, the other way round.
pub fn letter(glyph: u8) -> char {
    let polish = glyph.checked_sub(POLISH).map(usize::from);
    match polish {
        None => char::from(glyph),
        Some(place) => POLISH_LETTERS.get(place).copied().unwrap_or('?'),
    }
}
