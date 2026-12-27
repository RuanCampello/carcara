alter table users add column email_confirmed boolean not null default false;

-- what was sent to an e-mail to prove that who asked can read it
create table email_link (
    token_hash bytea primary key,
    user_id bigint not null references users (id) on delete cascade,
    purpose text not null check (purpose in ('reset', 'confirm')),
    -- where it was sent, which for a change is not yet the user's
    email text not null,
    expires_at timestamptz not null
);

create index email_link_user on email_link (user_id);
