//! what every real estate fund reports to CVM each month and each quarter

use super::{Result, each_record, fund_column, latin, text};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::BufRead};

/// who a fund is, from its latest monthly report
#[derive(Debug, Clone, PartialEq, Default, Deserialize, Serialize)]
pub struct Fund {
    pub cnpj: String,
    /// the four letters its tickers share
    pub code: String,
    pub segment: Option<String>,
    pub management: Option<String>,
    pub term: Option<String>,
    pub administrator: Option<String>,
    pub started_on: Option<NaiveDate>,
    pub reported_on: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Month {
    pub cnpj: String,
    /// the first day of the month
    pub starts_on: NaiveDate,
    pub equity: f64,
    pub units: f64,
    pub book_per_unit: f64,
    pub holders: Option<i32>,
}

/// where the money of a fund is, in reais
#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize, Serialize)]
pub struct Assets {
    /// held directly or through companies
    pub buildings: f64,
    pub certificates: f64,
    pub funds: f64,
    /// LCI and the like
    pub letters: f64,
    pub cash: f64,
    pub others: f64,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize, Serialize)]
pub struct Quarter {
    pub cnpj: String,
    pub ends_on: NaiveDate,
    pub results: Option<Results>,
    pub leases: Option<Leases>,
    pub buildings: Vec<Building>,
    pub papers: Vec<Paper>,
    pub deals: Vec<Deal>,
}

/// what came in and went out over a quarter, in reais
#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize, Serialize)]
pub struct Results {
    pub buildings: f64,
    pub papers: f64,
    pub cash: f64,
    /// negative, with the fees below among them
    pub expenses: f64,
    pub administration_fee: f64,
    pub performance_fee: f64,
    pub result: f64,
    pub distributed: f64,
}

/// how the contracts end and are adjusted, as parts of the revenue
#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize, Serialize)]
pub struct Leases {
    pub within_1_year: f64,
    pub within_2_years: f64,
    pub within_3_years: f64,
    pub later: f64,
    pub open_ended: f64,
    pub igpm: f64,
    pub inpc: f64,
    pub ipca: f64,
    pub incc: f64,
}

