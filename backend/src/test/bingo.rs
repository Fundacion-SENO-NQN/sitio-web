use crate::models::bingo::{
    parse_bool, parse_late_payment_notice, parse_nro_bingo, parse_quotes, parse_start_month,
};

#[test]
fn parse_quotes_accepts_example_25() {
    // 25 = 0b0000_0000_0001_1001:
    // quote 1 = 01 (cash), quote 2 = 10 (bank transfer), quote 3 = 01 (cash)
    let result = parse_quotes("25").unwrap();
    assert_eq!(result, 25);
}

#[test]
fn parse_quotes_accepts_zero_and_all_valid_states() {
    assert_eq!(parse_quotes("0").unwrap(), 0);
    // All 8 quotes paid with cash: 0b0101_0101_0101_0101 = 0x5555 = 21845
    assert_eq!(parse_quotes("21845").unwrap(), 21845);
    // All 8 quotes paid by bank transfer: 0b1010_1010_1010_1010 = 0xAAAA = 43690 (u16) = -21846 (i16)
    assert_eq!(parse_quotes("43690").unwrap(), -21846);
    assert_eq!(parse_quotes("-21846").unwrap(), -21846);
    // All 8 quotes paid with unknown method: 0b1111_1111_1111_1111 = 0xFFFF = 65535 (u16) = -1 (i16)
    assert_eq!(parse_quotes("65535").unwrap(), -1);
    assert_eq!(parse_quotes("-1").unwrap(), -1);
}

#[test]
fn parse_quotes_accepts_unknown_method_bit_pair_11() {
    // 3 = 0b11 in first quote (paid with unknown method "?")
    assert_eq!(parse_quotes("3").unwrap(), 3);
    // 27 = 0b0001_1011 (first quote is 11)
    assert_eq!(parse_quotes("27").unwrap(), 27);
    // 8th quote is 11: 0b1100_0000_0000_0000 = 49152 (u16) = -16384 (i16)
    assert_eq!(parse_quotes("49152").unwrap(), -16384);
}

#[test]
fn parse_quotes_rejects_out_of_range_and_non_numeric() {
    assert!(parse_quotes("70000").is_err());
    assert!(parse_quotes("-40000").is_err());
    assert!(parse_quotes("abc").is_err());
}

#[test]
fn parse_start_month_validates_range() {
    assert_eq!(parse_start_month("1").unwrap(), 1);
    assert_eq!(parse_start_month("12").unwrap(), 12);
    assert_eq!(parse_start_month("13").unwrap(), 13);
    assert_eq!(parse_start_month("16").unwrap(), 16);
    assert!(parse_start_month("0").is_err());
    assert!(parse_start_month("17").is_err());
}

#[test]
fn parse_nro_bingo_validates_non_negative() {
    assert_eq!(parse_nro_bingo("0").unwrap(), 0);
    assert_eq!(parse_nro_bingo("42").unwrap(), 42);
    assert!(parse_nro_bingo("-1").is_err());
}

#[test]
fn parse_late_payment_notice_validates_range() {
    assert_eq!(parse_late_payment_notice("0").unwrap(), 0);
    assert_eq!(parse_late_payment_notice("15").unwrap(), 15);
    assert_eq!(parse_late_payment_notice("31").unwrap(), 31);
    assert!(parse_late_payment_notice("-1").is_err());
    assert!(parse_late_payment_notice("32").is_err());
}

#[test]
fn parse_bool_accepts_valid_values_and_rejects_invalid() {
    assert!(parse_bool("true", "err").unwrap());
    assert!(parse_bool(" TRUE ", "err").unwrap());
    assert!(parse_bool("1", "err").unwrap());
    assert!(!parse_bool("false", "err").unwrap());
    assert!(!parse_bool(" False ", "err").unwrap());
    assert!(!parse_bool("0", "err").unwrap());
    assert!(parse_bool("", "err").is_err());
    assert!(parse_bool("yes", "err").is_err());
}
