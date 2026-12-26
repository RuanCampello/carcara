insert into statement (
    code, starts_on, ends_on, is_bank, revenue, gross_profit, ebit,
    profit, depreciation, operating_cash, investment, assets, current_assets,
    current_liabilities, cash, debt, equity, common_shares, preferred_shares
)
select
    code, new.starts_on, new.ends_on, new.is_bank, new.revenue,
    new.gross_profit, new.ebit, new.profit, new.depreciation,
    new.operating_cash, new.investment, new.assets, new.current_assets,
    new.current_liabilities, new.cash, new.debt, new.equity,
    new.common_shares, new.preferred_shares
from jsonb_to_recordset($1::jsonb) new (
    cnpj text,
    starts_on date,
    ends_on date,
    is_bank boolean,
    revenue numeric,
    gross_profit numeric,
    ebit numeric,
    profit numeric,
    depreciation numeric,
    operating_cash numeric,
    investment numeric,
    assets numeric,
    current_assets numeric,
    current_liabilities numeric,
    cash numeric,
    debt numeric,
    equity numeric,
    common_shares numeric,
    preferred_shares numeric
)
-- b3 may list the cnpj of a branch, which differs from the tenth character on
join company on left(company.cnpj, 10) = left(new.cnpj, 10)
on conflict (code, ends_on) do update
set
    starts_on = excluded.starts_on,
    is_bank = excluded.is_bank,
    revenue = excluded.revenue,
    gross_profit = excluded.gross_profit,
    ebit = excluded.ebit,
    profit = excluded.profit,
    depreciation = excluded.depreciation,
    operating_cash = excluded.operating_cash,
    investment = excluded.investment,
    assets = excluded.assets,
    current_assets = excluded.current_assets,
    current_liabilities = excluded.current_liabilities,
    cash = excluded.cash,
    debt = excluded.debt,
    equity = excluded.equity,
    common_shares = excluded.common_shares,
    preferred_shares = excluded.preferred_shares
