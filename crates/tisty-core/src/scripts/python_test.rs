use super::misnamed;

#[test]
fn a_script_of_python_that_names_another_encoding_says_at_which_line() {
    for (top, line) in [
        ("# -*- coding: latin-1 -*-\n", 1),
        ("# encoding=cp1252", 1),
        ("\u{feff}# coding: utf8\n", 1),
        ("#!/usr/bin/env python3\r\n# coding: latin-1\r\n", 2),
        ("#!/usr/bin/env python3\r# coding: latin-1\r", 2),
        (
            "#!/usr/bin/env python3\n# vim: set fileencoding=utf8 :\n",
            2,
        ),
        ("\n \t\u{c}# coding: latin-1\n", 2),
        (
            "# how coding: is said, coding: latin-1\n# coding: utf-8\n",
            1,
        ),
    ] {
        assert_eq!(misnamed("guard.py", top), Some(line), "{top:?}");
        assert_eq!(misnamed("guard.sh", top), None, "{top:?}");
    }
}

#[test]
fn one_that_names_utf_8_or_nothing_is_taken() {
    for top in [
        "",
        "import os",
        "# -*- coding: utf-8 -*-",
        "# coding: UTF_8\n# coding: latin-1\n",
        "# coding: utf-8-unix",
        "#!/usr/bin/env python3\n# vim: set fileencoding=utf-8 :",
        "import os\n# coding: latin-1\n",
        "said = 'coding: latin-1'\n",
        "# one\n# two\n# coding: latin-1\n",
        "# the coding of this one\n",
        "# coding:\n",
    ] {
        assert_eq!(misnamed("guard.py", top), None, "{top:?}");
    }
}
