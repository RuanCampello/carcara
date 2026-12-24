-- the titles of the tesouro direto, public assets without a ticker
create table treasury_title (
    asset_id bigint primary key references asset (id) on delete cascade,
    kind text not null,
    matures_on date not null
);

-- interest twice a year, or one of the equal parts in which a title is paid back
alter type payout_kind add value 'interest';
alter type payout_kind add value 'installment';
