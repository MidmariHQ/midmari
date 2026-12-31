//! A table in a file that a spreadsheet opens (CSV, as in RFC 4180).

use std::fmt::Write as _;
use std::io::Result;
use std::path::Path;

/// The mark that tells a spreadsheet that the letters are UTF-8.
const MARK: char = '\u{feff}';

/// Writes the rows, with the names of the columns as the first one.
pub fn write(rows: &[Vec<String>], path: &Path) -> Result<()> {
    std::fs::write(path, text(rows))
}

fn text(rows: &[Vec<String>]) -> String {
    let mut all = String::from(MARK);
    for row in rows {
        for (k, cell) in row.iter().enumerate() {
            let comma = if k > 0 { "," } else { "" };
            let _ = write!(all, "{comma}{}", quoted(cell));
        }
        all.push_str("\r\n");
    }
    all
}

/// A spreadsheet runs a cell that starts with one of these signs, so the words of a person get a sign before them.
fn quoted(cell: &str) -> String {
    let runs = cell.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let cell = if runs {
        format!("'{cell}")
    } else {
        cell.into()
    };
    if cell.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_stays_one_cell() {
        let row = |cells: &[&str]| cells.iter().map(|c| (*c).into()).collect::<Vec<String>>();
        let rows = [
            row(&["Day", "Note"]),
            row(&["2026-12-28", "Slow, \"easy\"\nand long"]),
            row(&["", "=SUM(A1:A9)"]),
            row(&["12", "@home, today"]),
        ];
        let expected = "\u{feff}Day,Note\r\n2026-12-28,\"Slow, \"\"easy\"\"\nand long\"\r\n,'=SUM(A1:A9)\r\n12,\"'@home, today\"\r\n";
        assert_eq!(text(&rows), expected);
    }
}
