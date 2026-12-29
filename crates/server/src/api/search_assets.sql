-- $1 query, $2 user, $3 class, treasury for the tesouro direto titles or null for every class, $4 how many of each class
with input as (
    -- levenshtein refuses more than 255 bytes
    select upper(unaccent(left($1, 50))) as query
),
matching as (
    select id, ticker, display_name, name, class,
        case
            when ticker = query then 5
            when starts_with(ticker, query) or name = query then 4
            when starts_with(name, query) then 3
            when strpos(name, ' ' || query) > 0 then 2
            when strpos(name, query) > 0 then 1
            when former is not null then 1
            else 0
        end as directness, former
    from (
        select id, user_id, ticker, class, name as display_name,
            (
                select max(former_ticker.ticker) from former_ticker, input
                where asset_id = asset.id and length(query) >= 4
                    and starts_with(former_ticker.ticker, query)
            ) as former,
            -- only the names of what users register have accents
            case when user_id is null then upper(name) else upper(unaccent(name)) end as name
        from asset
    ) asset, input
    where (user_id is null or user_id = $2) and (
            $3 is null or class::text = $3 or ($3 = 'treasury' and user_id is null and ticker is null)
        )
),
found as (
    select *, 0::float8 as likeness, false as in_order, 0::float8 as ticker_likeness
    from matching
    where directness > 0
    union all
    -- likely typos, only when nothing matches as typed
    select matching.*, greatest(word_similarity(query, name), ticker_likeness), in_order, ticker_likeness
    from matching, input,
        lateral (
            select
                -- the letters of the query appear in the name in the same order, as in PETA and PETROBRAS
                name like '%' || array_to_string(string_to_array(query, null), '%') || '%' as in_order,
                case
                    when length(ticker) = length(query)
                        and (select array_agg(letter order by letter) from string_to_table(ticker, null) letter)
                            = (select array_agg(letter order by letter) from string_to_table(query, null) letter)
                        then 0.95
                    else coalesce(greatest(
                        similarity(query, ticker),
                        1 - levenshtein(query, ticker)::float8 / greatest(length(query), length(ticker))
                    ), 0)
                end as ticker_likeness
        ) likeness
    where not exists (select from matching where directness > 0)
        and length(query) >= 3
        and greatest(word_similarity(query, name), ticker_likeness) >= 0.5
),
scored as (
    select found.*, close, quoted_on,
        (
            coalesce(quoted_on > current_date - 30, false),
            directness, likeness, in_order, ticker_likeness
        ) as score
    from found
    left join lateral (
        select close, quoted_on
        from quote
        where asset_id = found.id
        order by quoted_on desc
        limit 1
    ) last_quote on true
    -- titles that matured only show up when searched for
    where quoted_on > current_date - 30 or (select query from input) <> ''
),
ranked as (
    select *,
        count(*) over (partition by class) as matches,
        row_number() over (partition by class order by score desc, ticker, name) as place,
        first_value(score) over (partition by class order by score desc) as class_score
    from scored
)
select id, ticker, display_name as name, class::text, product, close, quoted_on, matches, former
from ranked
left join fixed_income on fixed_income.asset_id = id
where place <= $4
order by class_score desc, ranked.class, place
