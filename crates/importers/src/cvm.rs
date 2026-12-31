pub mod certificates;
pub mod companies;
pub mod funds;
pub mod statements;

use chrono::{NaiveDate, TimeDelta};
use rust_decimal::Decimal;
use std::{
    collections::BTreeMap,
    io::{self, BufRead, Read},
    str,
};

/// the share capital of a company at the end of a quarter, in reais
/// some companies count `shares` in thousands without saying so
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capital {
    pub on: NaiveDate,
    pub amount: Decimal,
    pub shares: Decimal,
}

/// new shares given for free: every `denominator` shares became `numerator`
#[derive(Debug, Clone, Copy)]
pub struct Bonus {
    pub ex_date: NaiveDate,
    pub numerator: i32,
    pub denominator: i32,
    /// what one share traded at before it
    pub close: Decimal,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("the {0} column is missing")]
    MissingColumn(&'static str),
    #[error("malformed record on line {line}")]
    Malformed { line: usize },
}

pub type Result<T> = std::result::Result<T, Error>;

const SHARE_CAPITAL: &[u8] = b"2.03.01";
/// how far from the quarter that reports it a bonus may be
const SLACK: TimeDelta = TimeDelta::days(45);

/// reads the quarters of the wanted companies, given by their CVM code, from the balance sheet
/// (`BPP_ind`) and the share count (`composicao_capital`) files of the ITR or of the DFP
pub fn capitals(
    balances: impl BufRead,
    share_counts: impl BufRead,
    wanted: &[i32],
) -> Result<BTreeMap<i32, Vec<Capital>>> {
    let mut amounts = BTreeMap::new();
    each_record(
        balances,
        [
            "CD_CONTA",
            "ORDEM_EXERC",
            "CD_CVM",
            "CNPJ_CIA",
            "DT_REFER",
            "ESCALA_MOEDA",
            "VL_CONTA",
        ],
        |[account, period, code, cnpj, on, scale, amount]| {
            // the same quarter also brings the one before it, as `PENÚLTIMO`
            if account != SHARE_CAPITAL || period.starts_with(b"P") {
                return Some(());
            }
            let code = text(code)?.parse().ok()?;
            if wanted.contains(&code) {
                let scale = if scale == b"MIL" {
                    Decimal::ONE_THOUSAND
                } else {
                    Decimal::ONE
                };
                let amount = Decimal::from_str_exact(text(amount)?).ok()? * scale;
                amounts.insert((cnpj.to_vec(), text(on)?.parse().ok()?), (code, amount));
            }
            Some(())
        },
    )?;

    let mut capitals: BTreeMap<_, Vec<_>> = BTreeMap::new();
    each_record(
        share_counts,
        ["CNPJ_CIA", "DT_REFER", "QT_ACAO_TOTAL_CAP_INTEGR"],
        |[cnpj, on, shares]| {
            let on: NaiveDate = text(on)?.parse().ok()?;
            if let Some((code, amount)) = amounts.remove(&(cnpj.to_vec(), on)) {
                let shares = Decimal::from_str_exact(text(shares)?).ok()?;
                capitals.entry(code).or_default().push(Capital { on, amount, shares });
            }
            Some(())
        },
    )?;

    Ok(capitals)
}

/// reads the tickers and the CNPJ of who issued them from the securities file of the FCA (`valor_mobiliario`)
/// a company may write several in one field, in any way it likes
pub fn tickers(securities: impl BufRead) -> Result<Vec<(String, String)>> {
    let mut tickers = Vec::new();
    each_record(securities, ["CNPJ_Companhia", "Codigo_Negociacao"], |[cnpj, codes]| {
        let cnpj = text(cnpj)?;
        let codes = codes
            .split(|byte| !byte.is_ascii_alphanumeric())
            .filter(|code| is_ticker(code))
            .filter_map(text);
        tickers.extend(codes.map(|code| (code.to_ascii_uppercase(), cnpj.to_owned())));
        Some(())
    })?;

    Ok(tickers)
}

/// reads the code of each fund, which its ISIN has after the country, and its CNPJ from the
/// general table of the monthly reports (`geral`)
pub fn fund_codes(reports: impl BufRead) -> Result<Vec<(String, String)>> {
    let (cnpj, reports) = fund_column(reports)?;
    let mut codes = Vec::new();
    each_record(reports, [cnpj, "Codigo_ISIN"], |[cnpj, isin]| {
        let isin = isin.trim_ascii();
        if isin.len() == 12 && isin.starts_with(b"BR") {
            codes.push((text(&isin[2..6])?.to_ascii_uppercase(), text(cnpj)?.to_owned()));
        }
        Some(())
    })?;

    Ok(codes)
}

