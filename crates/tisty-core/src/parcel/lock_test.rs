use super::*;

const NUMBER: &str = "123456";
const HEADER: usize = 8 + 1 + 16 + 19;

fn sealed(room: &Path, plain: &[u8]) -> Vec<u8> {
    let (from, into) = (room.join("plain"), room.join("sealed"));
    std::fs::write(&from, plain).unwrap();
    shut(&from, &into, NUMBER, &Along::default()).unwrap();
    std::fs::read(into).unwrap()
}

fn unsealed(room: &Path, said: &[u8]) -> Result<Vec<u8>> {
    let (from, into) = (room.join("arrived"), room.join("back"));
    std::fs::write(&from, said).unwrap();
    opened(&from, &into, Some(NUMBER), &Along::default())?;
    Ok(std::fs::read(into).unwrap())
}

#[test]
fn what_is_sealed_comes_back_whole_on_either_side_of_a_block() {
    let room = tempfile::tempdir().unwrap();
    for (long, blocks) in [
        (0, 1),
        (1, 1),
        (BLOCK - 1, 1),
        (BLOCK, 2),
        (BLOCK + 1, 2),
        (2 * BLOCK, 3),
    ] {
        let plain: Vec<u8> = (0..long).map(|at| (at % 251) as u8).collect();
        let said = sealed(room.path(), &plain);
        assert_eq!(said.len(), HEADER + long + blocks * TAG, "{long} bytes");
        assert!(
            unsealed(room.path(), &said).unwrap() == plain,
            "{long} bytes"
        );
    }
}

#[test]
fn a_parcel_cut_at_a_block_does_not_pass_for_a_shorter_one() {
    let room = tempfile::tempdir().unwrap();
    let said = sealed(room.path(), &vec![7; 2 * BLOCK]);
    let cut = &said[..HEADER + BLOCK + TAG];
    assert!(unsealed(room.path(), cut).is_err());
}

#[test]
fn a_header_cut_short_is_not_a_parcel() {
    let room = tempfile::tempdir().unwrap();
    let said = sealed(room.path(), b"minutes");
    for kept in [0, 7, 8, 9, 24, 25, HEADER - 1] {
        assert!(
            matches!(
                unsealed(room.path(), &said[..kept]),
                Err(Error::NotAParcel(_))
            ),
            "{kept} bytes"
        );
    }
}

#[test]
fn sealing_the_same_twice_shares_neither_salt_nor_head() {
    let room = tempfile::tempdir().unwrap();
    let one = sealed(room.path(), b"minutes");
    let other = sealed(room.path(), b"minutes");
    assert_eq!(one[..9], other[..9]);
    assert_ne!(one[9..25], other[9..25]);
    assert_ne!(one[25..HEADER], other[25..HEADER]);
}
