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

/// what an Extrato de Movimentação has about fixed income
#[derive(Debug, PartialEq, Eq)]
pub struct Statement {
    pub movements: Vec<Movement>,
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
        let Some(title) = Title::parse(product.get_string()?, institution.get_string()?) else {
            return Some(Self::Listed);
        };
        let kind = kind.get_string()?.trim();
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
        ]) {
            sheet.write_row(row, 0, texts).unwrap().write_row(row, 5, numbers).unwrap();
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
        let treasury = Title::Treasury("Tesouro Prefixado 2032".to_owned());
        assert_eq!(
            statement,
            Statement {
                movements: vec![
                    movement(&cdb, Side::Sell, "2026-12-08", ["6373", "0.01001626", "63.83"]),
                    movement(&cdb, Side::Buy, "2026-12-02", ["30000", "0.01", "300"]),
                    movement(&treasury, Side::Buy, "2026-12-22", ["0.25", "521.46", "130.37"]),
                ],
                since: "2026-12-01".parse().ok(),
                listed: 1,
                unrecognised: BTreeSet::from(["Bloqueio".to_owned()]),
            }
        );
    }
}
