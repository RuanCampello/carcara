insert into company_document (code, url, delivered_on, subject)
select distinct on (code, url) code, url, delivered_on, subject
from jsonb_to_recordset($1::jsonb) new (cnpj text, url text, delivered_on date, subject text)
join company on left(company.cnpj, 10) = left(new.cnpj, 10)
on conflict (code, url) do nothing
