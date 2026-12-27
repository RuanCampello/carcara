-- money given back by cutting the capital, which is not income
alter type payout_kind add value 'capital_return';

-- a class of shares may be listed long after the others of its company
alter table asset add column has_payout_history boolean not null default false;

create type allotment_kind as enum ('shares', 'right');

-- what holders were given other than money, which leaves the price on the ex day:
-- shares of another company or class, or the right to buy new ones for less
create table allotment (
    asset_id bigint not null references asset (id) on delete cascade,
    kind allotment_kind not null,
    ex_date date not null,
    -- for each unit held before the ex day, in reais of then
    worth numeric(20, 8) not null check (worth > 0),
    primary key (asset_id, kind, ex_date)
);

-- how the capital was split in shares when the company last told, which the reports often get wrong
alter table company
    add column common_shares numeric,
    add column preferred_shares numeric,
    add column capital_approved_on date,
    add column capital_told_on date;

-- to read the reports again, now with the shares and without the costs of loans in the depreciation
delete from report_file where name <> 'companies';