/// the name of the first column, which was renamed in 2021 when funds were split into classes
fn fund_column(mut file: impl BufRead) -> Result<(&'static str, impl BufRead)> {
    let mut header = Vec::new();
    file.read_until(b'\n', &mut header)?;
    let column = if fields(&header).any(|name| name == b"CNPJ_Fundo") {
        "CNPJ_Fundo"
    } else {
        "CNPJ_Fundo_Classe"
    };

    Ok((column, io::Cursor::new(header).chain(file)))
}

fn is_ticker(code: &[u8]) -> bool {
    matches!(code.len(), 5 | 6)
        && code[0].is_ascii_alphabetic()
        && code[4..].iter().all(u8::is_ascii_digit)
}

fn text(field: &[u8]) -> Option<&str> {
    str::from_utf8(field).ok()
}

/// the files are latin-1, whose bytes are the first characters of unicode
fn latin(field: &[u8]) -> String {
    field.iter().copied().map(char::from).collect()
}

fn each_record<const N: usize>(
    file: impl BufRead,
    columns: [&'static str; N],
    mut read: impl FnMut([&[u8]; N]) -> Option<()>,
) -> Result<()> {
    each_keyed_record(file, [], columns, |[], record| read(record))
}

/// tells the columns that say what a record is about from those with its values
fn each_keyed_record<const K: usize, const N: usize>(
    file: impl BufRead,
    key: [&'static str; K],
    columns: [&'static str; N],
    mut read: impl FnMut([&[u8]; K], [&[u8]; N]) -> Option<()>,
) -> Result<()> {
    let mut lines = file.split(b'\n');
    let header = lines.next().transpose()?.unwrap_or_default();
    let (key, columns) = (positions(&header, key)?, positions(&header, columns)?);

    for (index, line) in lines.enumerate() {
        let line = line?;
        let values: Vec<_> = fields(&line).collect();
        let malformed = || Error::Malformed { line: index + 2 };
        let key = pick(&values, key).ok_or_else(malformed)?;
        let record = pick(&values, columns).ok_or_else(malformed)?;
        read(key, record).ok_or_else(malformed)?;
    }
    Ok(())
}

fn positions<const N: usize>(header: &[u8], columns: [&'static str; N]) -> Result<[usize; N]> {
    let mut positions = [0; N];
    for (position, column) in positions.iter_mut().zip(columns) {
        *position = fields(header)
            .position(|name| name == column.as_bytes())
            .ok_or(Error::MissingColumn(column))?;
    }
    Ok(positions)
}

fn pick<'a, const N: usize>(values: &[&'a [u8]], positions: [usize; N]) -> Option<[&'a [u8]; N]> {
    let mut picked = [&[][..]; N];
    for (field, position) in picked.iter_mut().zip(positions) {
        *field = values.get(position)?;
    }
    Some(picked)
}

fn fields(line: &[u8]) -> impl Iterator<Item = &[u8]> {
    line.trim_ascii_end().split(|&byte| byte == b';')
}

impl Bonus {
    /// what the company declared each new share to be worth, which is what it adds to the cost:
    /// the capital increase over the new shares, given the quarters in order
    /// `None` when shares were also created or cancelled in some other way around it
    pub fn unit_cost(&self, quarters: &[Capital]) -> Option<Decimal> {
        // the increase and the shares are sometimes reported a quarter apart
        [1, 2].into_iter().find_map(|apart| {
            quarters.iter().zip(quarters.iter().skip(apart)).find_map(|(before, after)| {
                let is_near = before.on - SLACK < self.ex_date && self.ex_date <= after.on + SLACK;
                is_near.then(|| self.cost_between(before, after)).flatten()
            })
        })
    }

    fn cost_between(&self, before: &Capital, after: &Capital) -> Option<Decimal> {
        let expected =
            before.shares * Decimal::from(self.numerator) / Decimal::from(self.denominator);
        let is_only_change = (after.shares - expected).abs() <= after.shares * Decimal::new(1, 5);
        let increase = after.amount - before.amount;
        if !is_only_change || increase <= Decimal::ZERO {
            return None;
        }

        let cost = increase.checked_div(after.shares - before.shares)?;
        let in_thousands = cost > self.close * Decimal::from(30);
        let cost = if in_thousands {
            cost / Decimal::ONE_THOUSAND
        } else {
            cost
        };
        Some(cost.round_dp(4))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capital(on: &str, amount: i64, shares: i64) -> Capital {
        Capital {
            on: on.parse().unwrap(),
            amount: amount.into(),
            shares: shares.into(),
        }
    }

    fn bonus(ex_date: &str, (numerator, denominator): (i32, i32), close: i64) -> Bonus {
        Bonus {
            ex_date: ex_date.parse().unwrap(),
            numerator,
            denominator,
            close: close.into(),
        }
    }

    #[test]
    fn joins_the_capital_with_the_share_count() {
        let balances =
            b"CNPJ_CIA;DT_REFER;CD_CVM;ESCALA_MOEDA;ORDEM_EXERC;CD_CONTA;DS_CONTA;VL_CONTA\r\n\
            1;2025-03-31;007617;MIL;PEN\xdaLTIMO;2.03.01;Capital;70.0000000000\r\n\
            1;2025-03-31;007617;MIL;\xdaLTIMO;2.03.01;Capital;80.0000000000\r\n\
            1;2025-03-31;007617;MIL;\xdaLTIMO;2.03;Patrim\xf4nio;99.0000000000\r\n\
            2;2025-03-31;000009;UNIDADE;\xdaLTIMO;2.03.01;Capital;5.0000000000\r\n";
        let counts =
            b"CNPJ_CIA;DT_REFER;QT_ACAO_TOTAL_CAP_INTEGR\n1;2025-03-31;10\n2;2025-03-31;3\n";

        let read = capitals(&balances[..], &counts[..], &[7617]).unwrap();
        assert_eq!(read, BTreeMap::from([(7617, vec![capital("2025-03-31", 80_000, 10)])]));
        assert!(matches!(
            capitals(&counts[..], &counts[..], &[]),
            Err(Error::MissingColumn("CD_CONTA"))
        ));
    }

    #[test]
    fn finds_the_tickers_however_they_are_written() {
        let securities = b"CNPJ_Companhia;Valor_Mobiliario;Codigo_Negociacao\r\n\
            1;A\xe7\xf5es Ordin\xe1rias;elet3 / ELET6\r\n2;Deb\xeantures;\r\n3;Units;N/A, TAEE11\r\n";

        let expected = [("ELET3", "1"), ("ELET6", "1"), ("TAEE11", "3")];
        assert_eq!(
            tickers(&securities[..]).unwrap(),
            expected.map(|(ticker, cnpj)| (ticker.to_owned(), cnpj.to_owned()))
        );
    }

    #[test]
    fn finds_the_codes_of_the_funds_in_both_layouts() {
        let old =
            b"CNPJ_Fundo;Data_Referencia;Codigo_ISIN\n1;2019-01-01;BRHGLGCTF004\n2;2019-01-01;\n";
        let new = b"Tipo;CNPJ_Fundo_Classe;Codigo_ISIN\nClasse;1;BRHGLGCTF004\n";
        let expected = [("HGLG".to_owned(), "1".to_owned())];

        assert_eq!(fund_codes(&old[..]).unwrap(), expected);
        assert_eq!(fund_codes(&new[..]).unwrap(), expected);
    }

    #[test]
    fn divides_the_increase_by_the_new_shares() {
        // cemig counts its shares in thousands
        let cemig = [
            capital("2024-03-31", 11_006_853_000, 2_201_371),
            capital("2024-06-30", 14_308_909_000, 2_861_782),
        ];
        assert_eq!(bonus("2024-04-30", (13, 10), 12).unit_cost(&cemig), Some(5.into()));

        let alupar = [
            capital("2023-03-31", 2_916_771_000, 879_111_254),
            capital("2023-06-30", 3_245_558_000, 879_111_254),
            capital("2023-09-30", 3_245_558_000, 914_275_704),
            capital("2024-03-31", 3_245_558_000, 914_275_704),
            capital("2024-06-30", 3_608_343_000, 950_846_732),
        ];
        let four_percent = |ex_date| bonus(ex_date, (26, 25), 10).unit_cost(&alupar);
        assert_eq!(four_percent("2023-04-28"), Some(Decimal::new(935, 2)));
        assert_eq!(four_percent("2024-04-22"), Some(Decimal::new(992, 2)));
    }

    #[test]
    fn does_not_guess_when_shares_changed_in_another_way() {
        // fleury also issued shares to buy hermes pardini
        let fleury = [
            capital("2023-03-31", 1_716_902_000, 367_197_096),
            capital("2023-06-30", 2_735_982_000, 547_185_685),
        ];
        assert_eq!(bonus("2023-06-13", (21, 20), 15).unit_cost(&fleury), None);
        assert_eq!(bonus("2023-06-13", (21, 20), 15).unit_cost(&[]), None);
    }
}
