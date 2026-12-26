-- who is behind the stocks, by the four letters their tickers share
create table company (
    code text primary key,
    cnpj text not null unique,
    cvm_code int not null,
    name text not null,
    -- how b3 classifies it, empty until asked
    sector text,
    subsector text,
    segment text,
    founded_on date,
    employees int,
    -- people who hold its shares
    investors int,
    -- the percentage of the shares that anyone may buy
    free_float numeric(9, 6)
);

create index company_subsector on company (subsector);

-- what a company reported from the start of its fiscal year up to a day, in reais
create table statement (
    code text not null references company (code) on update cascade on delete cascade,
    ends_on date not null,
    starts_on date not null,
    -- banks have no gross profit, debt or working capital to speak of
    is_bank boolean not null,
    revenue numeric(20, 2) not null,
    gross_profit numeric(20, 2) not null,
    ebit numeric(20, 2) not null,
    profit numeric(20, 2) not null,
    depreciation numeric(20, 2) not null,
    operating_cash numeric(20, 2) not null,
    investment numeric(20, 2) not null,
    assets numeric(20, 2) not null,
    current_assets numeric(20, 2) not null,
    current_liabilities numeric(20, 2) not null,
    cash numeric(20, 2) not null,
    debt numeric(20, 2) not null,
    equity numeric(20, 2) not null,
    -- not published before 2020
    common_shares numeric(20, 0),
    preferred_shares numeric(20, 0),
    primary key (code, ends_on)
);

create table shareholder (
    code text not null references company (code) on update cascade on delete cascade,
    name text not null,
    percent numeric(9, 6) not null,
    primary key (code, name)
);

create table company_document (
    code text not null references company (code) on update cascade on delete cascade,
    url text not null,
    delivered_on date not null,
    subject text not null,
    primary key (code, url)
);

-- the files of cvm already stored, to read each one again only once it changes
create table report_file (
    name text primary key,
    modified_at timestamptz not null
);
