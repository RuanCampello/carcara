-- what an asset was traded as before its ticker changed
create table former_ticker (
    ticker text not null,
    -- the last day it was traded, as b3 may give the ticker to someone else later
    until date not null,
    asset_id bigint not null references asset (id) on delete cascade,
    primary key (ticker, until)
);
create index former_ticker_asset on former_ticker (asset_id);
