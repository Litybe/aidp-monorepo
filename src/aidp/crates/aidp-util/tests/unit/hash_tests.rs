use super::*;

#[test]
fn bytes_are_spelled_in_lowercase_with_their_leading_zero() {
    assert_eq!(hex(&[0, 10, 255]), "000aff");
    assert_eq!(hex(&[]), "");
}

#[test]
fn a_digest_matches_the_published_vectors() {
    assert_eq!(
        sha256_hex("abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex([]),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}
