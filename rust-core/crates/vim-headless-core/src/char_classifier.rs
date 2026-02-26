#[derive(Copy, Clone, Eq, PartialEq, PartialOrd, Ord, Debug)]
pub(crate) enum CharKind {
    Whitespace,
    Punctuation,
    Word,
}

#[derive(Default, Debug, Copy, Clone)]
pub(crate) struct CharClassifier {
    ignore_punctuation: bool,
}

impl CharClassifier {
    pub(crate) fn new() -> Self {
        Self {
            ignore_punctuation: false,
        }
    }

    pub(crate) fn ignore_punctuation(self, ignore_punctuation: bool) -> Self {
        Self { ignore_punctuation }
    }

    pub(crate) fn kind_with(&self, character: char, ignore_punctuation: bool) -> CharKind {
        if character.is_alphanumeric() || character == '_' {
            return CharKind::Word;
        }

        if character.is_whitespace() {
            return CharKind::Whitespace;
        }

        if ignore_punctuation {
            CharKind::Word
        } else {
            CharKind::Punctuation
        }
    }

    pub(crate) fn kind(&self, character: char) -> CharKind {
        self.kind_with(character, self.ignore_punctuation)
    }
}
