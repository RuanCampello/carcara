use super::{Result, each_record, latin, text};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use std::{
    collections::{BTreeMap, HashMap},
    io::BufRead,
};

/// who holds more than anyone may keep to themselves
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shareholder {
    pub name: String,
    pub percent: Decimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Distribution {
    /// people who hold its shares
    pub investors: i32,
    pub corporate_investors: i32,
    pub institutional_investors: i32,
    /// the percentage of the shares that anyone may buy
    pub free_float: Decimal,
}

/// how many shares the capital is made of
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capital {
    pub common: Decimal,
    pub preferred: Decimal,
    /// when it last changed other than by splits
    pub approved_on: NaiveDate,
    /// when the company told, which already counts the splits until then
    pub told_on: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub cnpj: String,
    pub delivered_on: NaiveDate,
    pub subject: String,
    pub url: String,
}

/// by the CNPJ of the company
pub type ByCompany<T> = BTreeMap<String, T>;

/// a form is filed again to correct it, and only its last version counts
struct Latest<T>(BTreeMap<String, (u32, T)>);

/// rows that are not a holder but a sum of what the others hold
const SUMS: [&str; 3] = ["outros", "total", "ações tesouraria"];

/// from the shareholders table of the FRE (`posicao_acionaria`), the largest first
pub fn shareholders(file: impl BufRead) -> Result<ByCompany<Vec<Shareholder>>> {
    let columns = [
        "CNPJ_Companhia",
        "Versao",
        "Acionista",
        "ID_Acionista_Relacionado",
        "Percentual_Total_Acoes_Circulacao",
    ];
    let mut latest = Latest::<Vec<Shareholder>>::new();
    each_record(file, columns, |[cnpj, version, name, holder_of, percent]| {
        let holders = latest.version(text(cnpj)?, text(version)?.parse().ok()?);
        // who owns the shareholders is also listed, under each of them
        let is_direct = holder_of.trim_ascii().is_empty();
        let name = latin(name).trim().to_owned();
        let percent = decimal(percent)?;
        if let Some(holders) = holders
            && is_direct
            && !percent.is_zero()
            && !SUMS.contains(&name.to_lowercase().as_str())
        {
            match holders.iter_mut().find(|holder| holder.name == name) {
                Some(holder) => holder.percent += percent,
                None => holders.push(Shareholder { name, percent }),
            }
        }
        Some(())
    })?;

    let mut companies = latest.finish();
    for holders in companies.values_mut() {
        holders.sort_by_key(|holder| -holder.percent);
    }
    Ok(companies)
}

/// from how the capital is spread, in the FRE (`distribuicao_capital`)
pub fn distributions(file: impl BufRead) -> Result<ByCompany<Option<Distribution>>> {
    let columns = [
        "CNPJ_Companhia",
        "Versao",
        "Quantidade_Acionistas_PF",
        "Quantidade_Acionistas_PJ",
        "Quantidade_Acionistas_Investidores_Institucionais",
        "Percentual_Total_Acoes_Circulacao",
    ];
    let mut latest = Latest::new();
    each_record(file, columns, |[cnpj, version, people, companies, institutions, free_float]| {
        let count = |field| Some(text(field)?.parse().unwrap_or_default());
        if let Some(kept) = latest.version(text(cnpj)?, text(version)?.parse().ok()?) {
            *kept = Some(Distribution {
                investors: count(people)?,
                corporate_investors: count(companies)?,
                institutional_investors: count(institutions)?,
                free_float: decimal(free_float)?,
            });
        }
        Some(())
    })?;

    Ok(latest.finish())
}

/// from the capital in the FRE (`capital_social`) and the list of its `documents`, which has no name
pub fn capitals(documents: impl BufRead, file: impl BufRead) -> Result<ByCompany<Option<Capital>>> {
    let mut delivered: HashMap<String, NaiveDate> = HashMap::new();
    each_record(documents, ["ID_DOC", "DT_RECEB"], |[id, on]| {
        delivered.insert(text(id)?.to_owned(), text(on)?.parse().ok()?);
        Some(())
    })?;

    let columns = [
        "CNPJ_Companhia",
        "Versao",
        "ID_Documento",
        "Tipo_Capital",
        "Data_Autorizacao_Aprovacao",
        "Quantidade_Acoes_Ordinarias",
        "Quantidade_Acoes_Preferenciais",
    ];
    let mut latest = Latest::<Option<Capital>>::new();
    each_record(file, columns, |[cnpj, version, id, kind, approved_on, common, preferred]| {
        let kept = latest.version(text(cnpj)?, text(version)?.parse().ok()?);
        let count = |field| Some(decimal(field).unwrap_or_default());
        let (common, preferred) = (count(common)?, count(preferred)?);
        // what was only authorised or promised is also listed
        if kind == b"Capital Integralizado"
            && !(common + preferred).is_zero()
            && let Some(kept) = kept
        {
            let approved_on = text(approved_on)?.parse().ok()?;
            let told_on = *delivered.get(text(id)?)?;
            if kept.is_none_or(|kept| kept.approved_on <= approved_on) {
                *kept = Some(Capital { common, preferred, approved_on, told_on });
            }
        }
        Some(())
    })?;

    Ok(latest.finish())
}

/// from where the employees work, in the FRE (`empregado_posicao_local`)
pub fn employees(file: impl BufRead) -> Result<ByCompany<i32>> {
    let columns = [
        "CNPJ_Companhia",
        "Versao",
        "Quantidade_Norte",
        "Quantidade_Nordeste",
        "Quantidade_Centro_Oeste",
        "Quantidade_Sudeste",
        "Quantidade_Sul",
        "Quantidade_Exterior",
    ];
    let mut latest = Latest::<i32>::new();
    each_record(file, columns, |[cnpj, version, places @ ..]| {
        if let Some(employees) = latest.version(text(cnpj)?, text(version)?.parse().ok()?) {
            let counts = places.iter().filter_map(|count| text(count)?.parse::<i32>().ok());
            *employees += counts.sum::<i32>();
        }
        Some(())
    })?;

    Ok(latest.finish())
}

/// from the general table of the FCA (`geral`)
pub fn foundations(file: impl BufRead) -> Result<ByCompany<Option<NaiveDate>>> {
    let mut latest = Latest::new();
    each_record(
        file,
        ["CNPJ_Companhia", "Versao", "Data_Constituicao"],
        |[cnpj, version, founded_on]| {
            if let Some(kept) = latest.version(text(cnpj)?, text(version)?.parse().ok()?) {
                *kept = text(founded_on)?.parse().ok();
            }
            Some(())
        },
    )?;

    Ok(latest.finish())
}

/// what the companies tell their shareholders, from the list of what they filed (IPE)
pub fn documents(file: impl BufRead) -> Result<Vec<Document>> {
    let columns = [
        "CNPJ_Companhia",
        "Categoria",
        "Tipo",
        "Assunto",
        "Data_Entrega",
        "Link_Download",
    ];
    let mut documents = Vec::new();
    each_record(file, columns, |[cnpj, category, kind, subject, delivered_on, url]| {
        let subject = latin(subject).replace("&amp;", "&").replace("&amp", "&");
        let subject = subject.split_whitespace().collect::<Vec<_>>().join(" ");
        if is_worth_reading(&latin(category), &latin(kind)) && !subject.is_empty() {
            documents.push(Document {
                cnpj: text(cnpj)?.to_owned(),
                delivered_on: text(delivered_on)?.parse().ok()?,
                subject,
                url: text(url)?.trim().to_owned(),
            });
        }
        Some(())
    })?;

    Ok(documents)
}

fn is_worth_reading(category: &str, kind: &str) -> bool {
    match category {
        "Fato Relevante" | "Aviso aos Acionistas" | "Comunicado ao Mercado" => true,
        "Dados Econômico-Financeiros" => kind == "Press-release",
        _ => false,
    }
}

fn decimal(field: &[u8]) -> Option<Decimal> {
    match field.trim_ascii() {
        b"" => Some(Decimal::ZERO),
        field => Decimal::from_str_exact(text(field)?).ok(),
    }
}

impl<T: Default> Latest<T> {
    fn new() -> Self {
        Self(BTreeMap::new())
    }

    /// what is known from this version, or `None` if there is a later one
    fn version(&mut self, cnpj: &str, version: u32) -> Option<&mut T> {
        let kept = self.0.entry(cnpj.to_owned()).or_insert_with(|| (version, T::default()));
        if kept.0 < version {
            *kept = (version, T::default());
        }
        (kept.0 == version).then_some(&mut kept.1)
    }

    fn finish(self) -> ByCompany<T> {
        self.0.into_iter().map(|(cnpj, (_, kept))| (cnpj, kept)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_newest_paid_capital() {
        let documents = b"ID_DOC;DT_RECEB\n8;2026-05-02\n9;2026-11-09\n";
        let file = b"CNPJ_Companhia;Versao;ID_Documento;Tipo_Capital;Data_Autorizacao_Aprovacao;\
            Quantidade_Acoes_Ordinarias;Quantidade_Acoes_Preferenciais\n\
            1;1;8;Capital Integralizado;2026-04-01;5;1\n\
            1;2;9;Capital Integralizado;2026-10-30;12;4\n\
            1;2;9;Capital Integralizado;2025-01-01;7;\n\
            1;2;9;Capital Autorizado;2026-12-01;90;0\n";

        assert_eq!(
            capitals(&documents[..], &file[..]).unwrap()["1"],
            Some(Capital {
                common: 12.into(),
                preferred: 4.into(),
                approved_on: "2026-10-30".parse().unwrap(),
                told_on: "2026-11-09".parse().unwrap(),
            })
        );
    }

    #[test]
    fn keeps_the_direct_holders_of_the_last_version() {
        let file = b"CNPJ_Companhia;Versao;Acionista;ID_Acionista_Relacionado;Percentual_Total_Acoes_Circulacao\n\
            1;1;Antiga;;90.0\n1;2;Voigt;;1.5\n1;2;WPA Participa\xe7\xf5es;;50.1\n\
            1;2;Dono da WPA;7;99.0\n1;2;Outros;;34.8\n1;2;Voigt;;0.5\n";
        let holders = &shareholders(&file[..]).unwrap()["1"];

        let named: Vec<_> = holders
            .iter()
            .map(|holder| (holder.name.as_str(), holder.percent.normalize()))
            .collect();
        assert_eq!(
            named,
            [("WPA Participações", Decimal::new(501, 1)), ("Voigt", Decimal::from(2)),]
        );
    }

    #[test]
    fn counts_each_kind_of_investor() {
        let file = b"CNPJ_Companhia;Versao;Quantidade_Acionistas_PF;Quantidade_Acionistas_PJ;Quantidade_Acionistas_Investidores_Institucionais;Percentual_Total_Acoes_Circulacao\n\
            1;1;5;5;5;5.0\n1;2;359032;2900;1130;34.796\n";
        assert_eq!(
            distributions(&file[..]).unwrap()["1"],
            Some(Distribution {
                investors: 359_032,
                corporate_investors: 2900,
                institutional_investors: 1130,
                free_float: Decimal::new(34796, 3),
            })
        );
    }

    #[test]
    fn adds_the_employees_of_every_place() {
        let file = b"CNPJ_Companhia;Versao;Posicao;Quantidade_Norte;Quantidade_Nordeste;Quantidade_Centro_Oeste;Quantidade_Sudeste;Quantidade_Sul;Quantidade_Exterior\n\
            1;1;Lideran\xe7a;1;1;1;1;1;1\n1;1;N\xe3o-lideran\xe7a;10;;0;0;0;5\n";
        assert_eq!(employees(&file[..]).unwrap()["1"], 21);
    }

    #[test]
    fn leaves_out_what_is_not_for_shareholders() {
        let file = b"CNPJ_Companhia;Categoria;Tipo;Assunto;Data_Entrega;Link_Download\n\
            1;Fato Relevante;;Compra da L&ampS  Electric;2026-10-26;https://a\n\
            1;Assembleia;AGE;Ata;2026-10-26;https://b\n\
            1;Dados Econ\xf4mico-Financeiros;Press-release;Resultados 3T26;2026-10-21;https://c\n";
        let subjects: Vec<_> = documents(&file[..])
            .unwrap()
            .into_iter()
            .map(|document| document.subject)
            .collect();
        assert_eq!(subjects, ["Compra da L&S Electric", "Resultados 3T26"]);
    }
}
