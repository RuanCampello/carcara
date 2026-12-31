-- the real estate funds that trade, by the four letters their tickers share
create table fund (
    code text primary key,
    cnpj text not null unique,
    segment text,
    management text,
    term text,
    administrator text,
    started_on date,
    reported_on date not null,
    -- where its money is, in reais
    assets jsonb,
    -- when it was last asked for the reports of its manager
    reports_listed_at timestamptz
);

create table fund_month (
    code text not null references fund on delete cascade on update cascade,
    starts_on date not null,
    equity numeric not null,
    units numeric not null,
    book_per_unit numeric not null,
    holders integer,
    primary key (code, starts_on)
);

-- what is only ever read as a whole
create table fund_quarter (
    code text not null references fund on delete cascade on update cascade,
    ends_on date not null,
    results jsonb,
    leases jsonb,
    buildings jsonb not null,
    -- only of the last quarter
    papers jsonb,
    deals jsonb not null,
    primary key (code, ends_on)
);

-- the reports of the managers, with the vacancy in percent when it could be read
create table fund_report (
    id bigint primary key,
    code text not null references fund on delete cascade on update cascade,
    month date not null,
    read_at timestamptz,
    physical_vacancy numeric,
    financial_vacancy numeric
);

create index on fund_report (code, month);

-- the CRI, as the companies that issue them tell CVM
create table certificate (
    id bigint generated always as identity primary key,
    cetip text,
    issuer_cnpj text not null,
    issue text not null,
    series text not null,
    details jsonb not null
);

create index on certificate (cetip);
create index on certificate (issuer_cnpj, issue, series);
