-- in reais, only of stocks and only since this column exists
alter table quote add column volume numeric(20, 2);
