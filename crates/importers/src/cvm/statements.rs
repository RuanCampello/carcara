use super::{Result, each_record, latin, text};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use std::{
    collections::{BTreeMap, HashMap},
    io::BufRead,
};

/// what a company reported from the start of its fiscal year up to a day, in reais
#[derive(Debug, Clone, PartialEq)]
pub struct Statement {
    pub cnpj: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub is_bank: bool,
    pub revenue: Decimal,
    pub gross_profit: Decimal,
    pub ebit: Decimal,
    /// only the part of the shareholders of the company itself, like `equity`
    pub profit: Decimal,
    pub depreciation: Decimal,
    pub operating_cash: Decimal,
    /// what was spent on fixed and intangible assets, negative
    pub investment: Decimal,
    pub assets: Decimal,
    pub current_assets: Decimal,
    pub current_liabilities: Decimal,
    pub cash: Decimal,
    pub debt: Decimal,
    pub equity: Decimal,
    /// not published before 2020
    pub shares: Option<Shares>,
}

/// some companies count them in thousands without saying so
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shares {
    pub common: Decimal,
    pub preferred: Decimal,
}

/// gathers the statements of every company from the tables of one ITR or DFP
#[derive(Default)]
pub struct Statements {
    reports: HashMap<Report, Accounts>,
    shares: HashMap<(String, NaiveDate), Shares>,
}

/// one of the tables of the ITR and of the DFP
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Table {
    /// DRE
    Results,
    /// BPA
    Assets,
    /// BPP
    Liabilities,
    /// DFC, by either method
    CashFlow,
}

/// consolidated tables include what the company controls
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    Consolidated,
    Individual,
}

#[derive(PartialEq, Eq, Hash)]
struct Report {
    cnpj: String,
    ends_on: NaiveDate,
    scope: Scope,
}

#[derive(Default)]
struct Accounts {
    /// of the results, which a quarterly report also brings for the quarter alone
    starts_on: Option<NaiveDate>,
    amounts: BTreeMap<(Table, String), Account>,
}

struct Account {
    description: String,
    amount: Decimal,
}

/// where the profit of the period is, depending on the kind of company
const PROFIT: [&str; 3] = ["3.11", "3.13", "3.09"];

impl Statements {
    pub fn read(&mut self, table: Table, scope: Scope, file: impl BufRead) -> Result<()> {
        // a balance is of one day, and has no start
        let start = match table {
            Table::Results => "DT_INI_EXERC",
            _ => "DT_FIM_EXERC",
        };
        let columns = [
            "CNPJ_CIA",
            "ORDEM_EXERC",
            "ESCALA_MOEDA",
            "DT_FIM_EXERC",
            "CD_CONTA",
            "DS_CONTA",
            "VL_CONTA",
            start,
        ];
        each_record(file, columns, |[record @ .., starts_on]| {
            let starts_on = match table {
                Table::Results => Some(text(starts_on)?.parse().ok()?),
                _ => None,
            };
            self.add(table, scope, record, starts_on)
        })
    }

    fn add(
        &mut self,
        table: Table,
        scope: Scope,
        record: [&[u8]; 7],
        starts_on: Option<NaiveDate>,
    ) -> Option<()> {
        let [cnpj, order, scale, ends_on, account, description, amount] = record;
        // every table also brings the period before, as `PENÚLTIMO`
        if order.starts_with(b"P") {
            return Some(());
        }
        let account = text(account)?;
        let description = latin(description).to_lowercase();
        if !table.uses(account, &description) {
            return Some(());
        }

        let report = Report {
            cnpj: text(cnpj)?.to_owned(),
            ends_on: text(ends_on)?.parse().ok()?,
            scope,
        };
        let accounts = self.reports.entry(report).or_default();
        if let Some(starts_on) = starts_on {
            match accounts.starts_on {
                Some(earliest) if starts_on > earliest => return Some(()),
                Some(earliest) if starts_on < earliest => {
                    accounts.amounts.retain(|(table, _), _| *table != Table::Results);
                },
                _ => {},
            }
            accounts.starts_on = Some(starts_on);
        }

        let scale = if scale == b"MIL" {
            Decimal::ONE_THOUSAND
        } else {
            Decimal::ONE
        };
        let amount = Decimal::from_str_exact(text(amount)?).ok()? * scale;
        accounts
            .amounts
            .insert((table, account.to_owned()), Account { description, amount });
        Some(())
    }

