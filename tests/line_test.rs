use chess_engine::movegen::attacks::LINE;
pub use chess_engine::uci;

#[test]
fn test_lines() {
    // Same file: e-file
    assert_eq!(
        LINE[4][60],
        0x1010101010101010
    );

    // Same rank: rank 1
    assert_eq!(
        LINE[0][7],
        0x00000000000000FF
    );

    // a1-h8 diagonal
    assert_eq!(
        LINE[0][63],
        0x8040201008040201
    );

    // h1-a8 diagonal
    assert_eq!(
        LINE[7][56],
        0x0102040810204080
    );

    // Not aligned
    assert_eq!(
        LINE[0][10], // a1 -> c2
        0
    );
}