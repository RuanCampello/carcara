-- the code of the title at b3 and how many units of it were traded, as registered fixed income is
-- stored by its amount in reais
alter table trade
    add column code text,
    add column units numeric(20, 8),
    add check ((code is null) = (units is null));

create index trade_code on trade (user_id, code) where code is not null;
