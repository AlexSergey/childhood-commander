use std::cell::Cell;

use commander_core::{CancelToken, TableSort, text_order_key};

use super::{NoTable, TABLE_COLUMNS, TABLE_ROWS, Table};

fn read(text: &str) -> Result<Table, NoTable> {
    Table::read(text, false, &CancelToken::new())
}

fn refusal(text: &str) -> Option<NoTable> {
    read(text).err()
}

fn tsv(text: &str) -> Table {
    Table::read(text, true, &CancelToken::new()).unwrap()
}

fn names(table: &Table) -> Vec<&str> {
    table.columns().iter().map(|column| column.name.as_str()).collect()
}

fn row(table: &Table, row: u32) -> Vec<&str> {
    (0..u32::try_from(table.columns().len()).unwrap()).map(|column| table.cell(row, column)).collect()
}

fn numeric(table: &Table) -> Vec<bool> {
    table.columns().iter().map(|column| column.numeric).collect()
}

fn sorted(table: &Table, column: u32, descending: bool) -> Vec<&str> {
    let order = table.sorted(TableSort { column, descending }, &CancelToken::new()).unwrap();
    order.into_iter().map(|row| table.cell(row, column)).collect()
}

mod negative {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn a_text_of_one_column_is_no_table() {
        assert_eq!(refusal("name\nAnna\nBoris\n"), Some(NoTable::NotATable));
        let one = Table::read("name\nAnna\n", true, &CancelToken::new());
        assert_eq!(one.err(), Some(NoTable::NotATable));
    }

    #[test]
    fn an_empty_text_is_no_table() {
        for text in ["", "\n\n\r\n"] {
            assert_eq!(refusal(text), Some(NoTable::NotATable), "{text:?}");
        }
    }

    #[test]
    fn records_of_different_lengths_are_no_table() {
        assert_eq!(refusal("a,b\n1,2,3\n"), Some(NoTable::NotATable));
    }

    #[test]
    fn an_unbalanced_quote_at_the_start_is_no_table() {
        assert_eq!(refusal("\"a,b\n1,2\n3,4\n"), Some(NoTable::NotATable));
        assert_eq!(refusal("a,b\n\"1,2\n3,4\n"), Some(NoTable::NotATable));
    }

    #[test]
    fn an_unbalanced_quote_further_down_is_one_cell() {
        let text = format!("{}\"1,2\n3,4\n", "a,b\n".repeat(20));
        let table = read(&text).unwrap();

        assert_eq!((table.rows(), row(&table, 20)), (21, vec!["1,2\n3,4\n", ""]));
    }

    #[test]
    fn a_table_of_1001_columns_is_refused() {
        let line = vec!["1"; TABLE_COLUMNS as usize + 1].join(",");

        assert_eq!(refusal(&format!("{line}\n{line}\n")), Some(NoTable::TooManyColumns));
    }

    #[test]
    fn a_record_of_1001_fields_after_the_first_20_is_refused() {
        let line = vec!["1"; TABLE_COLUMNS as usize + 1].join(",");

        assert_eq!(refusal(&format!("{}{line}\n", "1,2\n".repeat(20))), Some(NoTable::TooManyColumns));
    }

    #[test]
    fn a_record_of_separators_alone_is_refused_before_it_is_read_whole() {
        // Left to the reader alone it would hold where each of its fields ends.
        let text = format!("{}{}", "1,2\n".repeat(20), ",".repeat(9_000_000));

        assert_eq!(refusal(&text), Some(NoTable::TooManyColumns));
        assert_eq!(refusal(&",".repeat(9_000_000)), Some(NoTable::TooManyColumns));
    }

    #[test]
    fn a_row_above_the_limit_is_refused() {
        assert_eq!(refusal(&"1,2\n".repeat(TABLE_ROWS as usize + 1)), Some(NoTable::TooManyRows));
        let named = format!("a,b\n{}", "1,2\n".repeat(TABLE_ROWS as usize + 1));
        assert_eq!(refusal(&named), Some(NoTable::TooManyRows));
    }

    #[test]
    fn a_table_of_exactly_the_limits_is_read() {
        let rows = read(&format!("a,b\n{}", "1,2\n".repeat(TABLE_ROWS as usize))).unwrap();
        assert_eq!((rows.rows(), names(&rows)), (TABLE_ROWS, vec!["a", "b"]));
        assert_eq!(row(&rows, TABLE_ROWS - 1), ["1", "2"]);

        let line = vec!["1"; TABLE_COLUMNS as usize].join(",");
        let columns = read(&format!("{line}\n{line}\n")).unwrap();
        assert_eq!((columns.rows(), columns.columns().len()), (2, TABLE_COLUMNS as usize));
    }

    #[test]
    fn a_cancelled_read_ends() {
        let cancel = CancelToken::new();
        cancel.cancel();

        assert_eq!(Table::read("a,b\n1,2\n", false, &cancel).err(), Some(NoTable::Cancelled));
    }

