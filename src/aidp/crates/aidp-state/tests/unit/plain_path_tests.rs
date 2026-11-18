use super::*;

#[test]
fn a_verbatim_path_becomes_its_plain_spelling() {
    let table = [
        (r"\\?\C:\Users\me\vault", r"C:\Users\me\vault"),
        (r"\\?\c:\x", r"c:\x"),
        (r"\\?\C:\", r"C:\"),
        (r"\\?\UNC\server\share\x", r"\\server\share\x"),
        (r"\\?\unc\localhost\D$\t", r"\\localhost\D$\t"),
        (r"//?/C:/x/y", r"C:/x/y"),
        (r"\\?\UNC\server\share", r"\\server\share"),
        (r"C:\Users\me", r"C:\Users\me"),
        (r"\\server\share\x", r"\\server\share\x"),
        (r"\\?\Volume{1234}\x", r"\\?\Volume{1234}\x"),
        (r"\\?\UNC", r"\\?\UNC"),
        (r"\\?\UNCX\a", r"\\?\UNCX\a"),
        (r"\\.\pipe\name", r"\\.\pipe\name"),
        ("/home/me/vault", "/home/me/vault"),
        ("", ""),
        ("é", "é"),
        (r"\\?\é", r"\\?\é"),
    ];
    for (input, expected) in table {
        assert_eq!(plain_path_str(input), expected, "{input}");
        assert_eq!(plain_path(Path::new(input)), Path::new(expected), "{input}");
    }
}

#[test]
fn a_plain_path_never_becomes_a_malformed_unc_path() {
    for input in [
        r"\\?\UNC\server\share\x",
        r"\\?\C:\x",
        r"\\server\share",
        r"D:\a",
    ] {
        assert!(
            !plain_path_str(input).starts_with("UNC\\"),
            "{input} -> {}",
            plain_path_str(input)
        );
        assert_eq!(
            plain_path_str(&plain_path_str(input)),
            plain_path_str(input)
        );
    }
}

#[test]
fn a_stored_malformed_unc_path_is_put_back() {
    let table = [
        (r"UNC\localhost\D$\t\e2e", r"\\localhost\D$\t\e2e"),
        (r"\\?\UNC\localhost\D$\t", r"\\localhost\D$\t"),
        (r"\\?\D:\t", r"D:\t"),
        (r"UNC\", r"UNC\"),
        (r"UNC", "UNC"),
        (r"D:\UNC\x", r"D:\UNC\x"),
        (r"/srv/UNC\x", r"/srv/UNC\x"),
    ];
    for (input, expected) in table {
        assert_eq!(repair_stored_path(input), expected, "{input}");
    }
}

#[test]
fn two_spellings_of_one_path_are_the_same_path() {
    let same = [
        (r"C:\Users\me\vault", r"\\?\C:\Users\me\vault"),
        (r"C:\Users\me\vault", r"c:/users/ME/vault/"),
        (r"\\?\UNC\server\share\v", r"\\server\share\v"),
        (r"\\?\UNC\server\share\v", r"//SERVER/share/v\"),
        (r"\\?\C:\v", r"\\?\c:\V"),
        (r"C:\", r"\\?\C:\"),
        ("/home/me/v", "/home/me/v/"),
    ];
    for (left, right) in same {
        assert!(same_path(left, right), "{left} == {right}");
        assert!(same_path(right, left), "{right} == {left}");
    }
}

#[test]
fn different_paths_are_never_the_same_path() {
    let different = [
        (r"C:\Users\me\vault", r"C:\Users\me\vault2"),
        (r"C:\Users\me\vault", r"C:\Users\me"),
        (r"C:\v", r"D:\v"),
        (r"\\server\share\v", r"\\server\other\v"),
        (r"\\?\UNC\server\share\v", r"UNC\server\share\v"),
        ("/home/me/v", "/home/me/V"),
        ("/home/me/v", "/home/me/v2"),
    ];
    for (left, right) in different {
        assert!(!same_path(left, right), "{left} != {right}");
    }
}

#[test]
fn under_follows_component_boundaries_and_windows_case_rules() {
    assert_eq!(
        path_under(r"D:\AIDP\Vault\x", r"d:/aidp/vault"),
        Some(r"\x")
    );
    assert_eq!(path_under(r"D:\AIDP\Vault2", r"D:\AIDP\Vault"), None);
    assert_eq!(path_under(r"D:\AIDP\Vault", r"D:\AIDP\Vault"), Some(""));
    assert_eq!(path_under("/a/Vault/x", "/a/vault"), None);
    assert_eq!(path_under("/a/vault/x", "/a/vault"), Some("/x"));
    assert_eq!(
        path_under(r"\\SERVER\share\x", r"\\server\Share"),
        Some(r"\x")
    );
}

#[test]
fn trailing_separators_are_trimmed_but_a_root_survives() {
    assert_eq!(trim_separators(r"C:\a\"), r"C:\a");
    assert_eq!(trim_separators("/a//"), "/a");
    assert_eq!(trim_separators("/"), "/");
    assert_eq!(trim_separators(r"\"), r"\");
}