/// a finished building that is let
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Building {
    pub name: String,
    pub address: String,
    /// such as `SP`, when the address tells
    pub state: Option<String>,
    /// in square metres
    pub area: f64,
    /// the vacant part of the area, which many funds fill in wrongly
    pub vacancy: Option<f64>,
    /// the part of the revenue of the fund that comes from it
    pub share: f64,
    pub tenants: Vec<Tenant>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Tenant {
    pub sector: Option<String>,
    /// the part of the revenue of the fund that it pays
    pub share: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperKind {
    Certificate,
    Fund,
    Letter,
    Other,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Paper {
    pub kind: PaperKind,
    pub issuer: String,
    /// only the digits, without the zeros it starts with
    pub issuer_cnpj: String,
    pub issue: String,
    pub series: String,
    /// the code CETIP gives to a certificate, such as `26B4409996`
    pub cetip: Option<String>,
    pub name: String,
    pub matures_on: Option<NaiveDate>,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Deal {
    pub is_sale: bool,
    pub name: String,
    pub area: f64,
}

/// the tables of the quarterly reports, put together as they are read
#[derive(Default)]
pub struct Quarters(BTreeMap<(String, NaiveDate), Filed>);

/// a report is filed again to correct it, and only its last version counts
struct Filed {
    version: u32,
    quarter: Quarter,
}

const LET: &str = "Imóveis para renda acabados";
const STATES: [&str; 27] = [
    "AC", "AL", "AM", "AP", "BA", "CE", "DF", "ES", "GO", "MA", "MG", "MS", "MT", "PA", "PB", "PE",
    "PI", "PR", "RJ", "RN", "RO", "RR", "RS", "SC", "SE", "SP", "TO",
];

/// since the end of 2025 most funds tell a segment that says nothing about them
fn specific(segment: Option<String>) -> Option<String> {
    match segment?.as_str() {
        "Multicategoria" | "Outros" | "Híbrido" => None,
        "Lajes Corporativas" => Some("Escritórios".to_owned()),
        segment => Some(segment.to_owned()),
    }
}

/// from the general table of the monthly reports (`geral`), the last report of each
pub fn funds(file: impl BufRead) -> Result<Vec<Fund>> {
    let (cnpj, file) = fund_column(file)?;
    let mut latest: BTreeMap<String, (NaiveDate, u32, Fund)> = BTreeMap::new();
    each_record(
        file,
        [
            cnpj,
            "Data_Referencia",
            "Versao",
            "Codigo_ISIN",
            "Segmento_Atuacao",
            "Tipo_Gestao",
            "Prazo_Duracao",
            "Nome_Administrador",
            "Data_Funcionamento",
        ],
        |[cnpj, on, version, isin, segment, management, term, administrator, started_on]| {
            let isin = isin.trim_ascii();
            if isin.len() != 12 || !isin.starts_with(b"BR") {
                return Some(());
            }
            let on: NaiveDate = text(on)?.parse().ok()?;
            let version = text(version)?.parse().ok()?;
            let cnpj = text(cnpj)?;
            let before = latest.get(cnpj);
            let segment = specific(written(segment));
            if before.is_some_and(|(last, of, _)| (*last, *of) > (on, version)) {
                return Some(());
            }
            let segment = segment.or_else(|| before.and_then(|(.., fund)| fund.segment.clone()));
            let fund = Fund {
                cnpj: cnpj.to_owned(),
                code: text(&isin[2..6])?.to_ascii_uppercase(),
                segment,
                management: written(management),
                term: written(term),
                administrator: written(administrator),
                started_on: text(started_on)?.parse().ok(),
                reported_on: on,
            };
            latest.insert(cnpj.to_owned(), (on, version, fund));
            Some(())
        },
    )?;

    Ok(latest.into_values().map(|(.., fund)| fund).collect())
}

/// from the numbers of the monthly reports (`complemento`)
pub fn months(file: impl BufRead) -> Result<Vec<Month>> {
    let mut latest: BTreeMap<(String, NaiveDate), (u32, Month)> = BTreeMap::new();
    let (cnpj, file) = fund_column(file)?;
    each_record(
        file,
        [
            cnpj,
            "Data_Referencia",
            "Versao",
            "Patrimonio_Liquido",
            "Cotas_Emitidas",
            "Valor_Patrimonial_Cotas",
            "Total_Numero_Cotistas",
        ],
        |[cnpj, on, version, equity, units, book_per_unit, holders]| {
            let version = text(version)?.parse().ok()?;
            let key = (text(cnpj)?.to_owned(), text(on)?.parse().ok()?);
            if latest.get(&key).is_some_and(|(of, _)| *of > version) {
                return Some(());
            }
            let month = Month {
                cnpj: key.0.clone(),
                starts_on: key.1,
                equity: number(equity),
                units: number(units),
                book_per_unit: number(book_per_unit),
                holders: Some(number(holders) as i32).filter(|holders| *holders > 0),
            };
            latest.insert(key, (version, month));
            Some(())
        },
    )?;

    Ok(latest.into_values().map(|(_, month)| month).collect())
}

/// where the money of each fund was in its last monthly report (`ativo_passivo`), by its CNPJ
pub fn assets(file: impl BufRead) -> Result<BTreeMap<String, Assets>> {
    let columns = [
        "CNPJ_Fundo_Classe",
        "Data_Referencia",
        "Versao",
        "Direitos_Bens_Imoveis",
        "Acoes_Sociedades_Atividades_FII",
        "Cotas_Sociedades_Atividades_FII",
        "CRI",
        "CRI_CRA",
        "FII",
        "LCI",
        "LCI_LCA",
        "LIG",
        "Total_Necessidades_Liquidez",
        "Total_Investido",
    ];
    let mut latest: BTreeMap<String, ((NaiveDate, u32), Assets)> = BTreeMap::new();
    each_record(file, columns, |[cnpj, on, version, amounts @ ..]| {
        let filing = (text(on)?.parse().ok()?, text(version)?.parse().ok()?);
        let cnpj = text(cnpj)?;
        if latest.get(cnpj).is_some_and(|(last, _)| *last > filing) {
            return Some(());
        }
        let [
            owned,
            shares,
            quotas,
            cri,
            cri_or_cra,
            funds,
            lci,
            lci_or_lca,
            lig,
            cash,
            invested,
        ] = amounts.map(number);
        let assets = Assets {
            buildings: owned + shares + quotas,
            certificates: cri + cri_or_cra,
            funds,
            letters: lci + lci_or_lca + lig,
            cash,
            others: 0.0,
        };
        let named = assets.buildings + assets.certificates + assets.funds + assets.letters;
        let others = (invested - named).max(0.0);
        latest.insert(cnpj.to_owned(), (filing, Assets { others, ..assets }));
        Some(())
    })?;

    Ok(latest.into_iter().map(|(cnpj, (_, assets))| (cnpj, assets)).collect())
}

/// `None` for what was left empty or crossed out
fn written(field: &[u8]) -> Option<String> {
    let value = latin(field).split_whitespace().collect::<Vec<_>>().join(" ");
    value.chars().any(char::is_alphanumeric).then_some(value)
}

/// the decimals come after a point or a comma, and what is not a number counts as nothing
pub(super) fn number(field: &[u8]) -> f64 {
    let Some(field) = text(field.trim_ascii()) else {
        return 0.0;
    };
    let number = match field.contains(',') {
        true => field.replace('.', "").replace(',', ".").parse(),
        false => field.parse(),
    };
    number.ok().filter(|number: &f64| number.is_finite()).unwrap_or_default()
}

/// the last one the address names
fn state(address: &str) -> Option<String> {
    address
        .split(|letter: char| !letter.is_alphanumeric())
        .rev()
        .find(|word| STATES.contains(word))
        .map(str::to_owned)
}

/// two digits, a letter and seven or eight digits, wherever they are
fn cetip(text: &str) -> Option<String> {
    let is_code = |word: &&str| {
        matches!(word.len(), 10 | 11)
            && word.bytes().enumerate().all(|(index, byte)| match index {
                2 => (b'A'..=b'L').contains(&byte),
                _ => byte.is_ascii_digit(),
            })
    };
    text.to_ascii_uppercase()
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .find(is_code)
        .map(str::to_owned)
}

pub(super) fn digits(text: &str) -> String {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits.trim_start_matches('0').to_owned()
}

/// `1ª` and `001` are both the first, and `0` is none
pub(super) fn numbered(field: &[u8]) -> String {
    let written = latin(field);
    match written.contains(|char: char| char.is_ascii_digit()) {
        true => digits(&written),
        false => written.trim().to_uppercase(),
    }
}

impl Quarters {
    /// from the finished buildings and the others (`imovel`)
    pub fn read_buildings(&mut self, file: impl BufRead) -> Result<()> {
        self.each(
            file,
            [
                "Classe",
                "Nome_Imovel",
                "Endereco",
                "Area",
                "Percentual_Vacancia",
                "Percentual_Receitas_FII",
            ],
            |quarter, [class, name, address, area, vacancy, share]| {
                if latin(class) == LET
                    && let Some(name) = written(name)
                {
                    let address = written(address).unwrap_or_default();
                    quarter.buildings.push(Building {
                        state: state(&address).or_else(|| state(&name)),
                        name,
                        address,
                        area: number(area),
                        vacancy: Some(number(vacancy)),
                        share: number(share),
                        tenants: Vec::new(),
                    });
                }
            },
        )
    }

    /// from who rents each building (`imovel_renda_acabado_inquilino`), read after the buildings
    pub fn read_tenants(&mut self, file: impl BufRead) -> Result<()> {
        self.each(
            file,
            ["Nome_Imovel", "Setor_Atuacao", "Percentual_Receitas_FII"],
            |quarter, [name, sector, share]| {
                let name = written(name);
                let building = quarter
                    .buildings
                    .iter_mut()
                    .find(|building| Some(&building.name) == name.as_ref());
                if let Some(building) = building {
                    building.tenants.push(Tenant { sector: written(sector), share: number(share) });
                }
            },
        )
    }

    /// from when the contracts end and how they are adjusted (`complemento`)
    pub fn read_leases(&mut self, file: impl BufRead) -> Result<()> {
        self.each(
            file,
            [
                "Percentual_Vencimento_Receita_FII_Faixa_Ate_3Meses",
                "Percentual_Vencimento_Receita_FII_Faixa_3a6Meses",
                "Percentual_Vencimento_Receita_FII_Faixa_6a9Meses",
                "Percentual_Vencimento_Receita_FII_Faixa_9a12Meses",
                "Percentual_Vencimento_Receita_FII_Faixa_12a15Meses",
                "Percentual_Vencimento_Receita_FII_Faixa_15a18Meses",
                "Percentual_Vencimento_Receita_FII_Faixa_18a21Meses",
                "Percentual_Vencimento_Receita_FII_Faixa_21a24Meses",
                "Percentual_Vencimento_Receita_FII_Faixa_24a27Meses",
                "Percentual_Vencimento_Receita_FII_Faixa_27a30Meses",
                "Percentual_Vencimento_Receita_FII_Faixa_30a33Meses",
                "Percentual_Vencimento_Receita_FII_Faixa_33a36Meses",
                "Percentual_Vencimento_Receita_FII_Faixa_Acima_36Meses",
                "Percentual_Vencimento_Receita_FII_Faixa_Indeterminado",
                "Percentual_Indexador_Receita_FII_IGPM",
                "Percentual_Indexador_Receita_FII_INPC",
                "Percentual_Indexador_Receita_FII_IPCA",
                "Percentual_Indexador_Receita_FII_INCC",
            ],
            |quarter, fields| {
                let parts = fields.map(number);
                if parts.iter().all(|part| *part == 0.0) {
                    return;
                }
                let year = |of: usize| parts[of * 4..][..4].iter().sum();
                quarter.leases = Some(Leases {
                    within_1_year: year(0),
                    within_2_years: year(1),
                    within_3_years: year(2),
                    later: parts[12],
                    open_ended: parts[13],
                    igpm: parts[14],
                    inpc: parts[15],
                    ipca: parts[16],
                    incc: parts[17],
                });
            },
        )
    }

    /// from the papers of the fund (`ativo`)
    pub fn read_papers(&mut self, file: impl BufRead) -> Result<()> {
        self.each(
            file,
            [
                "Tipo",
                "Emissor",
                "CNPJ_Emissor",
                "Emissao",
                "Serie",
                "Nome_Ativo",
                "Data_Vencimento",
                "Valor",
            ],
            |quarter, [kind, issuer, issuer_cnpj, issue, series, name, matures_on, value]| {
                let issuer = written(issuer).unwrap_or_default();
                let name = written(name).unwrap_or_default();
                let value = number(value);
                if value <= 0.0 {
                    return;
                }
                quarter.papers.push(Paper {
                    kind: match kind {
                        b"CRI/CRA" => PaperKind::Certificate,
                        b"FII" => PaperKind::Fund,
                        b"LCI/LCA" | b"LIG" => PaperKind::Letter,
                        _ => PaperKind::Other,
                    },
                    issuer_cnpj: digits(&latin(issuer_cnpj)),
                    issue: numbered(issue),
                    series: numbered(series),
                    cetip: cetip(&issuer).or_else(|| cetip(&name)),
                    matures_on: text(matures_on).and_then(|on| on.parse().ok()),
                    issuer,
                    name,
                    value,
                });
            },
        )
    }

    /// from what was bought (`aquisicao_imovel`) or sold (`alienacao_imovel`)
    pub fn read_deals(&mut self, is_sale: bool, file: impl BufRead) -> Result<()> {
        self.each(file, ["Nome_Imovel", "Area"], |quarter, [name, area]| {
            if let Some(name) = written(name) {
                quarter.deals.push(Deal { is_sale, name, area: number(area) });
            }
        })
    }

    /// from the results as money that came in and went out (`resultado_contabil_financeiro`)
    pub fn read_results(&mut self, file: impl BufRead) -> Result<()> {
        self.each(
            file,
            [
                "Resultado_Liquido_Renda_Investimento_Financeiro",
                "Resultado_Liquido_Estoque_Financeiro",
                "Resultado_Liquido_TVM_Financeiro",
                "Resultado_Liquido_Recurso_Liquidez_Financeiro",
                "Resultado_Liquido_Derivativos_Financeiro",
                "Total_Receitas_Despesas_Financeiro",
                "Taxa_Administracao_Financeiro",
                "Taxa_Desempenho_Financeiro",
                "Resultado_Trimestral_Liquido_Financeiro",
                "Rendimentos_Declarados",
            ],
            |quarter, fields| {
                let [
                    rented,
                    sold,
                    papers,
                    cash,
                    derivatives,
                    expenses,
                    administration,
                    performance,
                    result,
                    distributed,
                ] = fields.map(number);
                quarter.results = Some(Results {
                    buildings: rented + sold,
                    papers,
                    cash: cash + derivatives,
                    expenses,
                    administration_fee: administration,
                    performance_fee: performance,
                    result,
                    distributed,
                });
            },
        )
    }

    pub fn finish(self) -> Vec<Quarter> {
        self.0.into_values().map(|filed| filed.quarter).collect()
    }

    fn each<const N: usize>(
        &mut self,
        file: impl BufRead,
        columns: [&'static str; N],
        mut read: impl FnMut(&mut Quarter, [&[u8]; N]),
    ) -> Result<()> {
        // the reports of a quarter come one after the other, with their own columns first
        const KEY: [&str; 3] = ["CNPJ_Fundo_Classe", "Data_Referencia", "Versao"];
        super::each_keyed_record(file, KEY, columns, |[cnpj, on, version], fields| {
            let key = (text(cnpj)?.to_owned(), text(on)?.parse().ok()?);
            let version = text(version)?.parse().ok()?;
            let filed = self.0.entry(key).or_insert_with_key(|(cnpj, ends_on)| Filed {
                version,
                quarter: Quarter { cnpj: cnpj.clone(), ends_on: *ends_on, ..Quarter::default() },
            });
            if filed.version < version {
                filed.version = version;
                let Quarter { cnpj, ends_on, .. } = std::mem::take(&mut filed.quarter);
                filed.quarter = Quarter { cnpj, ends_on, ..Quarter::default() };
            }
            if filed.version == version {
                read(&mut filed.quarter, fields);
            }
            Some(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn latin_bytes(text: &str) -> Vec<u8> {
        text.chars().map(|letter| letter as u8).collect()
    }

    #[test]
    fn keeps_the_last_version_of_each_report() {
        let mut quarters = Quarters::default();
        let table = latin_bytes(
            "CNPJ_Fundo_Classe;Data_Referencia;Versao;Classe;Nome_Imovel;Endereco;Area;Percentual_Vacancia;Percentual_Receitas_FII\n\
            1;2026-09-30;1;Imóveis para renda acabados;Antigo;Rua A, São Paulo/SP;10;0;1\n\
            1;2026-09-30;2;Imóveis para renda acabados;Embu;Embu das Artes - SP;30592;0.32;0.02\n\
            1;2026-09-30;2;Imóveis para venda acabados;Lote;Betim/MG;5;0;0\n",
        );
        quarters.read_buildings(&table[..]).unwrap();
        let tenants = "CNPJ_Fundo_Classe;Data_Referencia;Versao;Nome_Imovel;Setor_Atuacao;Percentual_Receitas_FII\n\
            1;2026-09-30;2;Embu;-;0.01\n1;2026-09-30;2;Embu;Comercio;0.01\n";
        quarters.read_tenants(tenants.as_bytes()).unwrap();

        let [quarter] = &quarters.finish()[..] else {
            panic!("one quarter was filed");
        };
        let [building] = &quarter.buildings[..] else {
            panic!("one building is let");
        };
        assert_eq!((building.name.as_str(), building.area), ("Embu", 30592.0));
        assert_eq!(building.state.as_deref(), Some("SP"));
        assert_eq!(building.tenants[0].sector, None);
        assert_eq!(building.tenants[1].sector.as_deref(), Some("Comercio"));
    }

    #[test]
    fn adds_up_where_the_money_is() {
        let balances = "CNPJ_Fundo_Classe;Data_Referencia;Versao;Direitos_Bens_Imoveis;Acoes_Sociedades_Atividades_FII;Cotas_Sociedades_Atividades_FII;CRI;CRI_CRA;FII;LCI;LCI_LCA;LIG;Total_Necessidades_Liquidez;Total_Investido\n\
            1;2026-02-01;1;500;100;;;200;50;;;;80;900\n\
            1;2026-01-01;1;1;;;;;;;;;;1\n";
        let expected = Assets {
            buildings: 600.0,
            certificates: 200.0,
            funds: 50.0,
            letters: 0.0,
            cash: 80.0,
            others: 50.0,
        };
        assert_eq!(assets(balances.as_bytes()).unwrap()["1"], expected);
    }

    #[test]
    fn finds_the_code_of_a_certificate() {
        assert_eq!(cetip("OPEA SEC (CRI 26b4409996)").as_deref(), Some("26B4409996"));
        assert_eq!(cetip("Emissão 2024 série 1"), None);
    }

    #[test]
    fn writes_the_number_of_an_issue_in_one_way() {
        assert_eq!(numbered(&latin_bytes("1ª")), "1");
        assert_eq!(numbered(b"001"), "1");
        assert_eq!(numbered(b"0"), "");
        assert_eq!(numbered(b" a "), "A");
    }

    #[test]
    fn reads_both_ways_of_writing_decimals() {
        assert_eq!(number(b"1.234,56"), 1234.56);
        assert_eq!(number(b"2.5E-05"), 0.000025);
        assert_eq!(number(b"N/A"), 0.0);
    }
}
