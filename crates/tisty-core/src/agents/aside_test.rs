use super::*;
use crate::mirror::{Grant, named};

const HERE: &str = "machine-here";

fn whose() -> Whose {
    Whose {
        plugin: "agents".into(),
        loose: false,
    }
}

struct Here(tempfile::TempDir);

impl Here {
    fn new() -> Self {
        let one = Self(tempfile::tempdir().unwrap());
        let mut ledger = Ledger::fresh(HERE);
        ledger.consent(true);
        ledger.keep(one.data()).unwrap();
        one
    }

    fn data(&self) -> &Path {
        self.0.path()
    }

    fn home(&self) -> PathBuf {
        self.0.path().join("mirrors")
    }

    fn ledger(&self) -> PathBuf {
        Ledger::kept_at(self.data())
    }

    fn aside(&self) -> Result<bool, Unread> {
        put_aside((self.data(), &self.home(), HERE), &whose())
    }

    fn names(&self) -> Vec<String> {
        let all = std::fs::read_dir(self.ledger().parent().unwrap()).unwrap();
        let mut all: Vec<_> = all
            .map(|one| one.unwrap().file_name().into_string().unwrap())
            .collect();
        all.sort();
        all
    }
}

#[test]
fn a_damaged_book_is_put_beside_itself_as_it_was_and_never_over_another() {
    let here = Here::new();
    let beside = ["ledger.kept-unread", "ledger.kept-unread-2"];
    let damaged = ["{", ""];
    for said in damaged {
        std::fs::write(here.ledger(), said).unwrap();
        assert_eq!(here.aside(), Ok(true));
        assert!(!here.ledger().exists());
    }
    assert_eq!(here.names(), beside);
    for (name, said) in beside.iter().zip(damaged) {
        let at = here.ledger().with_file_name(name);
        assert_eq!(std::fs::read_to_string(at).unwrap(), said);
    }
}

#[test]
fn one_that_reads_is_away_or_is_of_another_time_or_computer_stays() {
    let here = Here::new();
    let good = std::fs::read_to_string(here.ledger()).unwrap();
    let newer = good.replacen('{', "{\"something_new\": 1,", 1);
    for said in [good.clone(), newer, good.replace(HERE, "another")] {
        std::fs::write(here.ledger(), &said).unwrap();
        assert_eq!(here.aside(), Ok(false));
        assert_eq!(std::fs::read_to_string(here.ledger()).unwrap(), said);
    }
    std::fs::remove_file(here.ledger()).unwrap();
    assert_eq!(here.aside(), Ok(false));
    std::fs::create_dir(here.ledger()).unwrap();
    assert_eq!(here.aside(), Ok(false));
    assert!(here.ledger().is_dir());
}

#[test]
fn every_yes_of_its_mirrors_goes_and_what_went_over_is_forgotten() {
    let here = Here::new();
    let name = named(&whose(), "claude-main");
    let grant = || Grant {
        said: "print".into(),
        ..Grant::default()
    };
    Book::change(&here.home(), HERE, |book| {
        book.began(&name, grant());
        book.grant("other/one", Some(grant()));
    })
    .unwrap();
    Went::open(here.data(), HERE)
        .unwrap()
        .keep(here.data())
        .unwrap();
    std::fs::write(here.ledger(), "{").unwrap();

    assert_eq!(here.aside(), Ok(true));

    let book = Book::open(&here.home(), HERE).unwrap();
    assert!(book.granted(&name, "print").is_none());
    assert!(book.granted("other/one", "print").is_some());
    assert_eq!(here.names(), ["ledger.kept-unread"]);
}
