use calamine::{Data, DataType, Range, Reader, Xlsx, XlsxError};
use chrono::NaiveDate;
use rust_decimal::{Decimal, prelude::FromPrimitive};
use std::io::Cursor;

/// the columns that matter of what B3's Área do Investidor exports to Excel
pub struct Spreadsheet<const N: usize> {
    range: Range<Data>,
    positions: [usize; N],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the file is not an xlsx spreadsheet: {0}")]
    Spreadsheet(#[from] XlsxError),
    #[error("the spreadsheet has no column named {0}")]
    MissingColumn(&'static str),
    #[error("malformed entry on row {row}")]
    Malformed { row: usize },
}

impl<const N: usize> Spreadsheet<N> {
    pub fn open(file: &[u8], columns: [&'static str; N]) -> Result<Self, Error> {
        let mut workbook = Xlsx::new(Cursor::new(file))?;
        let range = workbook.worksheet_range_at(0).ok_or(Error::MissingColumn(columns[0]))??;

        let header = range.rows().next().unwrap_or_default();
        let mut positions = [0; N];
        for (position, column) in positions.iter_mut().zip(columns) {
            *position = header
                .iter()
                .position(|name| name.get_string().is_some_and(|name| name.trim() == column))
                .ok_or(Error::MissingColumn(column))?;
        }

        Ok(Self { range, positions })
    }

    /// each row that is not empty, along with its number in the spreadsheet
    pub fn rows(&self) -> impl Iterator<Item = (usize, [&Data; N])> {
        (1..)
            .zip(self.range.rows())
            .skip(1)
            .filter(|(_, row)| !row.iter().all(Data::is_empty))
            .map(|(number, row)| (number, self.positions.map(|position| &row[position])))
    }
}

pub fn date(cell: &Data) -> Option<NaiveDate> {
    match cell.get_string() {
        Some(text) => NaiveDate::parse_from_str(text.trim(), "%d/%m/%Y").ok(),
        None => {
            let (year, month, day, ..) = cell.get_datetime()?.to_ymd_hms_milli();
            NaiveDate::from_ymd_opt(year.into(), month.into(), day.into())
        },
    }
}

/// amounts are numbers, but text such as `R$ 1.234,56` is read too
pub fn number(cell: &Data) -> Option<Decimal> {
    match cell.get_string() {
        Some(text) => {
            let digits = text.trim().trim_start_matches("R$").trim();
            Decimal::from_str_exact(&digits.replace('.', "").replace(',', ".")).ok()
        },
        None => Decimal::from_f64(cell.as_f64()?),
    }
    .map(|value| value.round_dp(8).normalize())
}
