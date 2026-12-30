use cube::patterns::PATTERNS;
use gameplay::{BoardId, ChapterId, PositionId, Setup};
use std::collections::HashSet;

#[test]
fn existing_keys_are_unique_and_unknown_input_is_rejected() {
    let mut keys = HashSet::from([BoardId::RANDOM]);
    for pattern in &PATTERNS {
        let board = BoardId::parse(pattern.id).unwrap();
        assert_eq!(Setup::Pattern(pattern).board(), Some(board));
        assert_eq!(board.key(), pattern.id);
        assert!(keys.insert(board));
    }
    assert_eq!(keys.len(), 13);
    assert_eq!(Setup::Free.board(), None);
    assert_eq!(Setup::Random.board(), BoardId::parse("random"));
    for key in ["", "RANDOM", "practice", "free", "tetris "] {
        assert_eq!(BoardId::parse(key), None);
        assert_eq!(ChapterId::parse(key), None);
    }
    for i in 0..10 {
        let chapter = ChapterId::at(i).unwrap();
        assert_eq!(chapter.index(), i);
        assert_eq!(ChapterId::parse(chapter.key()), Some(chapter));
    }
    assert_eq!(ChapterId::at(10), None);
    assert_eq!(ChapterId::at(usize::MAX), None);
}

#[test]
fn changes_and_replacements_have_distinct_identities() {
    let mut key = PositionId::default();
    let first = key;
    key.advance();
    assert_eq!(first.session(), key.session());
    assert_ne!(first.revision(), key.revision());
    key.replace();
    assert_ne!(first.session(), key.session());
    assert_eq!(first.revision(), key.revision());
}
