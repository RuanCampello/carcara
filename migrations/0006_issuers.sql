-- who issued what is traded, by the four letters their tickers share
create table issuer (
    code text primary key,
    checked_at timestamptz not null,
    cvm_code int,
    -- b3 only gives the days of payment of the last year, so what is older is loaded apart, once
    has_old_payouts boolean not null default false
);

-- paid on a day that no source tells
alter table payout add settled boolean not null default false;
