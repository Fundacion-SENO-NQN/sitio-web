use crate::utils::date_spanish::format_fecha_espanol;
use chrono::NaiveDate;

#[test]
fn test_format_fecha_espanol_enero() {
    let date = NaiveDate::from_ymd_opt(2023, 1, 15).unwrap();
    assert_eq!(format_fecha_espanol(&date), "15 de enero de 2023");
}

#[test]
fn test_format_fecha_espanol_diciembre() {
    let date = NaiveDate::from_ymd_opt(2024, 12, 31).unwrap();
    assert_eq!(format_fecha_espanol(&date), "31 de diciembre de 2024");
}

#[test]
fn test_format_fecha_espanol_leap_year() {
    let date = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
    assert_eq!(format_fecha_espanol(&date), "29 de febrero de 2024");
}
