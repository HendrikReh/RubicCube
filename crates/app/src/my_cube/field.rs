//! One line of text. Keys arrive in order with every other action, so a Return
//! in the same frame as the last letter submits all of it.

/// A key that means something while a line is being typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Insert(char),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    /// Everything before the cursor.
    Clear,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    text: String,
    /// Byte offset, always between two characters.
    cursor: usize,
    limit: usize,
}

impl Field {
    /// `limit` is in bytes, as in the documents a text ends up in.
    pub fn new(text: &str, limit: usize) -> Self {
        Self { text: text.to_owned(), cursor: text.len(), limit }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Before and after the cursor.
    pub fn parts(&self) -> (&str, &str) {
        self.text.split_at(self.cursor)
    }

    fn before(&self) -> usize {
        self.text[..self.cursor].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn after(&self) -> usize {
        self.text[self.cursor..].chars().next().map_or(self.cursor, |c| self.cursor + c.len_utf8())
    }

    pub fn press(&mut self, key: Key) {
        match key {
            Key::Insert(c) => {
                if !c.is_control() && self.text.len() + c.len_utf8() <= self.limit {
                    self.text.insert(self.cursor, c);
                    self.cursor += c.len_utf8();
                }
            }
            Key::Backspace => {
                let start = self.before();
                self.text.replace_range(start..self.cursor, "");
                self.cursor = start;
            }
            Key::Delete => {
                let end = self.after();
                self.text.replace_range(self.cursor..end, "");
            }
            Key::Clear => {
                self.text.replace_range(..self.cursor, "");
                self.cursor = 0;
            }
            Key::Left => self.cursor = self.before(),
            Key::Right => self.cursor = self.after(),
            Key::Home => self.cursor = 0,
            Key::End => self.cursor = self.text.len(),
        }
    }

    /// Pasted lines become one. Anything over the limit is left out.
    pub fn paste(&mut self, text: &str) {
        for c in text.trim().chars() {
            self.press(Key::Insert(if c.is_whitespace() { ' ' } else { c }));
        }
    }
}

/// Writes nothing that could be seen: spaces, and marks that only join or
/// separate letters or turn their direction.
pub fn is_invisible(c: char) -> bool {
    c.is_whitespace()
        || c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
            | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}'
            | '\u{e0000}'..='\u{e0fff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_respect_characters_and_the_limit() {
        let mut field = Field::new("Bü", 8);
        field.press(Key::Insert('r'));
        field.press(Key::Insert('o'));
        field.press(Key::Left);
        field.press(Key::Left);
        field.press(Key::Backspace);
        assert_eq!(field.parts(), ("B", "ro"));
        field.press(Key::Insert('ü'));
        field.press(Key::Delete);
        assert_eq!(field.text(), "Büo");
        field.press(Key::End);
        field.paste(" a\nb\u{7}cdef ");
        assert_eq!(field.text(), "Büoa bc");
        field.press(Key::Insert('ü'));
        assert_eq!(field.text().len(), 8, "two bytes no longer fit");
        field.press(Key::Home);
        field.press(Key::Backspace);
        field.press(Key::Right);
        field.press(Key::Clear);
        assert_eq!(field.parts(), ("", "üoa bc"));
    }
}