    /// from `composicao_capital`
    pub fn read_shares(&mut self, file: impl BufRead) -> Result<()> {
        let columns =
            ["CNPJ_CIA", "DT_REFER", "QT_ACAO_ORDIN_CAP_INTEGR", "QT_ACAO_PREF_CAP_INTEGR"];
        each_record(file, columns, |[cnpj, on, common, preferred]| {
            let shares = Shares {
                common: Decimal::from_str_exact(text(common)?).ok()?,
                preferred: Decimal::from_str_exact(text(preferred)?).ok()?,
            };
            if !(shares.common + shares.preferred).is_zero() {
                self.shares.insert((text(cnpj)?.to_owned(), text(on)?.parse().ok()?), shares);
            }
            Some(())
        })
    }

    /// consolidated when the company has it, and without what has no results or no balance
    pub fn finish(mut self) -> Vec<Statement> {
        let mut statements: BTreeMap<_, (Scope, Statement)> = BTreeMap::new();
        for (Report { cnpj, ends_on, scope }, accounts) in self.reports {
            let key = (cnpj, ends_on);
            if statements.get(&key).is_some_and(|(kept, _)| *kept < scope) {
                continue;
            }
            if let Some(statement) = accounts.statement(&key.0, ends_on) {
                statements.insert(key, (scope, statement));
            }
        }

        statements
            .into_iter()
            .map(|(key, (_, statement))| Statement {
                shares: self.shares.remove(&key),
                ..statement
            })
            .collect()
    }
}

impl Table {
    fn uses(self, account: &str, description: &str) -> bool {
        let depth = account.split('.').count();
        match self {
            Self::Results => depth == 2 || depth == 3 && description.contains("control"),
            Self::Assets => matches!(account, "1" | "1.01" | "1.01.01" | "1.01.02"),
            Self::Liabilities => {
                depth == 2 && account.starts_with("2.")
                    || matches!(account, "2.01.04" | "2.02.01")
                    || depth == 3 && is_of_others(description)
            },
            Self::CashFlow => {
                account == "6.01"
                    || account.starts_with("6.01.01") && is_depreciation(description)
                    || account.starts_with("6.02") && depth == 3 && is_investment(description)
            },
        }
    }
}

impl Accounts {
    fn amount(&self, table: Table, account: &str) -> Decimal {
        self.find(table, account).map_or(Decimal::ZERO, |found| found.amount)
    }

    fn find(&self, table: Table, account: &str) -> Option<&Account> {
        self.amounts.get(&(table, account.to_owned()))
    }

    fn sum(&self, table: Table, prefix: &str) -> Decimal {
        self.amounts
            .iter()
            .filter(|((of, account), _)| *of == table && account.starts_with(prefix))
            .map(|(_, account)| account.amount)
            .sum()
    }

    fn statement(&self, cnpj: &str, ends_on: NaiveDate) -> Option<Statement> {
        use Table::{Assets, CashFlow, Liabilities, Results};

        let revenue = self.find(Results, "3.01")?;
        let profit = PROFIT
            .into_iter()
            .find(|account| {
                self.find(Results, account).is_some_and(|found| {
                    found.description.contains("per") && !found.amount.is_zero()
                })
            })
            .unwrap_or(PROFIT[0]);
        let of_the_company = self.amount(Results, &format!("{profit}.01"));
        let profit = if of_the_company.is_zero() {
            self.amount(Results, profit)
        } else {
            of_the_company
        };

        // the plan of each kind of company puts it somewhere else
        let ((_, equity_account), equity) =
            self.amounts.iter().find(|((table, account), found)| {
                *table == Liabilities
                    && account.split('.').count() == 2
                    && found.description.contains("patrim")
                    && found.description.contains("quido")
            })?;
        let of_others: Decimal = self
            .amounts
            .iter()
            .filter(|((table, account), found)| {
                *table == Liabilities
                    && account
                        .strip_prefix(equity_account.as_str())
                        .is_some_and(|rest| rest.starts_with('.'))
                    && is_of_others(&found.description)
            })
            .map(|(_, account)| account.amount)
            .sum();
        let assets = self.amount(Assets, "1");
        if assets.is_zero() {
            return None;
        }

        // banks do not split their assets by how soon they become money
        let is_bank = self
            .find(Assets, "1.01")
            .is_some_and(|found| !found.description.contains("circulante"));
        let unless_bank = |amount: Decimal| {
            if is_bank {
                Decimal::ZERO
            } else {
                amount
            }
        };

        Some(Statement {
            cnpj: cnpj.to_owned(),
            starts_on: self.starts_on?,
            ends_on,
            is_bank,
            revenue: revenue.amount,
            gross_profit: unless_bank(self.amount(Results, "3.03")),
            ebit: unless_bank(self.amount(Results, "3.05")),
            profit,
            depreciation: self.sum(CashFlow, "6.01.01"),
            operating_cash: self.amount(CashFlow, "6.01"),
            investment: self.sum(CashFlow, "6.02"),
            assets,
            current_assets: unless_bank(self.amount(Assets, "1.01")),
            current_liabilities: unless_bank(self.amount(Liabilities, "2.01")),
            cash: unless_bank(self.amount(Assets, "1.01.01") + self.amount(Assets, "1.01.02")),
            debt: unless_bank(
                self.amount(Liabilities, "2.01.04") + self.amount(Liabilities, "2.02.01"),
            ),
            equity: equity.amount - of_others,
            shares: None,
        })
    }
}

