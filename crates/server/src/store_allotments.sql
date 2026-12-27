with told as (
    select distinct asset_id, given, record_date, units, price
    from unnest($1::bigint[], $2::text[], $3::date[], $4::numeric[], $5::numeric[])
        as told (asset_id, given, record_date, units, price)
),
traded as (
    select told.*, ex.quoted_on as ex_date, ex.close as after, last.close as before, gift.id as given_id
    from told
    cross join lateral (
        select quoted_on, close from quote
        where asset_id = told.asset_id
            and quoted_on > record_date and quoted_on <= record_date + 30
        order by quoted_on
        limit 1
    ) ex
    cross join lateral (
        select close from quote
        where asset_id = told.asset_id
            and quoted_on <= record_date and quoted_on > record_date - 30
        order by quoted_on desc
        limit 1
    ) last
    left join asset gift on user_id is null and (
        ticker = given
        or id = (
            select asset_id from former_ticker
            where former_ticker.ticker = given and until >= record_date
            order by until
            limit 1
        )
    )
),
valued as (
    select asset_id, ex_date, before, after,
        case when price is null then 'shares' else 'right' end as kind,
        case when price is null then units * (
            select close from quote
            where asset_id = given_id and quoted_on >= ex_date and quoted_on <= ex_date + 15
            order by quoted_on
            limit 1
        ) else units / (1 + units) * ((
            select close from quote
            where asset_id = given_id and quoted_on < ex_date and quoted_on > ex_date - 30
            order by quoted_on desc
            limit 1
        ) - price) end as worth
    from traded
),
summed as (
    select asset_id, ex_date, kind, before, after, sum(worth) as worth
    from valued
    group by asset_id, ex_date, kind, before, after
    having bool_and(worth is not null)
)
insert into allotment (asset_id, kind, ex_date, worth)
select asset_id, kind::allotment_kind, ex_date, round(worth, 8)
from summed
where round(worth, 8) > 0 and (after + worth) / before between 0.75 and 1.3
    and not exists (
        select from allotment stored
        where stored.asset_id = summed.asset_id and stored.kind = summed.kind::allotment_kind
            and abs(stored.ex_date - summed.ex_date) <= 10
    )
on conflict do nothing
