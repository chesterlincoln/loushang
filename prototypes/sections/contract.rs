mod model;
use model::{Answer::*, Desk, File};

fn report() -> [File; 4] {
    [(9, 16), (1, 0), (1, 6), (1, 7)].map(|(hit, total)| File {
        hit,
        total,
        version: 1,
    })
}

#[test]
fn view_ends_do_not_read_again() {
    let mut d = Desk::default();
    let files = report();
    for (key, want) in [
        ("+", Select),
        ("1", Lines(9, 14)),
        ("+", Lines(15, 16)),
        ("+", Last),
        ("0", Invalid),
        ("p", Invalid),
        ("-", Lines(9, 14)),
        ("-", Lines(3, 8)),
        ("-", Lines(1, 6)),
        ("-", First),
        ("+", Lines(7, 12)),
        ("2", Empty),
        ("-", Empty),
        ("+", Empty),
        ("n", Page),
        ("+", Select),
        ("1", Invalid),
        ("3", Lines(1, 6)),
        ("+", Last),
        ("4", Lines(1, 6)),
        ("+", Lines(7, 7)),
        ("p", Page),
        ("-", Select),
    ] {
        assert_eq!(d.enter(key, &files), want, "{key}");
    }
    assert_eq!(d.reads, 10);
}

#[test]
fn another_selection_does_not_refresh_the_version() {
    for path in [vec!["+"], vec!["2", "1"], vec!["n", "p", "1"]] {
        let mut d = Desk::default();
        let mut files = report();
        assert_eq!(d.enter("1", &files), Lines(9, 14));
        files[0].version = 2;
        for key in &path[..path.len() - 1] {
            assert_ne!(d.enter(key, &files), Stop);
        }
        assert_eq!(d.enter(path.last().unwrap(), &files), Stop);
        assert_eq!(d.enter("l", &files), Stop);
    }
}

#[test]
fn fresh_observation_discards_selection_and_version() {
    for key in ["l", "/needle", "r"] {
        let mut d = Desk::default();
        let mut files = report();
        assert_eq!(d.enter("1", &files), Lines(9, 14));
        files[0].version = 2;
        assert_eq!(d.enter(key, &files), Page);
        assert_eq!(d.enter("+", &files), Select);
        assert_eq!(d.enter("1", &files), Lines(9, 14));
    }
}