/// what belongs to the other shareholders of the companies it controls
fn is_of_others(description: &str) -> bool {
    description.contains("não controladores") || description.contains("nao controladores")
}

/// also of forests and mines, but not of what loans cost, which are interest
fn is_depreciation(description: &str) -> bool {
    let has = |words: &[&str]| words.iter().any(|word| description.contains(word));
    let of_loans = [
        "empréstimo",
        "emprestimo",
        "financiamento",
        "debênture",
        "debenture",
        "dívida",
        "transação",
        "captação de recurso",
        "custo de captação",
        "custos de captação",
        "custo captação",
        "juros",
        "custo amortizado",
    ];

    has(&["deprecia"]) || has(&["amortiza", "exaust", "deple"]) && !has(&of_loans)
}

fn is_investment(description: &str) -> bool {
    let spent = ["imobiliz", "intang"].iter().any(|word| description.contains(word));
    let received = ["venda", "aliena", "recebimento", "resultado"];
    spent && !received.iter().any(|word| description.contains(word))
}

#[cfg(test)]
mod tests {
    use super::{super::Error, *};

    const HEADER: &str =
        "CNPJ_CIA;ESCALA_MOEDA;ORDEM_EXERC;DT_INI_EXERC;DT_FIM_EXERC;CD_CONTA;DS_CONTA;VL_CONTA\n";

    fn table(lines: &[&str]) -> Vec<u8> {
        let text = lines.iter().fold(HEADER.to_owned(), |text, line| text + line + "\n");
        // the files are latin-1
        text.chars()
            .map(|character| u8::try_from(u32::from(character)).unwrap())
            .collect()
    }

    fn read(tables: &[(Table, Scope, Vec<u8>)]) -> Statements {
        let mut statements = Statements::default();
        for (table, scope, file) in tables {
            statements.read(*table, *scope, &file[..]).unwrap();
        }
        statements
    }

    fn balance(scope: Scope) -> [(Table, Scope, Vec<u8>); 2] {
        [
            (
                Table::Assets,
                scope,
                table(&[
                    "1;MIL;ÚLTIMO;;2026-06-30;1;Ativo Total;900.0",
                    "1;MIL;ÚLTIMO;;2026-06-30;1.01;Ativo Circulante;400.0",
                    "1;MIL;ÚLTIMO;;2026-06-30;1.01.01;Caixa;50.0",
                    "1;MIL;ÚLTIMO;;2026-06-30;1.01.02;Aplicações;20.0",
                ]),
            ),
            (
                Table::Liabilities,
                scope,
                table(&[
                    "1;MIL;ÚLTIMO;;2026-06-30;2.01;Passivo Circulante;200.0",
                    "1;MIL;ÚLTIMO;;2026-06-30;2.01.04;Empréstimos;30.0",
                    "1;MIL;ÚLTIMO;;2026-06-30;2.02.01;Empréstimos;40.0",
                    "1;MIL;ÚLTIMO;;2026-06-30;2.03;Patrimônio Líquido Consolidado;500.0",
                    "1;MIL;ÚLTIMO;;2026-06-30;2.03.09;Participação dos Acionistas Não Controladores;10.0",
                ]),
            ),
        ]
    }

