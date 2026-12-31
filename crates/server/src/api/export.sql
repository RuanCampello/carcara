select json_build_object(
    'trades', (
        select coalesce(json_agg(trade order by traded_on, id), '[]')
        from (
            -- `registered` is the `id` of what the user registered, as names may repeat
            select trade.id, ticker, name,
                case when asset.user_id is not null then asset.id end as registered, side, traded_on, trim_scale(quantity)::text as quantity,
                trim_scale(price)::text as price, trim_scale(fees)::text as fees
            from trade
            join asset on asset.id = asset_id
            where trade.user_id = $1
        ) trade
    ),
    'lending', (
        select coalesce(json_agg(lent order by paid_on, id), '[]')
        from (
            select income.id, ticker, name, paid_on, trim_scale(gross)::text as gross
            from income
            join asset on asset.id = asset_id
            where income.user_id = $1 and kind = 'lending'
        ) lent
    ),
    'fixed_income', (
        select coalesce(json_agg(title order by name), '[]')
        from (
            select id, name, class, product, issuer, indexer, trim_scale(index_percent)::text as index_percent,
                trim_scale(fixed_rate)::text as fixed_rate, matures_on, liquidity_days
            from fixed_income
            join asset on asset.id = asset_id
            where user_id = $1
        ) title
    ),
    'corporate_events', (
        select coalesce(json_agg(event order by ex_date), '[]')
        from (
            select ticker, kind, ex_date, trim_scale(detail.unit_cost)::text as unit_cost,
                trim_scale(auctioned)::text as auctioned
            from corporate_event_detail detail
            join corporate_event on corporate_event.id = event_id
            join asset on asset.id = asset_id
            where detail.user_id = $1
        ) event
    ),
    'targets', (
        select coalesce(json_object_agg(class, trim_scale(percent)::text), '{}')
        from class_target
        where user_id = $1
    ),
    'criteria', (
        select coalesce(json_agg(criterion order by class, id), '[]')
        from (
            select id, class, label, weight, archived, (
                select coalesce(json_agg(answer order by answered_on), '[]')
                from (
                    select ticker, name,
                        case when asset.user_id is not null then asset.id end as registered,
                        answered_on, met
                    from answer
                    join asset on asset.id = asset_id
                    where criterion_id = criterion.id
                ) answer
            ) as answers
            from criterion
            where user_id = $1
        ) criterion
    )
)
