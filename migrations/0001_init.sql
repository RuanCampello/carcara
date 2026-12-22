create type asset_class as enum ('stock', 'etf', 'fii', 'fund', 'bdr', 'fixed_post', 'fixed_pre', 'fixed_inflation', 'crypto');
create type fixed_indexer as enum ('cdi', 'selic', 'ipca', 'none');
create type trade_side as enum ('buy', 'sell');
create type payout_kind as enum ('dividend', 'jcp', 'fii_income');
create type corporate_event_kind as enum ('split', 'reverse_split', 'bonus');

create table users (
    id bigint generated always as identity primary key,
    name text not null,
    email text not null unique,
    password_hash text not null,
    preferences jsonb not null default '{}',
    created_at timestamptz not null default now()
);

create table session (
    token_hash bytea primary key,
    user_id bigint not null references users (id) on delete cascade,
    expires_at timestamptz not null
);

create table asset (
    id bigint generated always as identity primary key,
    user_id bigint references users (id) on delete cascade,
    class asset_class not null,
    ticker text unique,
    name text not null,
    sector text
);

create table fixed_income (
    asset_id  bigint primary key references asset (id) on delete cascade,
    product text not null,
    issuer text not null,
    indexer fixed_indexer not null,
    index_percent numeric(7, 4) not null,
    fixed_rate numeric(7, 4) not null,
    matures_on date not null,
    liquidity_days int
);

create table quote (
    asset_id bigint not null references asset (id) on delete cascade,
    quoted_on date not null,
    close numeric(20, 8) not null,
    primary key (asset_id, quoted_on)
);

create table index_point(
    code text not null,
    point_on date not null,
    value numeric(20, 8) not null,
    primary key (code, point_on)
);

create table payout (
    id bigint generated always as identity primary key,
    asset_id bigint not null references asset (id),
    kind payout_kind not null,
    record_date date not null,
    pay_date date,
    per_unit numeric(20, 8) not null,
    unique (asset_id, kind, record_date, per_unit)
);

create table corporate_event (
    id bigint generated always as identity primary key,
    asset_id bigint not null references asset (id),
    kind corporate_event_kind not null,
    ex_date date not null,
    numerator int not null check (numerator > 0),
    denominator int not null check (denominator > 0),
    unit_cost numeric(20, 8),
    unique(asset_id, kind, ex_date)
);

create table class_target (
    user_id bigint not null references users (id) on delete cascade,
    class asset_class not null,
    percent numeric(5, 2) not null check (percent between 0 and 100),
    primary key (user_id, class)
);

create table import (
    id bigint generated always as identity primary key,
    user_id bigint not null references users (id) on delete cascade,
    source text not null,
    filename text not null,
    imported_at timestamptz not null default now()
);

create table trade (
    id bigint generated always as identity primary key,
    user_id bigint not null references users (id) on delete cascade,
    asset_id bigint not null references asset (id) deferrable initially deferred,
    import_id bigint references import (id) on delete cascade,
    side trade_side not null,
    traded_on date not null,
    quantity numeric(20, 8) not null check (quantity > 0),
    price numeric(20, 8) not null check (price >= 0),
    fees numeric(14, 2) not null default 0 check (fees >= 0),
    fingerprint text,
    unique (user_id, fingerprint)
);

create table income (
    id bigint generated always as identity primary key,
    user_id bigint not null references users (id) on delete cascade,
    asset_id bigint not null references asset (id) deferrable initially deferred,
    import_id bigint references import (id) on delete cascade,
    payout_id bigint references payout (id) on delete set null,
    kind payout_kind not null,
    paid_on date not null,
    gross numeric(14, 2) not null check (gross > 0),
    tax numeric(14, 2) not null default 0 check (tax between 0 and gross),
    fingerprint text,
    unique (user_id, fingerprint)
);

create table criterion (
    id bigint generated always as identity primary key,
    user_id bigint not null references users (id) on delete cascade,
    label text not null,
    position integer not null,
    archived boolean not null default false
);

create table answer (
    criterion_id bigint not null references criterion (id) on delete cascade,
    asset_id bigint not null references asset (id) deferrable initially deferred,
    answered_on date not null,
    met boolean not null,
    primary key (criterion_id, asset_id, answered_on)
);

create index trade_user_date on trade (user_id, traded_on);
create index income_user_date on income (user_id, paid_on);
