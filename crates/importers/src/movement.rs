use crate::spreadsheet::{Error, Side, Spreadsheet, date, number};
use calamine::{Data, DataType};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use std::collections::BTreeSet;

/// money put into or taken out of fixed income
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movement {
    pub title: Title,
    pub side: Side,
    pub on: NaiveDate,
    pub units: Decimal,
    pub price: Decimal,
    pub amount: Decimal,
}

/// what a borrower paid for shares, before taxes but without what the broker keeps
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lending {
    pub ticker: String,
    pub on: NaiveDate,
    pub gross: Decimal,
}

/// what an Extrato de Movimentação has about fixed income and lent shares
#[derive(Debug, PartialEq, Eq)]
pub struct Statement {
    pub movements: Vec<Movement>,
    pub lending: Vec<Lending>,
    /// the first day of the file, whatever happened on it
    pub since: Option<NaiveDate>,
    /// how many were of stocks and the like, whose trades are in the Extrato de Negociação
    pub listed: usize,
    /// what happened to fixed income under a name not known here
    pub unrecognised: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Title {
    /// of the tesouro direto, by its name
    Treasury(String),
    Registered(Registered),
}

/// B3 does not tell what it pays or when it matures
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registered {
    pub product: Product,
    pub code: String,
    /// the broker instead, for what it only distributes
    pub issuer: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Product {
    Cdb,
    Lci,
    Lca,
    Debenture,
    Cri,
    Cra,
}

/// what a row is about
enum Row {
    Moved(Movement),
    Lent(Lending),
    /// worked out from the date it matures
    Matured,
    Listed,
    Unrecognised(String),
}

const COLUMNS: [&str; 8] = [
    "Entrada/Saída",
    "Data",
    "Movimentação",
    "Produto",
    "Instituição",
    "Quantidade",
    "Preço unitário",
    "Valor da Operação",
];

/// reads the Extrato de Movimentação that B3's Área do Investidor exports to Excel
pub fn statement(file: &[u8]) -> Result<Statement, Error> {
    let mut statement = Statement {
        movements: Vec::new(),
        lending: Vec::new(),
        since: None,
        listed: 0,
        unrecognised: BTreeSet::new(),
    };

    for (row, cells) in Spreadsheet::open(file, COLUMNS)?.rows() {
        let malformed = Error::Malformed { row };
        let Some(on) = date(cells[1]) else {
            return Err(malformed);
        };
        statement.since = Some(statement.since.map_or(on, |since| since.min(on)));
        match Row::parse(on, cells).ok_or(malformed)? {
            Row::Moved(movement) => statement.movements.push(movement),
            Row::Lent(lending) => statement.lending.push(lending),
            Row::Matured => {},
            Row::Listed => statement.listed += 1,
            Row::Unrecognised(name) => {
                statement.unrecognised.insert(name);
            },
        }
    }

    Ok(statement)
}

impl Row {
    fn parse(
        on: NaiveDate,
        [direction, _, kind, product, institution, units, price, amount]: [&Data; 8],
    ) -> Option<Self> {
        let kind = kind.get_string()?.trim();
        let product = product.get_string()?;
        let Some(title) = Title::parse(product, institution.get_string()?) else {
            let is_credit = matches!(direction.get_string()?.trim(), "Credito" | "Crédito");
            let lending = (kind == "Empréstimo" && is_credit)
                .then(|| Lending::parse(on, product, amount))
                .flatten();
            return Some(lending.map_or(Self::Listed, Self::Lent));
        };
        match kind.trim_end_matches('/').trim_end().to_uppercase().as_str() {
            "APLICAÇÃO" | "COMPRA / VENDA" | "COMPRA/VENDA" | "COMPRA" | "VENDA"
            | "RESGATE ANTECIPADO" | "RESGATE" => {},
            "VENCIMENTO" => return Some(Self::Matured),
            _ => return Some(Self::Unrecognised(kind.to_owned())),
        }
        let side = match direction.get_string()?.trim() {
            "Credito" | "Crédito" => Side::Buy,
            "Debito" | "Débito" => Side::Sell,
            _ => return None,
        };
        let positive = |cell| number(cell).filter(|number| *number > Decimal::ZERO);

        Some(Self::Moved(Movement {
            title,
            side,
            on,
            units: positive(units)?,
            price: positive(price)?,
            amount: positive(amount)?.round_dp(2),
        }))
    }
}

impl Lending {
    /// `None` for the shares that leave and come back and for what paid less than a cent, neither
    /// of which has an amount
    fn parse(on: NaiveDate, product: &str, amount: &Data) -> Option<Self> {
        let gross = number(amount)?.round_dp(2);
        let (ticker, _) = product.split_once(" - ")?;

        (gross > Decimal::ZERO).then(|| Self { ticker: ticker.trim().to_owned(), on, gross })
    }
}

impl Title {
    /// reads such as `CDB - CDBX26D93DO - BANCO`, or `None` for what is not fixed income
    fn parse(name: &str, institution: &str) -> Option<Self> {
        let name = name.trim();
        if name.starts_with("Tesouro ") {
            return Some(Self::Treasury(name.to_owned()));
        }

        let mut parts = name.split(" - ").map(str::trim);
        let product = match parts.next()? {
            "CDB" => Product::Cdb,
            "LCI" => Product::Lci,
            "LCA" => Product::Lca,
            "DEB" => Product::Debenture,
            "CRI" => Product::Cri,
            "CRA" => Product::Cra,
            _ => return None,
        };

        Some(Self::Registered(Registered {
            product,
            code: parts.next()?.to_owned(),
            issuer: institution.trim().to_owned(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_xlsxwriter::Workbook;

    #[test]
    fn reads_what_happened_to_fixed_income() {
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        sheet.write_row(0, 0, COLUMNS).unwrap();
        for (row, (texts, numbers)) in (1..).zip([
            (
                [
                    "Debito",
                    "08/12/2026",
                    "RESGATE ANTECIPADO/",
                    "CDB - CDB1 - BANCO S/A",
                    "BANCO S/A",
                ],
                [6373.0, 0.010_016_26, 63.83],
            ),
            (
                ["Credito", "02/12/2026", "APLICAÇÃO", "CDB - CDB1", "BANCO S/A"],
                [30000.0, 0.01, 300.0],
            ),
            (
                ["Credito", "22/12/2026", "Compra", "Tesouro Prefixado 2032", "CORRETORA"],
                [0.25, 521.46, 130.37],
            ),
            (
                [
                    "Credito",
                    "01/12/2026",
                    "Transferência - Liquidação",
                    "ITSA4 - ITAUSA",
                    "CORRETORA",
                ],
                [7.0, 12.71, 88.97],
            ),
            (
                ["Debito", "03/12/2026", "Vencimento", "LCA - LCA1", "CORRETORA"],
                [1.0, 100.0, 100.0],
            ),
            (
                ["Credito", "03/12/2026", "Bloqueio", "LCA - LCA1", "CORRETORA"],
                [1.0, 100.0, 100.0],
            ),
            (
                ["Credito", "22/12/2026", "Empréstimo", "VIVA3 - VIVARA", "CORRETORA"],
                [0.0, 0.0, 0.08],
            ),
            (
                ["Debito", "22/12/2026", "Empréstimo", "VIVA3 - VIVARA", "CORRETORA"],
                [0.0, 0.0, 0.5],
            ),
            (
                ["Credito", "16/12/2026", "Empréstimo", "ABEV3 - AMBEV S.A.", "CORRETORA"],
                [4.0, 0.0, 0.02],
            ),
        ]) {
            sheet.write_row(row, 0, texts).unwrap().write_row(row, 5, numbers).unwrap();
        }
        // what b3 leaves out is a dash
        for (row, units) in [(10, 19.0), (11, 0.0)] {
            sheet
                .write_row(row, 0, ["Credito", "22/12/2026", "Empréstimo", "VIVA3 - VIVARA", "C"])
                .unwrap()
                .write(row, 5, units)
                .unwrap()
                .write_row(row, 6, ["-", "-"])
                .unwrap();
        }

        let statement = statement(&workbook.save_to_buffer().unwrap()).unwrap();

        let cdb = Title::Registered(Registered {
            product: Product::Cdb,
            code: "CDB1".to_owned(),
            issuer: "BANCO S/A".to_owned(),
        });
        let movement =
            |title: &Title, side, on: &str, [units, price, amount]: [&str; 3]| Movement {
                title: title.clone(),
                side,
                on: on.parse().unwrap(),
                units: units.parse().unwrap(),
                price: price.parse().unwrap(),
                amount: amount.parse().unwrap(),
            };
        let lending = |ticker: &str, on: &str, gross: &str| Lending {
            ticker: ticker.to_owned(),
            on: on.parse().unwrap(),
            gross: gross.parse().unwrap(),
        };
        let treasury = Title::Treasury("Tesouro Prefixado 2032".to_owned());
        assert_eq!(
            statement,
            Statement {
                movements: vec![
                    movement(&cdb, Side::Sell, "2026-12-08", ["6373", "0.01001626", "63.83"]),
                    movement(&cdb, Side::Buy, "2026-12-02", ["30000", "0.01", "300"]),
                    movement(&treasury, Side::Buy, "2026-12-22", ["0.25", "521.46", "130.37"]),
                ],
                lending: vec![
                    lending("VIVA3", "2026-12-22", "0.08"),
                    lending("ABEV3", "2026-12-16", "0.02"),
                ],
                since: "2026-12-01".parse().ok(),
                listed: 4,
                unrecognised: BTreeSet::from(["Bloqueio".to_owned()]),
            }
        );
    }
}
