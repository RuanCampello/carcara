-- who a user is at github or google
create table identity (
    provider text not null,
    -- what never changes there, unlike the e-mail
    subject text not null,
    user_id bigint not null references users (id) on delete cascade,
    primary key (provider, subject),
    unique (user_id, provider)
);
