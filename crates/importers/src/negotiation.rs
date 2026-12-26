use crate::spreadsheet::{Error, Side, Spreadsheet, date, number};
use calamine::{Data, DataType};
use chrono::NaiveDate;
use rust_decimal::Decimal;

/// a purchase or a sale as B3 tells it to the investor, which leaves out the fees
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Negotiation {
    pub ticker: String,
    pub side: Side,
    pub on: NaiveDate,
    pub quantity: Decimal,
    pub price: Decimal,
}

/// what an Extrato de Negociação has
#[derive(Debug, PartialEq, Eq)]
pub struct Statement {
    pub negotiations: Vec<Negotiation>,
    /// how many were of options, forwards and the like
    pub derivatives: usize,
}

const COLUMNS: [&str; 6] = [
    "Data do Negócio",
    "Tipo de Movimentação",
    "Mercado",
    "Código de Negociação",
    "Quantidade",
    "Preço",
];

/// reads the Extrato de Negociação that B3's Área do Investidor exports to Excel
pub fn statement(file: &[u8]) -> Result<Statement, Error> {
    let mut statement = Statement { negotiations: Vec::new(), derivatives: 0 };
    for (row, cells) in Spreadsheet::open(file, COLUMNS)?.rows() {
        match Negotiation::parse(cells).ok_or(Error::Malformed { row })? {
            Some(negotiation) => statement.negotiations.push(negotiation),
            None => statement.derivatives += 1,
        }
    }

    Ok(statement)
}

impl Negotiation {
    /// `Some(None)` when it is of a derivative
    fn parse([on, side, market, ticker, quantity, price]: [&Data; 6]) -> Option<Option<Self>> {
        let ticker = ticker.get_string()?.trim();
        let ticker = match market.get_string()?.trim() {
            "Mercado à Vista" => ticker,
            // what is bought by the unit is the same asset, with an F after its ticker
            "Mercado Fracionário" => ticker.strip_suffix('F').unwrap_or(ticker),
            _ => return Some(None),
        };
        let side = match side.get_string()?.trim() {
            "Compra" => Side::Buy,
            "Venda" => Side::Sell,
            _ => return None,
        };

        Some(Some(Self {
            ticker: ticker.to_owned(),
            side,
            on: date(on)?,
            quantity: number(quantity)?,
            price: number(price)?,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_xlsxwriter::Workbook;

    const HEADER: [&str; 9] = [
        "Data do Negócio",
        "Tipo de Movimentação",
        "Mercado",
        "Prazo/Vencimento",
        "Instituição",
        "Código de Negociação",
        "Quantidade",
        "Preço",
        "Valor",
    ];

    fn spreadsheet(header: &[&str], rows: &[(&str, &str, &str, &str, f64, f64)]) -> Vec<u8> {
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        sheet.write_row(0, 0, header.iter().copied()).unwrap();
        for (row, (on, side, market, ticker, quantity, price)) in (1..).zip(rows) {
            sheet
                .write_row(row, 0, [*on, *side, *market, "-", "CORRETORA", *ticker])
                .unwrap()
                .write_row(row, 6, [*quantity, *price, quantity * price])
                .unwrap();
        }
        workbook.save_to_buffer().unwrap()
    }

    #[test]
    fn reads_what_was_traded_in_the_cash_market() {
        let file = spreadsheet(
            &HEADER,
            &[
                ("22/12/2026", "Compra", "Mercado Fracionário", "ITSA4F", 7.0, 12.71),
                ("05/01/2024", "Venda", "Mercado à Vista", "HGLG11", 100.0, 161.1),
                ("05/01/2024", "Compra", "Opção de Compra", "PETRA300", 100.0, 0.5),
            ],
        );

        let negotiation = |ticker: &str, side, on: &str, quantity: i64, price: &str| Negotiation {
            ticker: ticker.to_owned(),
            side,
            on: on.parse().unwrap(),
            quantity: quantity.into(),
            price: price.parse().unwrap(),
        };
        assert_eq!(
            statement(&file).unwrap(),
            Statement {
                negotiations: vec![
                    negotiation("ITSA4", Side::Buy, "2026-12-22", 7, "12.71"),
                    negotiation("HGLG11", Side::Sell, "2024-01-05", 100, "161.1"),
                ],
                derivatives: 1,
            }
        );
    }

    #[test]
    fn tells_what_is_wrong_with_the_file() {
        assert!(matches!(statement(b"PK not really"), Err(Error::Spreadsheet(_))));

        let other = spreadsheet(&["Entrada/Saída", "Data"], &[]);
        assert!(matches!(statement(&other), Err(Error::MissingColumn("Data do Negócio"))));

        let broken =
            spreadsheet(&HEADER, &[("ontem", "Compra", "Mercado à Vista", "ITSA4", 1.0, 1.0)]);
        assert!(matches!(statement(&broken), Err(Error::Malformed { row: 2 })));
    }
}