    #[test]
    fn a_cancelled_sort_ends() {
        let table = read("a,b\n1,2\n").unwrap();
        let cancel = CancelToken::new();
        cancel.cancel();

        assert_eq!(table.sorted(TableSort { column: 0, descending: false }, &cancel), None);
    }

    #[test]
    fn a_cancelled_sort_of_large_cells_ends_within_a_few_of_them() {
        let cell = "x".repeat(1024 * 1024);
        let table = read(&format!("a,b\n{}", format!("{cell},1\n").repeat(12))).unwrap();
        let cancel = CancelToken::new();
        let taken = Cell::new(0);

        let keys = table.keys(
            0,
            |_| {
                cancel.cancel();
                taken.set(taken.get() + 1);
                Some(())
            },
            &cancel,
        );

        assert_eq!(keys, None);
        assert!(taken.get() <= 4, "{} MiB were gone through", taken.get());
    }

    #[test]
    fn a_cell_that_is_not_there_is_empty() {
        let table = read("a,b\n1,2\n").unwrap();

        for (row, column) in [(0, 2), (1, 0), (u32::MAX, u32::MAX)] {
            assert_eq!(table.cell(row, column), "");
        }
    }

    #[test]
    fn a_table_never_prints_what_it_holds() {
        let table = read("secret,b\nsecret,2\n").unwrap();

        assert_eq!(format!("{table:?}"), "Table { rows: 1, columns: 2, .. }");
    }

