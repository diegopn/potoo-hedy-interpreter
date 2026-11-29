use potoo_hedy_interpreter::{Level, Vocabulary, parse};

#[test]
fn public_api_parses_level_fourteen_range_iteration() {
    parse(
        "for i in range(0, 3):\n  print(i)",
        Level::Fourteen,
        &Vocabulary::english(),
    )
    .expect("level-14 range loop should parse");
}
