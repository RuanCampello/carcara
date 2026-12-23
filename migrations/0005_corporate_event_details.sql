-- what each user knows about a split or bonus that no public source tells
create table corporate_event_detail (
    user_id bigint not null references users (id) on delete cascade,
    event_id bigint not null references corporate_event (id) on delete cascade,
    -- only used while the declared value of the bonus is unknown
    unit_cost numeric(20, 8) check (unit_cost >= 0),
    -- what was received for the fraction of a unit that B3 auctioned
    auctioned numeric(20, 2) check (auctioned >= 0),
    primary key (user_id, event_id)
);