    #[test]
    fn takes_the_whole_period_and_only_what_is_of_the_shareholders() {
        let results = table(&[
            "1;MIL;ÚLTIMO;2026-04-01;2026-06-30;3.01;Receita;60.0",
            "1;MIL;ÚLTIMO;2026-01-01;2026-06-30;3.01;Receita;100.0",
            "1;MIL;PENÚLTIMO;2025-01-01;2025-06-30;3.01;Receita;80.0",
            "1;MIL;ÚLTIMO;2026-04-01;2026-06-30;3.11;Lucro do Período;9.0",
            "1;MIL;ÚLTIMO;2026-01-01;2026-06-30;3.11;Lucro do Período;20.0",
            "1;MIL;ÚLTIMO;2026-01-01;2026-06-30;3.11.01;Atribuído a Sócios da Empresa Controladora;18.0",
        ]);
        let flows = table(&[
            "1;MIL;ÚLTIMO;2026-01-01;2026-06-30;6.01;Caixa Operacional;25.0",
            "1;MIL;ÚLTIMO;2026-01-01;2026-06-30;6.01.01.02;Depreciação e Amortização;5.0",
            "1;MIL;ÚLTIMO;2026-01-01;2026-06-30;6.01.01.03;Exaustão dos ativos biológicos;2.0",
            "1;MIL;ÚLTIMO;2026-01-01;2026-06-30;6.01.01.04;Amortização dos custos de captação;4.0",
            "1;MIL;ÚLTIMO;2026-01-01;2026-06-30;6.02.01;Aquisição de Imobilizado;-7.0",
            "1;MIL;ÚLTIMO;2026-01-01;2026-06-30;6.02.02;Venda de Imobilizado;3.0",
        ]);
        let mut tables = balance(Scope::Consolidated).to_vec();
        tables.push((Table::Results, Scope::Consolidated, results));
        tables.push((Table::CashFlow, Scope::Consolidated, flows));

        let mut statements = read(&tables);
        statements
            .read_shares(
                &b"CNPJ_CIA;DT_REFER;QT_ACAO_ORDIN_CAP_INTEGR;QT_ACAO_PREF_CAP_INTEGR\n1;2026-06-30;7;3\n"[..],
            )
            .unwrap();
        let [statement] = &statements.finish()[..] else {
            panic!("one company reported one period");
        };

        let thousands = |amount: i64| Decimal::from(amount * 1000);
        assert_eq!(statement.starts_on, "2026-01-01".parse().unwrap());
        assert_eq!(statement.revenue, thousands(100));
        assert_eq!(statement.profit, thousands(18));
        assert_eq!(statement.equity, thousands(490));
        assert_eq!((statement.cash, statement.debt), (thousands(70), thousands(70)));
        assert_eq!((statement.depreciation, statement.investment), (thousands(7), thousands(-7)));
        assert_eq!(statement.shares, Some(Shares { common: 7.into(), preferred: 3.into() }));
        assert!(!statement.is_bank);
    }

    #[test]
    fn prefers_what_is_consolidated() {
        let results = |revenue| {
            table(&[&format!("1;MIL;ÚLTIMO;2026-01-01;2026-06-30;3.01;Receita;{revenue}")])
        };
        let mut tables = balance(Scope::Individual).to_vec();
        tables.push((Table::Results, Scope::Individual, results(1)));
        assert_eq!(read(&tables).finish()[0].revenue, 1000.into());

        tables.extend(balance(Scope::Consolidated));
        tables.push((Table::Results, Scope::Consolidated, results(2)));
        assert_eq!(read(&tables).finish()[0].revenue, 2000.into());
    }

    #[test]
    fn knows_a_bank_by_its_balance() {
        let tables = [
            (
                Table::Results,
                Scope::Consolidated,
                table(&[
                    "1;MIL;ÚLTIMO;2025-01-01;2025-12-31;3.01;Receitas de Intermediação;100.0",
                    "1;MIL;ÚLTIMO;2025-01-01;2025-12-31;3.05;Resultado;30.0",
                    "1;MIL;ÚLTIMO;2025-01-01;2025-12-31;3.11;Lucro Consolidado do Período;20.0",
                ]),
            ),
            (
                Table::Assets,
                Scope::Consolidated,
                table(&[
                    "1;MIL;ÚLTIMO;;2025-12-31;1;Ativo Total;900.0",
                    "1;MIL;ÚLTIMO;;2025-12-31;1.01;Caixa e Equivalentes de Caixa;40.0",
                ]),
            ),
            (
                Table::Liabilities,
                Scope::Consolidated,
                table(&[
                    "1;MIL;ÚLTIMO;;2025-12-31;2.07;Patrimônio Líquido Consolidado;90.0",
                    "1;MIL;ÚLTIMO;;2025-12-31;2.07.09;Participação dos Acionistas Não Controladores;5.0",
                ]),
            ),
        ];

        let bank = &read(&tables).finish()[0];
        assert!(bank.is_bank);
        assert_eq!((bank.ebit, bank.current_assets), (Decimal::ZERO, Decimal::ZERO));
        assert_eq!((bank.profit, bank.equity), (20_000.into(), 85_000.into()));
    }

    #[test]
    fn says_which_column_is_missing() {
        let read = Statements::default().read(Table::Assets, Scope::Individual, &b"CNPJ_CIA\n"[..]);
        assert!(matches!(read, Err(Error::MissingColumn("ORDEM_EXERC"))));
    }
}
