with new as (
    select code, new.name, percent
    from jsonb_to_recordset($1::jsonb) new (cnpj text, name text, percent numeric)
    join company on left(company.cnpj, 10) = left(new.cnpj, 10)
),
-- who no longer holds shares does not come in the new form
gone as (
    delete from shareholder
    where code in (select code from new) and (code, name) not in (select code, name from new)
)
insert into shareholder (code, name, percent)
select code, name, percent from new
on conflict (code, name) do update set percent = excluded.percent
