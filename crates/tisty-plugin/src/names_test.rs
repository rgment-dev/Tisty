use super::*;

#[test]
fn the_name_of_tisty_or_of_an_official_is_taken_in_every_language() {
    for name in [
        "Tisty",
        "Agents",
        "Agentes",
        "Diario",
        "Journal",
        "Idées",
        "Diagrammes",
        "Brain",
        "Visor del cerebro",
        "Brainsty",
    ] {
        assert!(passes_for_tistys(name), "{name}");
    }
}

#[test]
fn a_name_dressed_up_to_read_the_same_is_taken_too() {
    for name in [
        "TISTY",
        "T i s t y",
        "Tísty",
        "T1sty",
        "Tlsty",
        "Тіѕту",
        "Ｔｉｓｔｙ",
        "ideas",
        "Idees",
        "Diagrams!",
        "Tisty Diary",
        "Diario (Tisty)",
        "Brain-Viewer",
        "Tisty™",
        "Tisty's Diary",
        "Diary by Tisty",
        "Diario de Tisty",
        "Extension officielle Tisty",
        "Ideas (oficial)",
        "TistyDiary",
    ] {
        assert!(passes_for_tistys(name), "{name}");
    }
}

#[test]
fn a_name_that_only_mentions_tisty_or_an_official_is_free() {
    for name in [
        "Kanban board",
        "Kanban for Tisty",
        "Diary for Tisty",
        "Ideas para Tisty",
        "Kanban de Tisty",
        "Official recipes",
        "The app",
        "Dream diary",
        "Ideas for dinner",
        "Travel agents",
        "日記",
        "***",
    ] {
        assert!(!passes_for_tistys(name), "{name}");
    }
}

#[test]
fn only_an_account_that_reads_as_tisty_itself_is_taken_for_it() {
    for account in ["Tisty", "tisty", "ti-sty", "t1sty", "Тіѕту"] {
        assert!(reads_as_tisty(account), "{account}");
    }
    for account in ["rgment-dev", "ideas", "tisty-fan", "ana-gh"] {
        assert!(!reads_as_tisty(account), "{account}");
    }
}