    proptest! {
        #[test]
        fn any_text_is_read_or_refused(text in "[a1.,;\t|\"\n\r \u{e9}]{0,4096}", tabs: bool) {
            let table = Table::read(&text, tabs, &CancelToken::new());
            if let Ok(table) = table {
                let columns = u32::try_from(table.columns().len()).unwrap();
                for row in 0..=table.rows() {
                    for column in 0..=columns {
                        let _ = table.cell(row, column);
                    }
                }
                for descending in [false, true] {
                    let sort = TableSort { column: 0, descending };
                    let mut order = table.sorted(sort, &CancelToken::new()).unwrap();
                    order.sort_unstable();
                    prop_assert!(order.into_iter().eq(0..table.rows()));
                }
            }
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn finds_each_separator() {
        for separator in [",", ";", "\t", "|"] {
            let table = read(&["name", "age\r\nAnna", "7\r\n\r\nBoris", "8"].join(separator)).unwrap();

            assert_eq!(names(&table), ["name", "age"], "{separator:?}");
            assert_eq!((row(&table, 0), row(&table, 1)), (vec!["Anna", "7"], vec!["Boris", "8"]));
        }
    }

    #[test]
    fn the_separator_with_the_most_columns_wins() {
        let table = read("1,5;2,5;3,5\n4,5;5,5;6,5\n").unwrap();
        assert_eq!(row(&table, 0), ["1", "5;2", "5;3", "5"]);

        let table = read("a,b;c;d\n1,2;3;4\n").unwrap();
        assert_eq!(names(&table), ["a,b", "c", "d"]);

        let table = read("a,b;c\nd,e;f\n").unwrap();
        assert_eq!(row(&table, 0), ["a", "b;c"], "the comma is before the semicolon");
    }

    #[test]
    fn a_tsv_looks_for_no_separator() {
        let table = tsv("a,b,c\tx\n1,2,3\t4\t5\n");

        assert_eq!(names(&table), ["a,b,c", "x", "3"]);
        assert_eq!(row(&table, 0), ["1,2,3", "4", "5"]);
    }

    #[test]
    fn finds_the_header_over_numbers() {
        let table = read("name,age,\nAnna,7,x\n").unwrap();
        assert_eq!((names(&table), table.rows()), (vec!["name", "age", "3"], 1));

        let table = read("2024,age\nAnna,7\n").unwrap();
        assert_eq!((names(&table), table.rows()), (vec!["1", "2"], 2));
    }

    #[test]
    fn words_alone_have_no_header() {
        let table = read("name,town\nAnna,Kyiv\n").unwrap();

        assert_eq!((names(&table), table.rows()), (vec!["1", "2"], 2));
        assert_eq!(row(&table, 0), ["name", "town"]);
    }

    #[test]
    fn a_quoted_field_keeps_its_separator_quote_and_line_end() {
        let table = read("a,b\n\"x, \"\"y\"\"\r\nz\",7\n").unwrap();

        assert_eq!(row(&table, 0), ["x, \"y\"\r\nz", "7"]);
    }

    #[test]
    fn a_missing_cell_is_empty() {
        let table = read(&format!("{}x\np,q,r\n", "a,b\n".repeat(20))).unwrap();

        assert_eq!(table.columns().len(), 3);
        assert_eq!((row(&table, 0), row(&table, 20)), (vec!["a", "b", ""], vec!["x", "", ""]));
        assert_eq!(row(&table, 21), ["p", "q", "r"]);
    }

    #[test]
    fn a_decimal_comma_is_a_number_between_semicolons() {
        let table = read("a;b;c;d;e\n1,5;-2;+3.25;1e-3;1,2,3\n;4;.5;7E2;1\n").unwrap();
        assert_eq!(names(&table), ["a", "b", "c", "d", "e"]);
        assert_eq!(numeric(&table), [true, true, true, true, false]);

        let table = read("a,b,c,d\n\"1,5\",inf,0x1,1e\n2,NaN,3,4\n").unwrap();
        assert_eq!(numeric(&table), [false; 4]);

        let table = read("a,b,c\n1,,1.2.3\n,,\n").unwrap();
        assert_eq!(numeric(&table), [true, false, false], "a column of empty cells holds no number");
    }

    #[test]
    fn sorts_numbers_by_value() {
        let table = read("a;b\n10;x\n-3;x\n9,5;x\n1e1;x\n2;x\n").unwrap();

        assert_eq!(sorted(&table, 0, false), ["-3", "2", "9,5", "10", "1e1"]);
        assert_eq!(sorted(&table, 0, true), ["10", "1e1", "9,5", "2", "-3"]);
    }

    #[test]
    fn sorts_words_as_a_panel_does() {
        let table = read("a,b\nfile 10,1\nFile 9,1\n\u{e4}pfel,1\nZebra,1\nApfel,1\n").unwrap();
        let mut expected = vec!["file 10", "File 9", "\u{e4}pfel", "Zebra", "Apfel"];
        expected.sort_by_key(|text| text_order_key(text));

        assert_eq!(sorted(&table, 0, false), expected);
        assert_eq!(expected, ["Apfel", "\u{e4}pfel", "File 9", "file 10", "Zebra"]);
    }

    #[test]
    fn empty_cells_are_last_both_ways() {
        let table = read("a,b\n,x\n2,\n1,y\n").unwrap();

        assert_eq!(sorted(&table, 0, false), ["1", "2", ""]);
        assert_eq!(sorted(&table, 0, true), ["2", "1", ""]);
        assert_eq!(sorted(&table, 1, false), ["x", "y", ""]);
        assert_eq!(sorted(&table, 1, true), ["y", "x", ""]);
    }

    #[test]
    fn equal_cells_keep_the_order_of_the_file() {
        // More rows than are sorted at one go.
        let rows: String = (0..10_000).flat_map(|row| [["0,", "1,", "2,"][row % 3], "x\n"]).collect();
        let table = read(&format!("a,b\n{rows}")).unwrap();

        for descending in [false, true] {
            let order = table.sorted(TableSort { column: 0, descending }, &CancelToken::new()).unwrap();
            let mut expected: Vec<u32> = (0..10_000).collect();
            expected.sort_by_key(|row| if descending { 2 - row % 3 } else { row % 3 });
            assert_eq!(order, expected);
        }
    }

    #[test]
    fn widths_are_held_between_4_and_60() {
        let long = "x".repeat(61);
        let mut text = format!("a,\u{e9}\u{e9}\u{e9}\u{e9}\u{e9},c\n1,1,{long}\n");
        text.push_str(&"1,1,1\n".repeat(999));
        text.push_str("1,1234567,1\n");
        let widths: Vec<u16> = read(&text).unwrap().columns().iter().map(|column| column.width).collect();

        assert_eq!(widths, [4, 5, 60], "what is below the first 1 000 rows is not measured");
    }
}

#[test]
#[ignore = "a measurement, run by hand in release"]
fn measures_a_table_of_a_million_rows() {
    let text: String = (0..1_000_000_u64)
        .flat_map(|row| {
            [
                (row * 7_919 % 1_000_000).to_string(),
                ",Report ".to_owned(),
                row.to_string(),
                ",some words,1.5\n".to_owned(),
            ]
        })
        .collect();
    let started = std::time::Instant::now();
    let table = read(&text).unwrap();
    println!("read {} MB: {:?}", text.len() / 1_000_000, started.elapsed());
    for column in 0..2 {
        let started = std::time::Instant::now();
        assert!(table.sorted(TableSort { column, descending: false }, &CancelToken::new()).is_some());
        println!("sorted by column {column}: {:?}", started.elapsed());
    }
}

#[test]
#[ignore = "a measurement, run by hand in release"]
fn measures_a_line_of_separators() {
    for (name, text) in
        [("bare", ",".repeat(50_000_000)), ("quoted", format!("a,b\n\"{}\",1\n", ",".repeat(50_000_000)))]
    {
        let started = std::time::Instant::now();
        assert_eq!(read(&text).is_ok(), name == "quoted");
        println!("50 MB of separators, {name}: {:?}", started.elapsed());
    }
}
